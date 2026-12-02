# Roadmap

Stato: **fase 0 — fondazione**. Direzione: 9P su SSH, dichiarazione in `myloop` ([MODELLO](MODELLO.md), [ADR 0003](decisions/0003-9p-su-ssh.md)).

Riferimento: [VISION.md](VISION.md).

## Fase 0 — Fondazione

- [x] Documento di visione nel repository
- [x] Modello funzionale: dichiarazione e concretezza ([MODELLO.md](MODELLO.md))
- [x] Un Loop = un file YAML nel repository `myloop`, niente annidamento
- [ ] Formato delle risorse in `lab.yaml` (in corso, sul Loop reale)
- [x] CLI `loop` installabile: `loop init`, `loop ls` (albero dei loop, presenza via `~/.hosts` + sonda TCP)
- [x] `~/.hosts` come fonte concreta standard ([dothosts](https://github.com/francescobianco/dothosts))
- [ ] Spike 9P su SSH: montare `~/Loop/personal/` con le risorse di due macchine
- [ ] Glossario condiviso (portante, Loop, nodo, risorsa, capability, bridge)
- [ ] Modello delle risorse: indirizzamento, tipi (lettura, scrittura, stream, azione)
- [ ] Modello di identità: chiavi di nodo, chiave del Loop, inviti/join
- [ ] Modello di autorizzazione: grant granulari e revocabili
- [x] Spike sul trasporto Zenoh in locale → [ADR 0001](decisions/0001-trasporto-zenoh.md) (rimandata)
- [ ] Ripetere lo spike su due macchine reali (+ relay VPS)
- [x] Spike sui token di capability end-to-end → [ADR 0002](decisions/0002-token-di-capability.md) (rimandata)
- [ ] Gerarchia delle chiavi (root offline, chiavi di emissione) e delega tra identità
- [ ] Autorizzazione degli eventi (pub/sub) e riservatezza del payload attraverso i relay
- [ ] Struttura del workspace Rust (core / agent / cli / fs)

## Fase 1 — MVP: la portante tra due computer

Obiettivo: dimostrare solidità, semplicità e componibilità, non funzionalità.

- [ ] `loop create personal` — genera identità del Loop e del primo nodo
- [ ] `loop join personal` — secondo nodo entra tramite invito autenticato
- [ ] Comunicazione cifrata e mutuamente autenticata tra i due nodi
- [ ] Discovery locale (mDNS)
- [ ] Ogni nodo espone risorse minime (es. `hostname`, `uptime`, `battery`, `notify`)
- [ ] `loop mount personal` — FUSE su `~/Loop/personal/`
- [ ] `cat` di una risorsa remota, `echo >` su una risorsa remota autorizzata
- [ ] `tail -f ~/Loop/personal/events/stream` — eventi distribuiti
- [ ] Rifiuto esplicito di operazioni non autorizzate
- [ ] `loop status`, `loop devices`, `loop capabilities`, `loop leave`
- [ ] Daemon gestito da `systemd --user`

## Fase 2 — Prime capability

- [ ] Notifiche verso il dispositivo attualmente in uso
- [ ] Condivisione degli appunti
- [ ] Coding agent: stato e completamento lavori
- [ ] Google Calendar (`services/calendar/today`)
- [ ] Gmail (conteggio / lista email da gestire)
- [ ] Relay opzionale su VPS (nodi fuori dalla LAN)

## Fase 3 — Dispositivi embedded

- [ ] Bridge ESP32
- [ ] Braccialetto ID115 con firmware personalizzato (battery, vibrate, display, pulsante)
- [ ] Automazioni: appuntamento → vibrazione; pulsante → automazione autorizzata
- [ ] Prima automazione reale: `ciao-braccialetto` (script nel namespace, driver btedge) — vedi [MODELLO](MODELLO.md#automazioni)
- [ ] btedge: adapter FH-MOS (`vibrate`, `notify`) e azioni con argomento
- [ ] btedge come fonte di presenza per `loop ls`
- [ ] Driver notifiche desktop (D-Bus → `devices/<nodo>/notifications`) e automazione `calendario-al-polso`, calendario via GNOME Online Accounts

## Domande aperte

Da risolvere prima o durante la fase 0. Ogni risposta diventa una decisione in `docs/decisions/`.

1. **Trasporto** — *Parziale: Zenoh va bene come trasporto, ma non come modello di autorizzazione (ADR 0001).* Zenoh offre pub/sub, query e storage distribuiti; è sufficiente e abbastanza stabile per un core che deve durare decenni? Alternative: libp2p, QUIC diretto (quinn) + protocollo proprio, NATS.
2. **Identità** — formato delle chiavi (Ed25519?), come si lega un nodo a un Loop, come si revoca un nodo compromesso.
3. **Autorizzazione** — *Parziale: token biscuit + busta firmata dal titolare, verificati dal proprietario (ADR 0002). Aperti: delega, eventi, revoca persistente.* Capability token (stile macaroon/biscuit/UCAN) o ACL nel core? Chi le emette?
4. **Semantica del filesystem** — cosa succede a `cat` se il nodo è offline? Cache, errore, ultimo valore noto? Come si rappresentano azioni (`vibrate`) e stream (`events/stream`)?
5. **Namespace** — il path è `~/Loop/<loop>/devices/<nome>/...`: chi assegna i nomi dei dispositivi? Collisioni?
6. **Estensioni** — processi separati che parlano con l'agent via socket locale? Che interfaccia minima? Isolamento?
7. **Formati aperti** — come garantire che i dati restino accessibili senza Loop (principio 3)? Export su file semplici?
8. **Piattaforme** — FUSE su Linux subito; macOS (macFUSE/FSKit) e Windows (WinFsp) quando?
