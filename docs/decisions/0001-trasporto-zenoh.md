# 0001 — Zenoh come trasporto, autorizzazione end-to-end nel core

- Stato: rimandata (2026-12-02), vedi [0003](0003-9p-su-ssh.md)
- Data: 2026-12-01
- Evidenza: [spike Zenoh](../../spikes/zenoh-transport/README.md)

## Contesto

La portante deve collegare i nodi di un Loop con comunicazioni cifrate, identità
crittografiche e permessi granulari (Zero Trust). La visione indica Eclipse Zenoh come
candidato per il trasporto, da verificare.

## Decisione (proposta)

1. **Zenoh è il trasporto della fase 1**: link mTLS, la CA del Loop rappresenta
   l'appartenenza, ogni nodo/client ha un certificato Ed25519.
2. **Zenoh non è il modello di autorizzazione.** Le ACL di Zenoh restano una difesa
   di perimetro (default deny, solo identità del Loop), ma la decisione "chi può fare
   cosa su quale risorsa" la prende il **nodo proprietario della risorsa**, verificando un
   **token di capability firmato** che accompagna la richiesta da capo a capo. In questo
   modo un nodo intermedio inoltra la richiesta ma non può falsificarla né ampliarla.
3. **Il core accede al trasporto tramite un'interfaccia propria** (risorse, eventi,
   query); nessun tipo Zenoh deve comparire nell'API pubblica del core.

## Alternative considerate

- **Solo ACL Zenoh**: scartata. L'autorizzazione è per link, quindi la compromissione
  di un nodo si propaga agli altri. Mancano revoca e modifiche a runtime.
- **libp2p**: identità e NAT traversal maturi, ma niente modello risorse/query: andrebbe
  costruito sopra. Da riconsiderare se Zenoh non regge su relay e NAT.
- **QUIC diretto (quinn) + protocollo proprio**: massimo controllo e dipendenze minime,
  ma bisogna scrivere routing, discovery e pub/sub.

## Conseguenze

- Serve uno spike sui token di capability (biscuit, UCAN o formato proprio): emissione,
  attenuazione, scadenza, revoca.
- Il filesystem deve distinguere accesso negato da nodo irraggiungibile: il nodo
  proprietario risponde con un errore esplicito invece di tacere.
- Revoca di un nodo: elenco di revoca gestito da Loop e propagato come evento, più
  rotazione dei certificati a breve scadenza.

## Piano di dismissione

Zenoh resta dietro l'interfaccia di trasporto del core. Sostituirlo significa
implementare quella interfaccia su un altro sistema (libp2p, QUIC) senza toccare
risorse, token o filesystem. Le identità (chiavi Ed25519, certificati X.509) e i token
sono formati aperti e indipendenti da Zenoh.
