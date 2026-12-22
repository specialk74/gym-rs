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
| Bench + Rematore, alternati: 3×5 e 3×8 | Military + Trazioni negative, alternati: 3×8 e 3×3 |
| Bicep 3×10 (a turno con Curl manubri, Hammer curl) | Affondi 3×10 (a turno con Stacco rumeno, Split squat bulgaro) + Rematore inverso 2×8, alternati |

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
  (nessuna) non fa aumentare.
- **Non completato per 2 sedute di fila**: circa 10% in meno.
- **Rotazione**: dopo 6 sedute con lo stesso esercizio complementare, propone il successivo.
- Le serie saltate e il riscaldamento non contano. Dopo 14 giorni di stop viene offerta una seduta
  più leggera, che non influisce sulle proposte.
- **Fase di avvio**: nelle prime 3 sedute con un esercizio, *Facile* fa un salto più grande (circa 5 kg
  col bilanciere, 2 kg coi manubri, 2 ripetizioni a corpo libero), per trovare presto il peso giusto.
- Se i dischi non bastano, la proposta dice quale coppia comprare.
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
