#!/usr/bin/env bash
# Gira SUL Raspberry Pi: installa una release di Gym da GitHub (creata dalla pipeline
# a ogni push su main), la verifica e, se qualcosa non va, torna da sola alla versione
# precedente.
#
# Uso: ~/gym-rs/install-release.sh [--auto | --release VERSIONE]
#   --auto           da cron: installa l'ultima release solo se è più nuova di quella
#                    in funzione (e non è già fallita); se non c'è niente da fare, tace
#   --release 0.1.3  quella release (anche più vecchia: per tornare indietro)
#   (nessuna)        l'ultima release, anche se è già installata
#
# Configurazione: update.env accanto a questo script (vedi tools/update.env.example).
# Il pacchetto della release porta anche la versione nuova di questo script, dell'unit
# systemd e di backup-db.sh: dopo un'installazione riuscita sostituiscono quelli attuali.
# Il database (data/gym.db) non viene mai toccato.

set -euo pipefail

DIR=$(cd "$(dirname "$0")" && pwd) # ~/gym-rs
AUTO=0 RELEASE=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --auto) AUTO=1 ;;
        --release) RELEASE=${2#v}; shift ;;
        *) echo "Opzione sconosciuta: $1" >&2; exit 1 ;;
    esac
    shift
done

# shellcheck source=/dev/null
source "$DIR/update.env"
: "${GITHUB_REPO:?manca in update.env}"
SERVICE=${SERVICE:-gym}
PORT=${PORT:-9085}
KEEP_BACKUPS=${KEEP_BACKUPS:-3}
NOTIFY_SUCCESS=${NOTIFY_SUCCESS:-0}
READY_TIMEOUT=${READY_TIMEOUT:-60}
GITHUB_API=${GITHUB_API:-https://api.github.com}
GITHUB_DOWNLOAD=${GITHUB_DOWNLOAD:-https://github.com}
# Token GitHub facoltativo, di sola lettura, comune a tutte le app del Pi: le API di GitHub
# senza token concedono 60 richieste l'ora per indirizzo, e gli script delle app (ogni 5
# minuti) le esaurivano. Con il token sono 5000. Senza token, o se GitHub lo rifiuta, la
# richiesta riparte anonima come prima.
GITHUB_TOKEN_FILE=${GITHUB_TOKEN_FILE:-$HOME/.config/github-token}
GITHUB_TOKEN=$([[ -r $GITHUB_TOKEN_FILE ]] && tr -d ' \r\n' < "$GITHUB_TOKEN_FILE" || true)
# curl verso le API di GitHub; il token passa da un file descriptor, non dagli argomenti
# (che sul Pi chiunque vede con ps)
gh_api() {
    if [[ -n $GITHUB_TOKEN ]] && curl -H @<(printf 'Authorization: Bearer %s\n' "$GITHUB_TOKEN") "$@"; then
        return 0
    fi
    curl "$@"
}
UNIT_DIR=${UNIT_DIR:-/etc/systemd/system}
SUDO=${SUDO:-sudo -n}
TARGET=armv7-unknown-linux-musleabihf
UNIT=$UNIT_DIR/$SERVICE.service
FAILED_FILE=$DIR/.release-fallita

log() { echo "$(date '+%Y-%m-%d %H:%M:%S') $*"; }

# Telegram (TELEGRAM_CONFIG: un config.ini con TELEGRAM_TOKEN e TELEGRAM_CHAT_ID)
telegram() {
    [[ -n ${TELEGRAM_CONFIG:-} && -f $TELEGRAM_CONFIG ]] || return 0
    local token chat
    token=$(sed -n 's/^ *TELEGRAM_TOKEN *[=:] *//p' "$TELEGRAM_CONFIG" | head -1 | tr -d '\r ')
    chat=$(sed -n 's/^ *TELEGRAM_CHAT_ID *[=:] *//p' "$TELEGRAM_CONFIG" | head -1 | tr -d '\r ')
    [[ -n $token && -n $chat ]] || return 0
    curl -s -m 20 -o /dev/null "https://api.telegram.org/bot$token/sendMessage" \
        --data-urlencode "chat_id=$chat" --data-urlencode "text=$1" || true
}

# uno alla volta (cron ogni 5 minuti, oppure un'installazione a mano nel frattempo)
exec 9>"$DIR/.install-release.lock"
if ! flock -n 9; then
    [[ $AUTO == 1 ]] && exit 0
    echo "Un altro aggiornamento è in corso" >&2; exit 1
fi

running=$(curl -s -m 10 "http://127.0.0.1:$PORT/version" | grep -E '^[0-9]+\.[0-9]+\.[0-9]+' | head -1 || true)

# --- quale release ------------------------------------------------------------
api=$GITHUB_API/repos/$GITHUB_REPO/releases
if [[ -n $RELEASE ]]; then
    info=$(gh_api -fsS -m 30 "$api/tags/v$RELEASE") || { log "release v$RELEASE non trovata"; exit 1; }
else
    info=$(gh_api -fsS -m 30 "$api/latest") || { [[ $AUTO == 1 ]] && exit 0; log "GitHub non risponde"; exit 1; }
fi
VERSION=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["tag_name"].lstrip("v"))' <<<"$info")

if [[ $AUTO == 1 ]]; then
    [[ $VERSION == "$running" ]] && exit 0
    # solo versioni più nuove
    newest=$(printf '%s\n%s\n' "$VERSION" "${running:-0}" | sort -V | tail -1)
    [[ $newest == "$VERSION" ]] || exit 0
    # una release fallita non viene ritentata ogni 5 minuti: si aspetta la prossima
    [[ -f $FAILED_FILE && $(cat "$FAILED_FILE") == "$VERSION" ]] && exit 0
fi

log "installo v$VERSION (in funzione: ${running:-nessuna})"
pkg=gym-$VERSION-$TARGET
work=$DIR/.release-$VERSION
rm -rf "$work"; mkdir -p "$work"
trap 'rm -rf "$work"' EXIT
for f in "$pkg.tar.gz" "$pkg.tar.gz.sha256"; do
    curl -fsSL -m 300 -o "$work/$f" "$GITHUB_DOWNLOAD/$GITHUB_REPO/releases/download/v$VERSION/$f"
done
(cd "$work" && sha256sum -c --quiet "$pkg.tar.gz.sha256") || { log "checksum sbagliato: non installo"; exit 1; }
tar -C "$work" -xzf "$work/$pkg.tar.gz"
new=$work/$pkg
[[ $("$new/gym-rs" --version) == "gym-rs $VERSION" ]] || { log "il programma non dice di essere la versione $VERSION"; exit 1; }
[[ -f $new/site/pkg/gym.wasm ]] || { log "manca site/pkg/gym.wasm nel pacchetto"; exit 1; }
[[ -f $new/gym.service ]] || { log "manca gym.service nel pacchetto"; exit 1; }

# --- backup ---------------------------------------------------------------------
stamp=$(date +%Y%m%d-%H%M%S)
mkdir -p "$DIR/backup" "$DIR/data"
old_bin="" old_site="" old_unit=""
if [[ -f $DIR/gym-rs ]]; then
    old_bin=$DIR/backup/gym-prima-$stamp
    cp -p "$DIR/gym-rs" "$old_bin"
fi
if [[ -d $DIR/site ]]; then
    old_site=$DIR/backup/site-prima-$stamp
    cp -rp "$DIR/site" "$old_site"
fi
if [[ -f $UNIT ]]; then
    old_unit=$DIR/backup/unit-prima-$stamp
    cp -p "$UNIT" "$old_unit"
fi

# --- installazione ----------------------------------------------------------------
install_unit() { # $1 unit da mettere in $UNIT (se diversa)
    cmp -s "$1" "$UNIT" 2>/dev/null && return 0
    $SUDO cp "$1" "$UNIT.tmp" && $SUDO mv "$UNIT.tmp" "$UNIT"
    $SUDO systemctl daemon-reload
    systemctl is-enabled --quiet "$SERVICE" 2>/dev/null || $SUDO systemctl enable --quiet "$SERVICE"
}
put() { # $1 program, $2 site
    cp -p "$1" "$DIR/gym-rs.tmp" && chmod 755 "$DIR/gym-rs.tmp" && mv "$DIR/gym-rs.tmp" "$DIR/gym-rs"
    rm -rf "$DIR/site.new" && cp -rp "$2" "$DIR/site.new"
    rm -rf "$DIR/site.old"; [[ -d $DIR/site ]] && mv "$DIR/site" "$DIR/site.old"
    mv "$DIR/site.new" "$DIR/site" && rm -rf "$DIR/site.old"
    sync
}
restart() {
    $SUDO systemctl restart "$SERVICE" 9>&- # senza il lock: il server avviato non deve tenerlo
    local start=$SECONDS
    sleep 1
    # il server apre il database prima di ascoltare: sulla scheda SD può volerci un po'
    until curl -s -m 5 -o /dev/null "http://127.0.0.1:$PORT/version"; do
        (( SECONDS - start < READY_TIMEOUT )) || { log "  la porta $PORT non risponde dopo $READY_TIMEOUT s"; return 0; }
        sleep 1
    done
    (( SECONDS - start <= 3 )) || log "  il servizio risponde dopo $(( SECONDS - start )) s"
}

put "$new/gym-rs" "$new/site"
install_unit "$new/gym.service"
restart

# --- verifica -------------------------------------------------------------------
verify() { # $1 versione attesa
    local ok=1 u=http://127.0.0.1:$PORT html code lm
    [[ $(systemctl is-active "$SERVICE" || true) == active ]] || { log "  servizio $SERVICE non attivo"; ok=0; }
    [[ $(curl -s -m 10 "$u/version") == "$1" ]] || { log "  /version non è $1"; ok=0; }
    [[ $(curl -s -m 30 "$u/health") == ok ]] || { log "  /health: il database non risponde"; ok=0; }
    html=$(curl -s -m 30 "$u/")
    grep -q 'href="/pkg/gym.wasm"' <<<"$html" || { log "  la pagina non chiede /pkg/gym.wasm"; ok=0; }
    for f in gym.js gym.wasm gym.css; do
        code=$(curl -s -m 30 -o /dev/null -w '%{http_code}' "$u/pkg/$f")
        [[ $code == 200 ]] || { log "  /pkg/$f risponde $code"; ok=0; }
    done
    code=$(curl -s -m 10 -o /dev/null -w '%{http_code}' "$u/sw.js")
    [[ $code == 200 ]] || { log "  /sw.js risponde $code"; ok=0; }
    # the phone checks its copy at every start: an unchanged file must answer 304
    lm=$(curl -sI -m 10 "$u/pkg/gym.wasm" | tr -d '\r' | sed -n 's/^[Ll]ast-[Mm]odified: //p')
    code=$(curl -s -m 10 -o /dev/null -w '%{http_code}' -H "If-Modified-Since: $lm" "$u/pkg/gym.wasm")
    [[ $code == 304 ]] || { log "  il WASM in cache non risponde 304 ($code)"; ok=0; }
    [[ $ok == 1 ]]
}

if ! verify "$VERSION"; then
    echo "$VERSION" > "$FAILED_FILE"
    if [[ -z $old_bin ]]; then
        log "v$VERSION non funziona, e non c'è una versione precedente a cui tornare"
        telegram "🚨 Gym: la prima installazione (v$VERSION) non funziona"
        exit 1
    fi
    log "v$VERSION non funziona: torno alla versione precedente (${running:-?})"
    put "$old_bin" "$old_site"
    [[ -n $old_unit ]] && install_unit "$old_unit"
    restart
    if verify "$running"; then
        telegram "⚠️ Gym: la versione $VERSION non funzionava sul Raspberry Pi, è tornata la ${running:-precedente}"
        log "tornato a ${running:-?}"
    else
        telegram "🚨 Gym: la versione $VERSION non funziona e il ritorno alla ${running:-precedente} non è riuscito: serve un intervento"
        log "ATTENZIONE: anche il ritorno alla versione precedente non funziona"
    fi
    exit 1
fi

# --- tutto bene: pulizia dei backup, script nuovi ----------------------------------
rm -f "$FAILED_FILE"
for kind in gym-prima site-prima unit-prima; do
    # i nomi finiscono con la data (AAAAMMGG-HHMMSS): ordine per nome = ordine nel tempo
    { ls -1d "$DIR/backup/$kind"-[0-9]* 2>/dev/null || true; } | sort | head -n "-$KEEP_BACKUPS" | xargs -r rm -rf
done
if [[ -f $new/backup-db.sh ]]; then
    cp "$new/backup-db.sh" "$DIR/backup-db.sh.new" && chmod 755 "$DIR/backup-db.sh.new" \
        && mv "$DIR/backup-db.sh.new" "$DIR/backup-db.sh"
fi
log "v$VERSION installata e verificata"
[[ $NOTIFY_SUCCESS == 1 ]] && telegram "✅ Gym aggiornata alla versione $VERSION"
# questo script per ultimo: bash lo legge mentre gira, quindi va sostituito con un rename
if [[ -f $new/install-release.sh ]]; then
    cp "$new/install-release.sh" "$DIR/install-release.sh.new" && chmod 755 "$DIR/install-release.sh.new" \
        && mv "$DIR/install-release.sh.new" "$DIR/install-release.sh"
fi
exit 0
