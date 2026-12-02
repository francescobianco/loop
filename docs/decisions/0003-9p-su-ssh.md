# 0003 — 9P su SSH, dichiarazione nel repository myloop

- Stato: proposta
- Data: 2026-12-02
- Modello: [MODELLO.md](../MODELLO.md)
- Rimanda: [0001](0001-trasporto-zenoh.md), [0002](0002-token-di-capability.md)

## Contesto

I primi due spike (Zenoh, token biscuit) hanno risolto un problema che compare solo con
il routing a maglia: nodi intermedi che instradano richieste altrui. Il risultato
funzionava, ma ha messo la crittografia al centro del progetto e ha lasciato fuori la sua
parte essenziale, il filesystem. Il progetto sembrava un altro strato web3 invece di
un'estensione di Unix.

## Decisione (proposta)

1. **Il filesystem è il protocollo**: ogni nodo esporta le proprie risorse via **9P**.
2. **Il trasporto è SSH**: 9P su stdin/stdout di una sessione SSH. Autenticazione,
   chiavi e percorsi a più salti (`ProxyJump`) sono quelli di SSH.
3. **Due livelli**: la *dichiarazione* pubblica nel repository `myloop` (cosa esiste) e
   la *concretezza* privata sulle macchine (chiavi, password, accoppiamenti: cosa è
   presente). Loop referenzia i segreti dove sono, non li sposta.
4. **I nodi intermedi non decidono**: inoltrano soltanto (SSH) oppure fanno da ponte
   verso dispositivi che solo loro raggiungono (BLE, USB).

## Alternative considerate

- **Zenoh + token biscuit** (0001, 0002): funziona, ma è complessità che oggi non serve.
  È rimandata, non scartata: si riconsidera se servirà davvero il pub/sub a maglia.
- **WireGuard/Tailscale + 9P su TCP**: rete privata comoda, ma aggiunge un'infrastruttura;
  SSH è già presente ovunque.

## Conseguenze

- Il primo spike utile è anche il primo MVP: montare `~/Loop/personal/` con le risorse
  di due macchine reali.
- Gli eventi (`tail -f events/stream`) diventano file che crescono, letti in streaming via 9P.
- I dispositivi senza SSH richiedono un nodo ponte che li esporti.

## Piano di dismissione

9P e SSH sono standard aperti con più implementazioni e decenni di storia. La
dichiarazione è testo nel repository: resta leggibile e utile anche senza Loop.
