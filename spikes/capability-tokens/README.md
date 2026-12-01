# Spike — Token di capability end-to-end

Secondo spike. Il [primo](../zenoh-transport/) ha mostrato che le ACL di Zenoh autorizzano
per singolo link: un nodo intermedio compromesso può agire sugli altri. Qui la decisione
passa al **nodo che possiede la risorsa**, sulla base di un token firmato che viaggia
insieme alla richiesta da capo a capo.

Esito e raccomandazione: [ADR 0002](../../docs/decisions/0002-token-di-capability.md).

## Modello

```
 root (chiave della CA del Loop)
   │ firma
   ▼
 token biscuit ── authority: right(<key expr>, read|write)
   │               check if proof_key(<chiave del titolare>)
   │               check if time($t), $t <= <scadenza>
   │ il titolare può attenuarlo offline (blocchi di soli check)
   ▼
 busta della richiesta, firmata dal titolare:
   op, key, sha256(payload), ts, nonce, holder, sha256(token), sig
   │ viaggia su Zenoh (mTLS) attraverso qualsiasi nodo
   ▼
 nodo proprietario: firma → freschezza (±30 s) → nonce → token (root) →
                    revoca → policy (Datalog + key expr Zenoh) → risposta o errore esplicito
```

- **Root**: la stessa chiave Ed25519 della CA. L'identità del Loop è una sola chiave.
- **Titolare**: la chiave Ed25519 del certificato del nodo/client; il token è utilizzabile
  solo da chi possiede quella chiave privata (prova di possesso).
- **Corrispondenza delle risorse**: i diritti sono key expression Zenoh
  (`loop/personal/devices/**`); la verifica `includes` avviene in Rust, il resto in Datalog.
- **Azioni** (`notify`) passano anch'esse per una query, così chi chiama riceve un esito
  o un rifiuto esplicito invece di un silenzio.
- **Revoca**: messaggio firmato dalla root pubblicato su `loop/personal/sys/revocations`.
  Revocare un token revoca anche tutti quelli derivati da esso, ma non quello da cui deriva.
- Nessuna ACL Zenoh: il perimetro è solo mTLS, l'autorizzazione è tutta nei token.

## Come eseguirlo

```sh
./gen-certs.sh certs && cargo build && mkdir -p tokens
B=target/debug/loop-cap; O="-c tls/127.0.0.1:7447"

$B issue --to cli   --right 'read:loop/personal/devices/**' \
                    --right 'write:loop/personal/devices/*/notify' -o tokens/cli.bc
$B issue --to guest --right 'read:loop/personal/devices/*/hostname' -o tokens/guest.bc

$B -i office   node -l tls/127.0.0.1:7447
$B -i notebook node -l tls/127.0.0.1:7448 -c tls/127.0.0.1:7447

$B $O get --token tokens/cli.bc 'devices/*/hostname'
$B $O put --token tokens/cli.bc devices/notebook/notify "build completata"
$B attenuate --token tokens/cli.bc --only read:loop/personal/devices/office/hostname --ttl 600 -o tokens/narrow.bc
$B $O revoke --token tokens/narrow.bc
$B inspect tokens/cli.bc
```

Per simulare un nodo compromesso: `--dump file` salva la busta firmata, `replay` la reinvia
(eventualmente con `--set-payload`, `--set-key`, `--resign`).

## Risultati (2026-12-01, due nodi su una sola macchina, loopback)

| # | Scenario | Esito |
|---|----------|-------|
| 1 | `cli` legge `devices/*/hostname` passando da `office` | ✅ una risposta per nodo |
| 2 | `cli` invoca `notebook/notify` passando da `office` | ✅ eseguito |
| 3 | `guest` legge `office/uptime` | ✅ negato: *token grants no such right* |
| 4 | `cli` usa il token di `guest` | ✅ negato: check `proof_key` fallito |
| 5 | **`office` compromesso** invoca `notebook/notify` con il proprio token | ✅ **negato** (nel primo spike passava) |
| 6 | `office` reinvia la busta di `cli` catturata | ✅ negato: nonce già visto |
| 7 | `office` altera il payload | ✅ negato: firma non valida |
| 8 | `office` cambia la risorsa destinataria | ✅ negato: firma non valida |
| 9 | `office` rifirma con la propria chiave il token rubato a `cli` | ✅ negato: `proof_key` |
| 10 | token attenuato a `read office/hostname`: hostname / uptime / notify | ✅ consentito / negato / negato |
| 11 | token attenuato con ttl 1 s, usato dopo 2 s | ✅ negato: scaduto |
| 12 | revoca del token attenuato: attenuato / padre | ✅ negato / ancora valido |
| 13 | token firmato da un'altra root | ✅ negato: token non valido |
| 14 | revoca firmata da un'altra root | ✅ respinta dai nodi, token intatto |
| 15 | busta mai inviata ma vecchia di 31 s | ✅ negato: richiesta scaduta |

Ogni rifiuto arriva a chi chiama come errore esplicito con il motivo: il primo spike
confondeva "negato" con "irraggiungibile", qui non succede più.

## Cosa abbiamo imparato

**Funziona bene**
- Il problema principale del primo spike è risolto: un nodo intermedio inoltra le richieste
  ma non può falsificarle, alterarle, riusarle o allargarle.
- biscuit si adatta bene: verifica offline con la sola chiave pubblica della root,
  attenuazione senza contattare nessuno, identificatori di revoca già pronti, messaggi
  di rifiuto leggibili (dicono quale check è fallito). Token di ~380 byte.
- Una sola chiave Ed25519 per nodo serve sia per mTLS sia per la prova di possesso.

**Limiti e domande aperte**
1. **Delega tra identità diverse.** Il vincolo `check if proof_key(...)` nel blocco authority
   impedisce a `cli` di passare un sottoinsieme dei suoi diritti a `guest`: i blocchi
   successivi possono solo restringere. Servono i *third-party block* di biscuit oppure
   un'emissione da parte della root (o di una chiave delegata).
2. **Riservatezza.** Il TLS cifra solo il singolo link: un relay legge payload e risposte
   (non può alterarli). Se serve, bisogna cifrare il payload da capo a capo.
3. **Eventi.** Nel pub/sub chi pubblica non conosce chi è iscritto, quindi i token non
   proteggono gli eventi. Le opzioni sono cifrare per i lettori autorizzati oppure
   modellare l'iscrizione come una richiesta autorizzata.
4. **Revoca best effort.** Un nodo offline perde la revoca; anche la lista di revoca e la
   cache dei nonce sono in memoria e si perdono al riavvio. Servono uno stato persistente
   sincronizzato e token di breve durata.
5. **Orologi.** La finestra di ±30 s presuppone orologi sincronizzati (NTP).
6. **Root unica.** Chi compromette `ca.key` controlla tutto il Loop. Conviene una root
   offline che firmi chiavi di emissione intermedie, revocabili.
7. **Replay mirato con wildcard.** La cache dei nonce è per nodo: entro 30 s una busta con
   wildcard può essere consegnata a un nodo che non l'aveva ricevuta. Raggiunge comunque solo
   risorse che il titolare aveva già chiesto.

Non verificato: prestazioni, due macchine fisiche distinte.
