# 0002 — Autorizzazione con token biscuit e richieste firmate dal titolare

- Stato: rimandata (2026-12-02), vedi [0003](0003-9p-su-ssh.md)
- Data: 2026-12-01
- Evidenza: [spike token di capability](../../spikes/capability-tokens/README.md)
- Completa: [0001](0001-trasporto-zenoh.md)

## Contesto

L'ADR 0001 lascia a Zenoh solo il trasporto e richiede un'autorizzazione end-to-end,
decisa dal nodo proprietario della risorsa, che un nodo intermedio compromesso non possa
aggirare.

## Decisione (proposta)

1. **Formato dei token: biscuit** (Ed25519, Datalog). La root del Loop emette token con
   `right(<key expr>, <operazione>)`, una scadenza e un vincolo sulla chiave del titolare.
2. **Prova di possesso**: ogni richiesta è una busta firmata dal titolare che lega
   operazione, risorsa, hash del payload, timestamp, nonce e hash del token. Il proprietario
   rifiuta buste alterate, scadute (±30 s) o già viste.
3. **Il proprietario decide**: verifica firma, token, revoca e policy, e risponde sempre
   con un esito o con un errore esplicito che indica il motivo.
4. **Diritti espressi come key expression** dello spazio dei nomi del Loop: la stessa
   sintassi del filesystem e del trasporto.
5. **Attenuazione offline** consentita a ogni titolare (meno risorse, durata più breve).
6. **Revoca** tramite identificatori biscuit, con messaggi firmati dalla root.

## Alternative considerate

- **ACL Zenoh**: per link, scartate (ADR 0001).
- **UCAN**: delega tra identità nativa (DID), ma l'implementazione Rust è in alpha e il
  formato è JWT/DAG: più pesante e meno stabile. Da riconsiderare per la delega.
- **Formato proprio**: massimo controllo, ma si reinventano attenuazione, Datalog e un
  formato verificato. Contrario al principio dei formati aperti.
- **Macaroons**: segreto condiviso (HMAC), quindi la verifica richiede il segreto della root:
  incompatibile con nodi che non devono fidarsi l'uno dell'altro.

## Conseguenze

- Da progettare prima dell'MVP: la gerarchia delle chiavi (root offline e chiavi di
  emissione), la delega tra identità (third-party block), una lista di revoca persistente
  e sincronizzata, la cache dei nonce persistente.
- Gli eventi (pub/sub) richiedono una soluzione a parte: cifratura per i lettori
  autorizzati oppure iscrizione autorizzata.
- La riservatezza del payload attraverso i relay è una scelta separata (cifratura end-to-end).
- Ogni nodo deve avere l'orologio sincronizzato.

## Piano di dismissione

biscuit è una specifica aperta con più implementazioni (Rust, Go, Java, JS, Python). Il
core dipende da un'interfaccia `Authorizer { verify(envelope, resource) -> Decision }`:
sostituire biscuit (per esempio con UCAN) significa cambiare l'emissione e la verifica dei
token, non le risorse né il trasporto. La busta firmata è un formato nostro, versionato
(`loop-req-v1`), e non dipende dal formato del token.
