# Gym

Allenamenti con i pesi dal telefono: serie guidate, timer delle pause, storico, grafici e
proposte per progredire. Rust + Leptos + SQLite, come SpesaApp.

| File | Contenuto |
|---|---|
| `src/model.rs` | scheda iniziale, dischi, regole di progressione (logica pura, con i test) |
| `src/app.rs` | interfaccia |
| `src/device.rs`, `public/device.js` | memoria del telefono, suono, vibrazione, schermo acceso |
| `public/sw.js` | apertura senza rete |
| `src/api.rs`, `src/db.rs`, `src/main.rs` | server e database `gym.db` |

## Routine iniziale

Due sedute a corpo intero che si alternano (A, B, A, B…, qualunque sia il giorno), circa 40 minuti:

| Seduta A | Seduta B |
|---|---|
| Squat: 2 di riscaldamento + 3×5 | Deadlift: 2 di riscaldamento + 2×5 |
| Bench: 1 di riscaldamento + 3×5 | Military + Trazioni negative, alternati: 3×8 e 3×3 |
| Rematore + Bicep, alternati: 3×8 e 3×10 (Bicep a turno con Curl manubri, Hammer curl) | Affondi 3×10 (a turno con Stacco rumeno, Split squat bulgaro) + Rematore inverso 2×8, alternati |

Mai due esercizi alternati sullo stesso bilanciere: nella A il bilanciere da 8 kg passa da Squat a
Bench a Rematore togliendo solo dischi (25, 20, 15 kg per lato), il Bicep è sull'altro bilanciere.
Una scheda salvata prima con due esercizi alternati sullo stesso bilanciere viene sistemata
all'apertura: il secondo va in coppia con l'esercizio successivo fatto da solo.

Durante la seduta, in alto: tempo dall'inizio e circa quanto manca (45 secondi a serie, il doppio se
per gamba, più le pause). Di ogni serie si salva l'ora; nello storico ci sono i minuti per esercizio.

## Più persone

All'apertura l'app chiede "Chi si allena?" e il telefono se lo ricorda ("cambia" in alto). Ognuno ha
scheda, sedute, storico e proposte suoi; i dischi sono in comune. Schede di partenza:

- **Adulto**: la routine qui sopra, con i pesi di Marco.
- **Principiante**: la stessa, quasi col bilanciere vuoto.
- **Ragazzi** (12-15 anni): Goblet squat, Piegamenti + Rematore inverso, Affondi / Stacco rumeno manubri,
  Distensioni manubri + Trazioni negative, Split squat bulgaro; 8-12 ripetizioni, circa 27 minuti.

Nessuna password: chi usa l'app vede anche gli altri.

## Regole di progressione

Ogni proposta va accettata; una per esercizio.

- **Squat, Bench, Deadlift** (5 ripetizioni, forza): +1 kg per lato dopo 2 sedute di fila completate.
- **Gli altri**: una ripetizione in più fino al massimo dell'intervallo (es. 8→12), poi più peso e si
  torna al minimo.
- **Trazioni**: prima le negative, da 3 a 5; a 3×5 propone le trazioni vere (3×3, fino a 8, poi
  zavorra di 2 kg). Il rematore inverso arriva a 12: poi si rende più difficile abbassando la sbarra.
- **Com'è andato** (alla fine di ogni esercizio, facoltativo): *Facile* (3 o più ripetizioni di
  riserva) propone l'aumento già dopo una seduta; *Giusto* (1–2) segue la regola normale; *Al limite*
  (nessuna) non fa aumentare. Quelli non dati si possono dare in "Allenamento finito", prima di
  salvare; dallo Storico si danno o si cambiano anche dopo.
- **Non completato per 2 sedute di fila**: circa 10% in meno.
- **Rotazione**: dopo 6 sedute con lo stesso esercizio complementare, propone il successivo.
- Le serie saltate e il riscaldamento non contano. Dopo 14 giorni di stop viene offerta una seduta
  più leggera, che non influisce sulle proposte.
- **Fase di avvio**: nelle prime 3 sedute con un esercizio, *Facile* fa un salto più grande (circa 5 kg
  col bilanciere, 2 kg coi manubri, 2 ripetizioni a corpo libero), per trovare presto il peso giusto.
- Se i dischi non bastano, o non c'è più spazio sul bilanciere, la proposta dice quale coppia
  comprare: la più grande che risolve, perché i dischi grandi lasciano spazio (al bilanciere lungo
  pieno, 2 dischi da 20 kg).
