# Loop — Personal Distributed Ecosystem

> Documento di visione. È il riferimento per ogni decisione di progetto:
> quando una scelta tecnica entra in conflitto con questo testo, vince questo testo
> (oppure si aggiorna esplicitamente il testo, con una motivazione).

## Visione

**Loop** è un ecosistema digitale personale, distribuito, aperto e open source, ispirato alla filosofia Unix, alla continuità operativa dell'ecosistema Apple e, nel nome, all'universo narrativo di *Tales from the Loop*.

L'obiettivo è superare il concetto di personal computer come singola macchina fisica, introducendo quello di **Personal Area Computer**: l'insieme dei dispositivi, dei servizi, dei processi e delle risorse digitali appartenenti a una persona.

Loop non è una piattaforma di automazione, un sistema domotico, un orchestratore di agenti AI o un servizio cloud. È il substrato operativo comune attraverso cui tutte queste tecnologie possono coesistere.

## La portante

Loop nasce dalla presenza di un agente leggero distribuito su tutti i dispositivi. L'agente costituisce una portante digitale permanente, indipendente dalle applicazioni e dalle tecnologie che la utilizzano.

L'ecosistema emerge dalla partecipazione dei dispositivi alla portante.

## Il paradigma: estendere Unix

Loop riprende la filosofia Unix e Plan 9, estendendola all'intero universo digitale della persona.

Il principio fondamentale è **Everything is a resource**.

| Concetto Unix | Estensione in Loop                |
| ------------- | --------------------------------- |
| File          | Risorse distribuite               |
| Processi      | Attività su qualsiasi dispositivo |
| Pipe          | Flussi tra servizi e dispositivi  |
| Signal        | Eventi distribuiti                |
| Cron          | Schedulazione globale             |
| Device file   | Dispositivi fisici e virtuali     |
| Shell         | Interfaccia universale            |
| Permessi      | Autorizzazioni distribuite        |
| Mount         | Accesso a un ecosistema           |

Ogni risorsa è indirizzabile, componibile e accessibile secondo permessi espliciti. La sua collocazione fisica diventa un dettaglio implementativo.

## Il filesystem

Ogni utente accede alle proprie portanti attraverso la directory `~/Loop/`.

```
~/Loop/
├── personal/
│   ├── devices/
│   │   ├── office/
│   │   ├── notebook/
│   │   └── wristband/
│   │       ├── battery
│   │       ├── vibrate
│   │       └── display
│   ├── services/
│   │   ├── gmail/
│   │   └── calendar/
│   ├── agents/
│   │   ├── claude/
│   │   └── codex/
│   ├── processes/
│   ├── events/
│   ├── automations/
│   └── context/
├── family/
└── work/
```

Il filesystem virtuale permette di utilizzare gli strumenti Unix già esistenti, senza introdurre necessariamente un nuovo linguaggio di automazione.

```sh
# Leggere la batteria del braccialetto
cat ~/Loop/personal/devices/wristband/battery

# Far vibrare il braccialetto
echo 3 > ~/Loop/personal/devices/wristband/vibrate

# Consultare il calendario
cat ~/Loop/personal/services/calendar/today

# Monitorare gli eventi
tail -f ~/Loop/personal/events/stream

# Elencare i coding agent
ls ~/Loop/personal/agents/
```

Queste interfacce sono esempi del comportamento da progettare.

## Identità e appartenenza

La portante appartiene all'identità dell'utente, non alla macchina. Una macchina può ospitare agenti appartenenti a utenti differenti e uno stesso utente può partecipare a più Loop indipendenti.

```
/home/alice/Loop/personal/
/home/alice/Loop/work/
/home/bob/Loop/personal/
```

Ogni Loop possiede identità, credenziali, risorse e autorizzazioni distinte.

## Architettura

```
┌─────────────────────────────────────────────────────────┐
│ Loop Experience   Filesystem, CLI, dashboard, GUI       │
├─────────────────────────────────────────────────────────┤
│ Loop Capabilities Gmail, Calendar, coding agent, BLE,   │
│                   processi                              │
├─────────────────────────────────────────────────────────┤
│ Loop Core         Identità, discovery, permessi,        │
│                   eventi, risorse                       │
├─────────────────────────────────────────────────────────┤
│ Loop Transport    Comunicazione distribuita, relay, P2P │
├─────────────────────────────────────────────────────────┤
│ Hardware & OS     Linux, Windows, macOS, Android,       │
│                   ESP32, ID115                          │
└─────────────────────────────────────────────────────────┘
```

| Componente          | Responsabilità                                |
| ------------------- | --------------------------------------------- |
| **Loop Core**       | Nucleo minimale e stabile                     |
| **Loop Agent**      | Daemon installato sui dispositivi             |
| **Loop Node**       | Dispositivo partecipante                      |
| **Loop Bridge**     | Gateway verso dispositivi e servizi esterni   |
| **Loop Capability** | Funzionalità esposta attraverso un'interfaccia comune |
| **Loop FS**         | Filesystem virtuale                           |
| **Loop CLI**        | Interfaccia a riga di comando                 |

Il core non deve contenere logica applicativa, integrazioni specifiche o intelligenza artificiale. Le funzionalità appartengono alle estensioni.

