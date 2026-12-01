# Spike — Zenoh come trasporto della portante

Codice usa-e-getta: lo scopo è rispondere a domande, non costruire il core.
Esito e raccomandazione: [ADR 0001](../../docs/decisions/0001-trasporto-zenoh.md).

## Domande

1. Due nodi formano una portante cifrata e mutuamente autenticata?
2. Un'identità che non appartiene al Loop viene respinta?
3. Un nodo può esporre risorse leggibili, azioni ed eventi?
4. L'appartenenza al Loop concede accesso alle risorse? (non deve)
5. Cosa succede quando una richiesta attraversa più nodi?

## Modello

- **Identità del Loop** = una CA Ed25519 (`ca.pem`, CN `loop-personal`).
- **Identità di nodo/client** = certificato Ed25519 firmato dalla CA, CN = nome
  (`office`, `notebook`, `cli`, `guest`). `intruder` è firmato da un'altra CA.
- **Trasporto** = Zenoh 1.10 in modalità peer, solo link `tls/` con mTLS.
- **Autorizzazione** = ACL Zenoh in [`acl.json5`](acl.json5), default deny, soggetti
  identificati dal CN del certificato. Ogni nodo la applica sui propri link.
- **Risorse** sotto `loop/personal/devices/<nodo>/`:
  - `hostname`, `uptime`, `identity` → lettura (queryable)
  - `notify` → azione (put)
  - eventi su `loop/personal/events/<nodo>` (heartbeat ogni 10 s, notifiche)

Corrispondenza con il filesystem previsto:

| Filesystem                         | Zenoh                          |
| ---------------------------------- | ------------------------------ |
| `cat devices/office/uptime`        | `get loop/personal/devices/office/uptime` |
| `echo msg > devices/notebook/notify` | `put .../notebook/notify`     |
| `tail -f events/stream`            | `subscribe loop/personal/events/**` |
| `cat devices/*/hostname`           | `get` con wildcard: una risposta per nodo |

## Come eseguirlo

Richiede Rust ≥ 1.86 e `openssl`.

```sh
./gen-certs.sh certs          # chiavi in ./certs (ignorate da git)
cargo build

B=target/debug/loop-spike
$B -i office   node -l tls/127.0.0.1:7447
$B -i notebook node -l tls/127.0.0.1:7448 -c tls/127.0.0.1:7447

$B -c tls/127.0.0.1:7447 get 'devices/*/hostname'
$B -c tls/127.0.0.1:7447 put devices/notebook/notify "build completata"
$B -c tls/127.0.0.1:7447 tail
$B -i guest -c tls/127.0.0.1:7447 get devices/office/uptime        # negato
$B -i intruder --ca certs/intruder-ca.pem -c tls/127.0.0.1:7447 get devices/office/hostname  # respinto
```

Su due macchine: copiare `certs/` (solo `ca.pem` e la coppia del nodo) sull'altra macchina,
avviare i nodi con `-l tls/0.0.0.0:7447` e collegarli con `-c tls/<ip>:7447`.
I certificati non sono legati all'indirizzo (`verify_name_on_connect: false`):
l'identità appartiene al nodo, non alla rete.

## Risultati (2026-12-01, due nodi su una sola macchina, loopback)

| # | Scenario | Esito |
|---|----------|-------|
| 1 | `cli` legge `office/hostname` (diretto) | ✅ risposta |
| 2 | `cli` legge `notebook/uptime` passando da `office` | ✅ instradato |
| 3 | `cli` legge `devices/*/identity` | ✅ una risposta per nodo |
| 4 | `guest` legge `hostname` | ✅ consentito |
| 5 | `guest` legge `uptime` | ✅ negato (nessuna risposta) |
| 6 | `intruder` (altra CA) si collega | ✅ respinto all'handshake TLS |
| 7 | `cli` scrive su `notebook/notify` passando da `office` | ✅ eseguito, evento emesso |
| 8 | `guest` scrive su `notebook/notify` | ✅ negato |
| 9 | `guest` segue gli eventi | ✅ nessun evento ricevuto (12 s); `cli` sì |
| 10 | chiave di `office` usata per scrivere su `notebook/notify` | ⚠️ **consentito** |
| 11 | `office` spento, `cli` si collega direttamente a `notebook` | ✅ risponde |

## Cosa abbiamo imparato

**Funziona bene**
- mTLS con CA Ed25519 ottenuto solo tramite configurazione: l'appartenenza al Loop
  si verifica crittograficamente e chi non ne fa parte non stabilisce nemmeno il link.
- Il modello di Zenoh (key expression, get/put/subscribe, wildcard) corrisponde quasi
  uno a uno alla semantica `cat` / `echo >` / `tail -f` / glob del filesystem.
- Routing multi-hop e tolleranza alla caduta di un nodo funzionano subito.
- ACL con default deny per identità: l'appartenenza non concede accesso.

**Limiti emersi**
1. **L'autorizzazione vale per singolo link, non da capo a capo.** Quando `cli` scrive su
   `notebook` passando da `office`, `notebook` vede solo `office`. Per consentirlo,
   `notebook` deve fidarsi di `office` per *tutto* quello che `cli` può fare. Di
   conseguenza chi compromette `office` comanda anche `notebook` (scenario 10). Questo
   viola il requisito "la compromissione di un nodo non conferisce il controllo degli altri".
2. **I rifiuti sono silenziosi.** Una richiesta negata e un nodo spento danno lo stesso
   risultato: nessuna risposta, poi timeout. Il filesystem dovrà distinguere `EACCES`
   da `EHOSTUNREACH`/`ETIMEDOUT`.
3. **Nessuna revoca.** `zenoh-link-tls` non supporta CRL/OCSP. Oggi per revocare un nodo
   bisogna modificare le ACL e riavviare i nodi, oppure ruotare la CA.
4. **ACL statiche.** La policy viene caricata all'avvio; un permesso concesso o revocato
   a runtime non è supportato da questa API.
5. **Albero di dipendenze pesante** e MSRV in movimento: con rustc 1.86 è stato
   necessario bloccare `psm` alla 0.1.26 (vedi `Cargo.lock`).

Non verificato: due macchine fisiche distinte, NAT/relay, discovery (multicast
disattivato apposta), prestazioni.