- Due esercizi alternati su bilancieri diversi (Rematore e Bicep) usano gli stessi dischi insieme:
  per uno contano solo quelli che l'altro lascia liberi.

## Attrezzi

Pagina in comune per tutti: tipi di dischi (da aggiungere o togliere: quanti e spessore in mm) e
bilancieri (da aggiungere o togliere: dritto o curl, peso, spazio per lato in mm). Ogni esercizio
prende da solo il bilanciere: Squat, Bench, Deadlift e i rematori il dritto con più spazio (poi il
più pesante), Bicep il curl più leggero (o il dritto più leggero), Military il più leggero. Senza un
bilanciere dritto la pagina lo segnala. Con un solo bilanciere, Rematore e Bicep non sono più
alternati. Il carico usa la combinazione di dischi più sottile (un 5 invece di 2 + 2 + 1) e solo
quello che ci sta davvero. Valori di partenza: spessori tipici della ghisa (10 kg 32 mm, 5 kg 24,
2 kg 16, 1 kg 12, 20 kg 45) e 130 mm per lato, così sul bilanciere lungo entra 10 + 5 + 5 + 2 + 2 + 1
e niente di più: vanno misurati e corretti.
- Le pause non vengono accorciate: per forza e massa 1:30–3:00 servono. Il tempo si risparmia
  alternando esercizi che non si disturbano.

## Sviluppo

```sh
cargo leptos watch                 # http://localhost:9085, dati in ./data
cargo test --features ssr
LEPTOS_WASM_OPT_VERSION=version_133 cargo leptos build --release
node tests/e2e/run.mjs             # interfaccia vera in Chrome, database temporaneo
```

Schermo sempre acceso e uso senza rete richiedono HTTPS (sul Pi: `tailscale serve`).
Il server non ha password: va tenuto dentro la rete di casa o Tailscale.

## Pipeline e Raspberry Pi

`.github/workflows/ci.yml`, a ogni push: clippy, test, test dell'interfaccia in Chrome, build per
il Pi (`armv7-unknown-linux-musleabihf`, binario statico, con `cargo zigbuild`). Ogni push su
`main` è una versione (`tools/version.sh`: MAJOR.MINOR da Cargo.toml, PATCH + numero di commit)
pubblicata come GitHub Release `vX.Y.Z` con `gym-X.Y.Z-armv7-unknown-linux-musleabihf.tar.gz`
(binario, `site/`, `gym.service`, `install-release.sh`, `backup-db.sh`). Si tengono le ultime 5.
L'app mostra la sua versione in alto, accanto al nome di chi si allena.
Dependabot apre ogni lunedì le pull request di aggiornamento; minori e patch vengono unite da sole
se la CI passa.

Sul Pi, in `~/gym-rs`:

- `install-release.sh --auto`, da cron ogni 5 minuti: se c'è una release più nuova di quella in
  funzione (`/version`) la scarica, controlla checksum e versione, salva in `backup/` programma,
  `site` e unit, installa (`/etc/systemd/system/gym.service`, porta 9085) e riavvia. Poi verifica
  servizio, `/version`, `/health` (database), pagina e file del frontend. Se qualcosa non va
  rimette la versione di prima e segna quella fallita in `.release-fallita`.
- `install-release.sh --release 0.1.3`: quella versione, anche più vecchia, per tornare indietro.
- Database in `~/gym-rs/data/gym.db`; backup ogni notte (`backup-db.sh`) in `~/gym-rs/db-backup`
  e su Google Drive (`gdrive:GymApp-backup`, con l'rclone di SpesaApp).
- Dal telefono: `https://<nome-del-pi>.<tua-rete>.ts.net:8444/` con Tailscale acceso
  (`sudo tailscale serve --bg --https=8444 http://127.0.0.1:9085`), poi "Installa app".

Prima installazione (una volta):

```sh
mkdir -p ~/gym-rs && cd ~/gym-rs
curl -fsSLO https://raw.githubusercontent.com/specialk74/gym-rs/main/tools/install-release.sh
curl -fsSL -o update.env https://raw.githubusercontent.com/specialk74/gym-rs/main/tools/update.env.example
chmod +x install-release.sh && ./install-release.sh
crontab -e   # le due righe qui sotto
```

```
*/5 * * * * $HOME/gym-rs/install-release.sh --auto >> $HOME/gym-rs/auto-update.log 2>&1
50 3 * * * REMOTE=gdrive:GymApp-backup RCLONE=$HOME/spesa-rs/bin/rclone $HOME/gym-rs/backup-db.sh Gym=$HOME/gym-rs/data/gym.db >> $HOME/gym-rs/db-backup.log 2>&1
```
