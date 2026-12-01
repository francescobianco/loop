# CLAUDE.md

Linee guida per agenti che lavorano su questo repository.

## Progetto

Loop è un ecosistema personale distribuito: un agente leggero (daemon) su ogni
dispositivo forma una "portante" autenticata; le risorse sono esposte come
filesystem virtuale in `~/Loop/<loop>/`. Leggere [docs/VISION.md](docs/VISION.md)
prima di proporre architetture. Stato e domande aperte: [docs/ROADMAP.md](docs/ROADMAP.md).

## Vincoli non negoziabili

- **Core minimale**: niente logica applicativa, integrazioni specifiche o AI nel core.
  Gmail, Calendar, BLE, coding agent ecc. sono estensioni/capability.
- **Zero Trust**: appartenere a un Loop non dà accesso alle risorse. Ogni nodo ha
  identità crittografica; permessi granulari e revocabili; traffico cifrato.
- **Nessuna esecuzione remota arbitraria** abilitata di default.
- **Sostituibilità**: ogni dipendenza (incluso il trasporto) deve poter essere
  sostituita. Formati e protocolli aperti; dati leggibili senza Loop.
- Le scelte tecnologiche (Rust, Zenoh, FUSE, SQLite, mDNS, systemd --user) sono
  preliminari: le decisioni vanno registrate in `docs/decisions/` con piano di dismissione.

## Convenzioni

- Documentazione in italiano; identificatori e commenti nel codice in inglese.
- Commit piccoli e descrittivi.
