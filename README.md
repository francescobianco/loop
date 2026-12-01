# Loop

**Personal Distributed Ecosystem** — *Everything connected. Nothing central.*

Loop è un ecosistema digitale personale, distribuito e open source. Un agente leggero
installato su ogni dispositivo forma una **portante** comune: dispositivi, servizi,
processi e agenti di una persona diventano risorse indirizzabili, accessibili con gli
strumenti Unix di sempre.

```sh
cat ~/Loop/personal/devices/wristband/battery
echo 3 > ~/Loop/personal/devices/wristband/vibrate
tail -f ~/Loop/personal/events/stream
```

Loop non è una piattaforma di automazione, un sistema domotico né un servizio cloud:
è il substrato su cui queste tecnologie possono coesistere — ed essere sostituite.

## Principi

1. Nessuna applicazione specifica deve essere indispensabile.
2. Le automazioni appartengono all'utente.
3. I dati devono essere accessibili anche senza Loop.
4. I protocolli e i formati devono essere aperti.
5. Ogni componente deve essere sostituibile.
6. Il core deve evolvere lentamente.
7. La dismissione di una tecnologia deve essere prevista fin dalla sua introduzione.

## Documentazione

- [Visione](docs/VISION.md) — il documento fondativo
- [Roadmap](docs/ROADMAP.md) — fasi, MVP e domande aperte
- [Decisioni](docs/decisions/) — registro delle decisioni architetturali

## Stato

Fase 0: fondazione. Spike: [trasporto Zenoh](spikes/zenoh-transport/), [token di capability](spikes/capability-tokens/).

## Licenza

[MIT](LICENSE)
