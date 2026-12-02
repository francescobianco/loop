# Modello funzionale: dichiarazione e concretezza

> Come si usa un ecosistema Loop, prima di come è implementato.
> Riferimenti: [VISION.md](VISION.md), [ROADMAP.md](ROADMAP.md).

## L'idea in una frase

Un ecosistema Loop è **dichiarato** in un repository pubblico e **realizzato** dalle
macchine concrete che lo raggiungono. La dichiarazione dice *che cosa esiste*; la
concretezza (chiavi SSH, password, cavi USB, accoppiamenti Bluetooth) decide *che cosa
è presente adesso* e *da dove passa*.

## Livello 1 — Dichiarazione (pubblico, nel repository)

Ogni persona che vuole un ecosistema resistente al tempo lo dichiara in un repository,
per convenzione `myloop` (es. `francescobianco/myloop`).

- **Un Loop è un singolo file YAML** (`lab.yaml`, `family.yaml`, `work.yaml`).
  Per avere più Loop si creano più file.
- **I Loop non si annidano**: ogni file è indipendente.
- Il file dichiara tutte le risorse del Loop: computer, dispositivi, servizi, agenti.
- **Nessun segreto**, solo ciò che esiste; testo leggibile senza Loop (principio 3),
  versionato, condivisibile.

```
myloop/
├── README.md
├── lab.yaml
└── family.yaml        # un altro Loop, se serve
```

```yaml
# lab.yaml
loop: lab
description: Il mio laboratorio
owner: francescobianco

resources:
  yoga7:
    kind: computer
    description: Notebook Lenovo Yoga 7
    os: linux
```

Il formato delle risorse è in definizione: si costruisce a partire dal Loop reale `lab`.

**Un nodo esiste perché è dichiarato**, anche quando è spento, perso o non ancora
costruito. Togliere una risorsa dal file è dismetterla; aggiungerla è progettarla.

## Livello 2 — Concretezza (privato, sulle macchine)

La presenza di un nodo non si dichiara: **si ha o non si ha**. Dipende da fatti concreti
che esistono già, fuori da Loop:

| Fatto concreto                            | Dove sta già                    |
| ----------------------------------------- | ------------------------------- |
| Chiave SSH per entrare in `office`        | `~/.ssh/` di `notebook`         |
| Accoppiamento BLE con il braccialetto     | stack Bluetooth di `office`     |
| Token OAuth di Gmail                      | una variabile d'ambiente su `vps` |
| ESP32 collegato via USB                   | `/dev/ttyUSB0` di `office`      |
| Password di un servizio                   | il password manager dell'utente |

Loop **non sposta questi segreti e non li duplica in un suo deposito**: li referenzia
dove sono. Se una password vive solo come variabile d'ambiente su una macchina precisa,
allora per usare quel servizio si passa da quella macchina. Non è una regola scritta da
qualche parte: è la conseguenza operativa di dove sta la password.

### Il filo d'Arianna

Per raggiungere un nodo, Loop segue la catena dei fatti concreti:

```
io (notebook) ──ssh──▶ office ──ble──▶ wristband
   chiave in ~/.ssh      accoppiamento BLE di office
```

`cat ~/Loop/personal/devices/wristband/battery` da `notebook` funziona perché esiste
questa catena, non perché una policy dice che deve funzionare. Se la catena si spezza
(office spento, chiave rimossa) il nodo resta dichiarato ma diventa assente.

Il percorso **si ricava**, non si progetta. Gli `hints` nel repository aiutano a
cercare, ma la verità è sempre quella concreta.

### Fonti concrete

Loop trova i fatti concreti in **fonti** che esistono già sulla macchina. Ogni fonte
risponde alla stessa domanda: *da qui, come raggiungo questa risorsa?*