## Sicurezza

Loop deve adottare un modello Zero Trust. L'appartenenza a una portante non conferisce automaticamente accesso alle sue risorse.

Ogni dispositivo possiede un'identità crittografica, autorizzazioni granulari e revocabili, comunicazioni cifrate e privilegi minimi. Le estensioni devono essere isolate e il core deve rimanere sufficientemente piccolo da poter essere verificato.

Nessuna capacità di esecuzione remota arbitraria deve essere abilitata per impostazione predefinita. Anche la compromissione di un singolo nodo non deve conferire automaticamente il controllo degli altri.

## Permanenza e sostituibilità

La caratteristica distintiva di Loop è la **resistenza all'obsolescenza**.

Strumenti come n8n, Node-RED, Home Assistant, Gmail e i coding agent devono poter essere integrati, utilizzati e successivamente abbandonati senza compromettere l'ecosistema.

I principi costituzionali di Loop sono:

1. Nessuna applicazione specifica deve essere indispensabile.
2. Le automazioni appartengono all'utente.
3. I dati devono essere accessibili anche senza Loop.
4. I protocolli e i formati devono essere aperti.
5. Ogni componente deve essere sostituibile.
6. Il core deve evolvere lentamente.
7. La dismissione di una tecnologia deve essere prevista fin dalla sua introduzione.

L'ecosistema deve poter accompagnare una persona per decenni, accumulando valore senza costringerla periodicamente a ricominciare.

## Esperienza operativa

Loop costruisce uno stato personale condiviso, attraverso il quale dispositivi e servizi possono collaborare.

### Personal Loop — vista dimostrativa

| Indicatore            | Valore          |
| --------------------- | --------------- |
| Dispositivi online    | 5               |
| Coding agent attivi   | 3               |
| Dispositivo attivo    | PC ufficio      |
| Progetto corrente     | MorseOS         |
| Prossimo impegno      | Tra 25 minuti   |
| Email da gestire      | 4               |
| Braccialetto ID115    | Raggiungibile   |
| Build sulla VPS       | Completata      |

Le esperienze fondamentali sono:

- la gestione unificata delle notifiche;
- la visibilità delle attività distribuite;
- la condivisione degli appunti;
- la continuità tra dispositivi;
- le automazioni programmabili;
- la gestione delle interruzioni.

Esempi:

- Un appuntamento può far vibrare un ID115.
- Un coding agent può comunicare il completamento di un lavoro al dispositivo attualmente utilizzato.
- Un pulsante del braccialetto può attivare un'automazione autorizzata.
- Uno script può individuare una macchina che espone una determinata capacità.

L'AI è una risorsa di Loop, non un suo requisito.

## Dichiarazione e concretezza

Un ecosistema è **dichiarato** in un repository pubblico (per convenzione `myloop`) e
**realizzato** dalle macchine che lo raggiungono. La dichiarazione dice che cosa esiste;
chiavi SSH, password e accessi fisici (USB, Bluetooth) decidono che cosa è presente e da
dove passa. Un nodo esiste perché è dichiarato, anche quando è assente. Ricostruire un
ecosistema significa ripartire dal repository.

La sicurezza deve essere noiosa: Loop usa i meccanismi che esistono già (SSH, permessi
Unix) e referenzia i segreti dove si trovano, senza spostarli in un deposito proprio.

Dettagli: [MODELLO.md](MODELLO.md).

## Implementazione iniziale

| Tecnologia     | Impiego proposto                           |
| -------------- | ------------------------------------------ |
| Rust           | Agent Core                                 |
| Eclipse Zenoh  | Candidato per la comunicazione distribuita |
| FUSE           | Filesystem virtuale                        |
| SQLite         | Stato persistente locale                   |
| systemd --user | Esecuzione del daemon                      |
| mDNS           | Discovery locale                           |
| Bash           | Automazioni ed estensioni                  |
| ESP32          | Bridge per dispositivi embedded            |
| VPS            | Relay opzionale                            |

Sono scelte tecnologiche preliminari, non vincoli del paradigma. In particolare, il trasporto, il modello di autorizzazione e la semantica del filesystem distribuito devono ancora essere definiti e verificati.

L'interfaccia CLI potrebbe essere:

```sh
loop create personal
loop join personal
loop mount personal
loop status
loop devices
loop capabilities
loop leave personal
```

## Primo MVP

Il primo prototipo dovrebbe collegare due computer attraverso una portante autenticata, montare il namespace `~/Loop/personal/`, esporre risorse, scambiare eventi ed eseguire operazioni autorizzate.

Successivamente integrare Gmail, Google Calendar, coding agent, ESP32 e braccialetti ID115 con firmware personalizzato.

L'obiettivo iniziale non è avere molte funzionalità, ma dimostrare la solidità, la semplicità e la componibilità della portante.

---

# L O O P

**Personal Distributed Ecosystem**

**Everything connected. Nothing central.**

Loop non vuole essere l'ennesimo strumento da utilizzare, ma l'ambiente nel quale gli strumenti possono esistere.

I dispositivi cambiano. Le applicazioni scompaiono. Le tecnologie evolvono.

**Il Loop rimane.**
