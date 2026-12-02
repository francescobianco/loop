# Decisioni architetturali

Registro delle decisioni (ADR). Una decisione per file: `NNNN-titolo-breve.md`.

Ogni decisione dichiara anche **come verrà dismessa** la tecnologia scelta
(principio 7 della [visione](../VISION.md)).

## Modello

```markdown
# NNNN — Titolo

- Stato: proposta | accettata | sostituita da NNNN
- Data: AAAA-MM-GG

## Contesto
## Decisione
## Alternative considerate
## Conseguenze
## Piano di dismissione
```

## Indice

- [0001 — Zenoh come trasporto, autorizzazione end-to-end nel core](0001-trasporto-zenoh.md) — rimandata
- [0002 — Autorizzazione con token biscuit e richieste firmate dal titolare](0002-token-di-capability.md) — rimandata
- [0003 — 9P su SSH, dichiarazione nel repository myloop](0003-9p-su-ssh.md) — proposta