| Fonte | Cosa dice | Stato |
| ----- | --------- | ----- |
| [`~/.hosts`](https://github.com/francescobianco/dothosts) | indirizzo, utente, password, estensioni, per nome | **standard** |
| `~/.ssh/config`, `~/.ssh/` | alias, chiavi, `ProxyJump` | previsto |
| variabili d'ambiente | token e segreti di servizi | previsto |
| accoppiamenti Bluetooth, `/dev/tty*` | dispositivi fisici collegati | previsto |

`~/.hosts` è la fonte standard: un file di testo per utente, una riga per host, campi
`chiave=valore` (specifica in [dothosts](https://github.com/francescobianco/dothosts)).
La risorsa dichiarata nel Loop e il record in `~/.hosts` si collegano per **nome**:

```yaml
# lab.yaml (pubblico)
resources:
  proxy:
    kind: computer
```

```
# ~/.hosts su yoga7 (privato, chmod 600)
host=203.0.113.7  name=proxy  user=root  password=…
```

Da `yoga7` la risorsa `proxy` è raggiungibile perché `~/.hosts` di yoga7 ha un record
`proxy`. Su una macchina senza quel record, `proxy` resta dichiarata ma non raggiungibile
da lì. `~/.hosts` non è l'unica fonte: le altre si aggiungono senza cambiare il modello.

### Nodi mobili

Alcune risorse non hanno un indirizzo fisso: un braccialetto è raggiungibile da qualunque
computer gli sia vicino. Nel file del Loop si dichiarano **mobili**, con il collegamento
e i nodi che possono fargli da ponte:

```yaml
  fh-mos:
    kind: device
    mobile: true
    link: ble
    ble_name: FH-MOS
    via: [yoga7, intel5]
```

Ogni nodo in `via` è un percorso possibile. Dal nodo locale Loop verifica il collegamento
direttamente (per esempio con una scansione BLE). Per un nodo remoto verifica di poterlo
raggiungere; l'ultimo salto (remoto → braccialetto) richiede un agente su quel nodo. La
risorsa è presente se almeno un percorso funziona, e `loop ls` mostra il nodo che la
raggiunge in quel momento (non tutti i percorsi possibili, che possono essere molti):

```
├── intel5  computer   ○ assente        ~/.hosts → 192.0.2.10:22
└── fh-mos  device*    ● presente       via yoga7 (ble)
```

## Stati di un nodo

| Stato          | Significato                                          | Nel filesystem                    |
| -------------- | ---------------------------------------------------- | --------------------------------- |
| **dichiarato** | è nel repository                                     | la directory esiste               |
| **raggiungibile** | esiste una catena concreta verso di lui da qui    | `status` = `reachable`            |
| **presente**   | la catena funziona in questo momento                 | le risorse rispondono             |
| **assente**    | dichiarato, ma nessuna catena funziona ora           | `status` = `absent`, letture → `EHOSTDOWN` |

```sh
$ ls ~/Loop/personal/devices/
notebook  office  vps  wristband

$ cat ~/Loop/personal/devices/wristband/status
absent        # dichiarato, ma office è spento

$ cat ~/Loop/personal/devices/wristband/path
notebook → office (ssh) → wristband (ble)
```

## Ricostruire un ecosistema

Il repository è la ricetta, le macchine sono la cucina.

```sh
# Su una macchina nuova o reinstallata
loop build francescobianco/myloop      # legge la dichiarazione
loop status                            # cosa è presente, cosa manca e perché
loop mount personal                    # ~/Loop/personal/
```

`loop build` non inventa i segreti: per ogni nodo cerca il filo concreto a partire da
questa macchina e, quando manca un anello, **lo chiede indicando dove trovarlo**:

```
wristband   assente   serve un accoppiamento BLE: è su office, office è raggiungibile
gmail       assente   serve GMAIL_TOKEN: dichiarato su vps (env), vps non raggiungibile
office      presente  via ssh (~/.ssh/id_ed25519)
```

Aggiornare l'ecosistema significa modificare il repository e ripetere `loop build`.

## 9P: il filesystem è il protocollo

Ogni nodo presente esporta le proprie risorse come un server **9P** (il protocollo di
Plan 9 per i filesystem remoti, aperto e stabile da decenni). `~/Loop/personal/` è la
composizione degli export dei nodi, più una directory segnaposto per ogni nodo dichiarato
ma assente.

Il trasporto più semplice è **9P dentro SSH**:

```sh
ssh office loop-agent export      # 9P su stdin/stdout, nessuna porta aperta
```

- l'autenticazione è quella di SSH (`authorized_keys`, `known_hosts`);
- il filo d'Arianna attraverso più macchine è un `ProxyJump` di SSH;
- un dispositivo senza SSH (BLE, USB, ESP32) è esportato come file dal nodo che lo
  raggiunge concretamente: il nodo fa da ponte;
- quello che un nodo esporta a una certa chiave lo decide un file di testo sul nodo,
  come `authorized_keys`.

Niente token, niente blockchain: **la sicurezza è noiosa**, ed è quella che esiste già.

## Automazioni

**Le automazioni non stanno nella dichiarazione del Loop.** Il file `lab.yaml` dice che
cosa esiste; un'automazione dice che cosa fare, e questo è un altro mestiere. Le
automazioni sono **script** posizionati nel filesystem virtuale, al livello del Loop, e
operano sul namespace con gli strumenti Unix di sempre:

```
~/Loop/lab/
├── devices/
│   ├── yoga7/
│   ├── intel5/
│   └── fh-mos/
│       ├── status
│       └── notify
├── events                       # flusso degli eventi del Loop
└── automations/
    └── ciao-braccialetto        # script eseguibile
```

```sh
#!/bin/sh
# ~/Loop/lab/automations/ciao-braccialetto
# Ogni volta che un nodo raggiunge il braccialetto, gli manda "ciao".
tail -F ~/Loop/lab/events | while read -r resource state via; do
  [ "$resource" = fh-mos ] && [ "$state" = present ] &&
    echo ciao > ~/Loop/lab/devices/fh-mos/notify
done
```

Lo script non sa nulla di Bluetooth, di quale nodo fa da ponte o di come si parla con il
braccialetto: legge eventi e scrive su un file. Funziona perché il filesystem virtuale
inoltra la scrittura su `fh-mos/notify` al nodo che in quel momento lo raggiunge, e quel
nodo la consegna al dispositivo.

### Chi parla con i dispositivi: i driver, fuori da Loop

Il protocollo di un dispositivo **non sta in Loop**. Sta in un **driver**: un programma
che esiste già sulla macchina ponte e che Loop usa, come usa SSH. Se il driver viene
sostituito, gli script non cambiano, perché continuano a scrivere sugli stessi file.

Per i braccialetti il driver naturale è già presente:
[btedge](https://github.com/francescobianco/btedge), il nodo Bluetooth a maglia che gira
su `yoga7` e `intel5`. btedge:

- rileva i dispositivi e li connette in automatico, attraverso il nodo che li sente meglio;
- contiene il protocollo di ogni famiglia di dispositivi negli *adapter*, che offrono
  azioni (`vibrate`, …);
- tiene una mesh tra i nodi: per Loop è anche una **fonte concreta di presenza** (vede
  `intel5` vivo anche quando la sua porta SSH non è raggiungibile da qui).

Da fare in btedge, non in Loop:

- un adapter per `FH-MOS` (MorseOS) con `vibrate` e `notify`;
- azioni con argomento (oggi `device.action("vibrate")` non accetta il testo da mandare).

Da fare in MorseOS: un comando che mostra un testo sullo schermo. Fino ad allora
`notify` può vibrare il messaggio in codice Morse.

### Notifiche del desktop e calendario, senza API di Google

Stesso schema: una fonte concreta diventa un file, uno script la collega al braccialetto.

**Obiettivo**: quando scatta un evento del calendario, la notifica arriva sul braccialetto.
**Vincolo**: niente API di Google, che obbligano a creare un client OAuth, custodire un
client secret e rinnovare i token.

**Idea**: il calendario è già sul desktop. GNOME, con l'account Google aggiunto in
*Impostazioni → Account online*, sincronizza il calendario tramite Evolution Data Server e
mostra i promemoria con `evolution-alarm-notify`. Ogni promemoria è una notifica sul D-Bus
di sessione (`org.freedesktop.Notifications.Notify`). L'autenticazione la gestisce GNOME:
Loop non vede token né segreti. È di nuovo il livello concreto: il calendario è presente
perché la sessione desktop di `yoga7` è aperta.

Un driver su `yoga7`, fuori dal core, ascolta il D-Bus ed espone le notifiche come file,
una riga per notifica (`app`, `titolo`, `testo` separati da tabulazione):

```
~/Loop/lab/devices/yoga7/notifications
```

```sh
#!/bin/sh
# ~/Loop/lab/automations/calendario-al-polso
# I promemoria del calendario arrivano anche al polso.
tail -F ~/Loop/lab/devices/yoga7/notifications | while IFS="$(printf '\t')" read -r app title body; do
  case "$app" in
    evolution*|*[Cc]alendar*|*[Rr]eminder*) echo "$title" > ~/Loop/lab/devices/fh-mos/notify ;;
  esac
done
```

Se domani il calendario arriva da un'altra parte (un altro desktop, un altro servizio),
cambia la fonte; il braccialetto e il resto dell'ecosistema non se ne accorgono.

**Verificato su yoga7 (2026-12-02)**:

- `dbus-monitor --session` cattura le notifiche **senza permessi di root** (prova con
  `notify-send`).
- Ogni notifica compare **due volte** sul bus (dall'applicazione a GNOME Shell, poi
  inoltrata): il driver deve eliminare i doppioni.
- `evolution-alarm-notify` ed `evolution-calendar-factory` sono attivi.
- Oggi in GNOME Online Accounts **non c'è un account Google**: va aggiunto.
- Da verificare al primo promemoria reale: il nome dell'applicazione (`app`) con cui
  arrivano i promemoria, per filtrarli con precisione.

**Limite**: le notifiche esistono solo mentre una sessione desktop è aperta. Se anche
`intel5` le inoltra, lo stesso promemoria arriverebbe due volte: è di nuovo la domanda
"chi esegue le automazioni una volta sola".

### La verifica (2026-12-02)

L'automazione "ogni volta che il braccialetto viene raggiunto da un nodo qualunque, si
connette e riceve *ciao*" ha messo alla prova il modello:

- **Confermato**: Loop non deve implementare il protocollo. Il driver (btedge) esiste già
  e sa fare connessione automatica, scelta del nodo ponte e azioni.
- **Scartato**: dichiarare le automazioni nel file YAML del Loop.
- **Adottato**: automazioni come script nel namespace, che usano eventi e file.

## Domande aperte

1. ~~Formato della dichiarazione~~: deciso, un file YAML per Loop, senza annidamento.
2. **Loop condivisi** (`family`, `work`): in quale repository vivono, e come si
   compongono le dichiarazioni di più persone?
3. **Riferimenti ai segreti**: per gli host il collegamento è il nome in `~/.hosts`.
   Per le altre fonti (variabili d'ambiente, BLE) serve una sintassi esplicita?
4. **Identità del nodo**: il nome dichiarato (`office`) corrisponde alla chiave SSH
   dell'host? Cosa succede quando si reinstalla una macchina con lo stesso nome?
5. **Assenza**: le letture su un nodo assente restituiscono errore o l'ultimo valore
   noto (con la sua data)?
6. **Chi esegue `loop build`**: ogni macchina per conto suo, oppure una macchina
   costruisce e configura anche le altre?
7. **Dove vivono gli script delle automazioni** in modo durevole: nel repository
   `myloop`, accanto al file del Loop (es. `lab/automations/`), o altrove? Il namespace
   è virtuale: serve un posto reale da cui proiettarli.
8. **Chi esegue le automazioni**: operano al livello del Loop, quindi vanno eseguite una
   volta sola anche se il Loop è montato su più nodi. Un nodo designato, il primo nodo
   presente, o altro?
9. **Formato degli eventi**: una riga di testo per evento (`risorsa stato via`)? Quali
   eventi esistono oltre ai cambi di presenza?
10. **Driver**: come dichiara un driver (btedge) quali risorse e azioni sa servire, e come
    Loop lo scopre su una macchina?
