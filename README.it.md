# OpenDocky

[English](README.md) | **Italiano**

Un configuratore open source per l'**Ajazz AKP03E** (6 tasti LCD, 3 tasti tondi, 3 manopole), pensato per
sostituire il software del produttore. Solo Windows.

**[Installalo dal Microsoft Store](https://apps.microsoft.com/detail/9NC0S27Z2CBF)** oppure
[scarica l'installer](https://github.com/TheCorpsDev/opendocky/releases/latest). È gratis in tutti e due i casi: vedi
[Installazione](#installazione).

L'interfaccia è in **italiano** e in **inglese**: segue la lingua di Windows e si cambia in Dispositivo › Lingua.

![La finestra principale: il dispositivo al centro, il catalogo delle azioni a destra e un menu che si apre sul tasto](docs/img/configure.png)

*Le immagini mostrano una configurazione vera, senza dispositivo collegato. I dati personali sono tolti e le
letture delle prese sono valori di esempio.*

## Perché

Il dispositivo è bello, il software che lo accompagna è pesante e limitato. OpenDocky è una piccola app
nativa che fa le stesse cose (e qualcuna in più), tiene le impostazioni in file leggibili sul tuo PC e non
chiede account. Nessuna telemetria: l'unica cosa che fa da sé in rete è chiedere a GitHub se c'è una
versione nuova, e si può spegnere (la versione del Microsoft Store non lo fa mai). I dettagli sono
nell'[informativa sulla privacy](PRIVACY.md#italiano).

## Cosa fa

### Si configura guardando il dispositivo

Al primo avvio una breve guida illumina un pezzo della finestra alla volta; si salta con Esc e si rivede da
Dispositivo › Informazioni.

La finestra rispecchia il dispositivo in tempo reale: pagine, cartelle, pressioni e rotazioni. Le
modifiche valgono e si salvano subito, con annulla e ripristina. La matita in alto a destra accende la
modifica: da spenta un clic preme il tasto, da accesa (lo dice una scritta sopra il dispositivo) ne apre il menu. Le azioni si trascinano sui tasti, pagine
e profili si riordinano, i tasti si scambiano e si portano su un'altra
pagina lasciandoli sulla sua miniatura (o sul «+», che ne crea una e lo mette al primo posto; fermandosi sulla miniatura la pagina si
apre e si sceglie il tasto con cui scambiarli), un tasto lasciato sopra una cartella ci entra (per scambiarli si trascina la cartella),
e con Ctrl+K si cerca tutto.

### Azioni

Aprire app, file e cartelle; siti (anche in una finestra nuova); scorciatoie da tastiera; scrivere o
incollare un testo; password cifrate col tuo account Windows; tasti multimediali; clic e rotella del mouse;
comandi sulle finestre; suoni con volume, uscita e ripetizione; muto, microfono e cambio dell'uscita audio;
luminosità; pagine, cartelle e profili; orologio, indicatore di pagina, timer (conto alla rovescia o Pomodoro, con un suono facoltativo alla fine), stato del PC (processore, memoria, disco o rete), richieste web e stato di un indirizzo (verde o rosso, controllato ogni 30 secondi). Sul tasto «Apri app» può comparire un puntino verde quando l'app è aperta. Il catalogo è una colonna a destra
che parte ridotta; fermandosi su una scheda si legge cosa fa. Ogni categoria ha il suo logo.

![Il catalogo delle azioni](docs/img/actions.png)

Un tasto può anche mostrare **cosa stai ascoltando** (Spotify, il browser, i lettori video): la copertina come
sfondo con titolo e artista, oppure solo la copertina. Premendolo metti in pausa e riprendi.

Ogni tasto LCD e tasto tondo può avere un'azione diversa per tocco, doppio tocco e pressione lunga.

### Aspetto a piacere

Titolo e posizione, colore, icone incluse o un'immagine tua (scegliendo un'app, il suo logo arriva da
solo).

![Aspetto di un tasto: titolo, colore, immagine e icone](docs/img/appearance.png)

Si può anche dividere un'immagine sola sui sei tasti, o dipingerli tutti con un solo colore, da
Dispositivo › Aspetto.

![Uno sfondo unico sui sei tasti](docs/img/wallpaper.png)

### Manopole che servono davvero

Volume generale, **volume delle singole app** (con un popup sullo schermo), luminosità dei display,
scorrimento della pagina, oppure un'azione girando a sinistra e una girando a destra.

![Le impostazioni di una manopola che regola il volume di un'app](docs/img/knobs.png)

### Flussi e interruttori

Più azioni in fila, anche con pause, in un tasto solo; oppure un tasto che alterna due azioni e due
aspetti.

![Un flusso di quattro passaggi](docs/img/flow.png)

### Cartelle, pagine e profili

Una cartella contiene altri sei tasti. I profili possono cambiare da soli quando un'app passa davanti.

![Dentro una cartella](docs/img/folder.png)

Spotify, Discord, Orbital, Claude Code, Tapo e le Impostazioni di Windows sono **plugin**: nella sezione «Plugin» si accendono, si spengono e si
impostano. Spento un plugin, le sue azioni escono dal catalogo e i suoi tasti restano, segnati «Spento». Sono
inclusi nell'app: non si scarica niente.

**Discord** ha tre tasti, muto, audio e webcam. Muto e audio premono le scorciatoie di Discord
(Ctrl+Maiusc+M e Ctrl+Maiusc+D), se non ne scegli altre; la webcam non ne ha una, quindi aggiungila in
Discord (assegnazioni dei tasti, «Keybinds») e scrivi la stessa nel plugin. I tasti non mostrano se sei muto.

I tasti possono mostrare anche i **conteggi di Orbital** (una dashboard personale per GitHub): pull request
aperte, controlli falliti, aggiornamenti di Dependabot o task, ognuno con la sua scheda. Servono l'indirizzo del tuo Orbital e una
chiave di sola lettura.

I tasti **Tapo** accendono e spengono le prese smart e ne mostrano lo stato (e, per le prese che li misurano,
i watt). Il plugin chiede l'account TP-Link: la password resta cifrata sul PC e OpenDocky parla con le prese
direttamente nella rete di casa, senza passare dal cloud. Comanda le prese singole (P100, P105, P110, P115,
P125, TP10), non le ciabatte. Un tasto Tapo può avere uno di diciassette disegni a colori di quello che è
attaccato alla presa: una lampada, un ventilatore, una macchina del caffè e così via.

![Due tasti Tapo accesi con i loro watt e i disegni da scegliere](docs/img/tapo.png)

**Spotify** ha i suoi tasti: casuale (spenta, casuale, casuale intelligente, come il suo pulsante) e ripeti, «mi piace» al brano in ascolto, la tua sezione playlist,
15 secondi indietro o avanti (anche su una manopola) e una playlist da aprire col link di «Condividi» (il tasto prende da Spotify nome e copertina, senza accessi). Per il
«mi piace» Spotify passa davanti un istante, il tempo di premere la sua scorciatoia.

Un tasto può mostrare anche le **sessioni di Claude Code**: quante lavorano e quante ti aspettano. Per
collegarlo vedi [Claude Code](#claude-code).

### Impostazioni del dispositivo

Luminosità, cosa mostrare a display spenti, spegnimento a PC bloccato, avvio con Windows, aggiornamenti, esporta e importa
dei profili (le password si possono togliere o proteggere).

Un **salvaschermo** facoltativo (di partenza spento) parte dopo qualche minuto senza toccare il dispositivo:
un orologio sui sei tasti, un'immagine, oppure display spenti. Il primo tocco lo chiude e basta.

![La pagina del dispositivo](docs/img/device.png)

## Installazione

Serve un PC a 64 bit (x64) con **Windows 11** o **Windows 10** (consigliata la versione 22H2). Su Windows 10
OpenDocky 1.6.0 è stato provato in una macchina virtuale 22H2, senza il dispositivo collegato: se qualcosa non
funziona, [apri una segnalazione](https://github.com/TheCorpsDev/opendocky/issues).

Prima di avviare OpenDocky chiudi il software Ajazz (e OpenDeck, se lo usi): il dispositivo parla con un
programma alla volta.

Il programma è lo stesso in tutte e due le versioni: scegline una, perché ne gira una copia alla volta.

### Microsoft Store (Windows 10 e 11)

Installalo dal [Microsoft Store](https://apps.microsoft.com/detail/9NC0S27Z2CBF). Non c'è l'avviso SmartScreen e agli
aggiornamenti pensa lo Store. Su Windows 10 serve la versione 2004 o successiva; se manca WebView2 di Microsoft, al
primo avvio OpenDocky propone di installarlo.

Se usi già la versione dell'installer, chiudila dall'icona vicino all'orologio prima di aprire quella dello Store. Al
primo avvio la versione dello Store copia profili, immagini e impostazioni; poi puoi disinstallare l'altra. I backup dei
profili non vengono copiati: restano in `%APPDATA%\OpenDocky`.

Le impostazioni stanno in `%LOCALAPPDATA%\Packages\TheCorpsDev.OpenDocky_h0tmv61796kgw\LocalState\OpenDocky`. Se
disinstalli l'app Windows le cancella: per tenere i profili, esportali prima.

### Installer (Windows 10 e 11)

Scarica l'installer (il file `.exe`) dall'[ultima versione](https://github.com/TheCorpsDev/opendocky/releases/latest)
e avvialo. Installa solo per il tuo utente, senza permessi di amministratore. L'installer non è firmato con un
certificato, quindi il browser può bloccare il download (in Edge scegli «Mantieni» dal menu accanto al file) e
Windows può mostrare l'avviso SmartScreen. La finestra usa WebView2 di Microsoft, già presente in
Windows 11; se manca lo scarica l'installer, quindi resta collegato a internet.

L'app installata cerca una versione nuova all'avvio e una volta all'ora, ti avvisa con una notifica di Windows
e la installa quando premi «Installa». Puoi spegnere il controllo nella pagina Aggiornamenti. Prima di partire,
l'aggiornamento viene controllato con la chiave di firma del progetto.

Le impostazioni stanno in `%APPDATA%\OpenDocky`.

### Compilarlo da sé

Servono [Rust](https://rustup.rs) (toolchain MSVC), i Build Tools C++ di Visual Studio,
[Node.js](https://nodejs.org) 22 o successivo e WebView2 (già presente in Windows 11).

```powershell
git clone https://github.com/TheCorpsDev/opendocky.git
cd opendocky\app
npm ci
npx tauri build
```

`opendocky-app.exe` finisce in `target\release`, l'installer in `target\release\bundle\nsis`.

## Claude Code

Il tasto **Sessioni di Claude** si basa su un piccolo comando,
[opendocky-claude.sh](integrations/claude-code/opendocky-claude.sh), che gli hook di Claude Code chiamano quando
una sessione lavora, aspetta o si chiude. Scrive un file per sessione nella cartella `claude` dei dati di
OpenDocky, con **solo lo stato**: niente messaggi né percorsi, e non manda niente in rete.

1. Scarica il file e mettilo dove vuoi.
2. Aggiungi queste righe a `~/.claude/settings.json`, al posto di `$SCRIPT` il percorso del file e di `$FOLDER`
   la cartella scritta in Plugin › Claude Code, di solito `C:/Users/TU/AppData/Roaming/OpenDocky/claude` (da WSL,
   `/mnt/c/Users/TU/AppData/Roaming/OpenDocky/claude`). La versione del Microsoft Store usa un'altra cartella: copia
   quella che ti mostra.
   Se hai già degli hook, aggiungili ai tuoi.

```json
{
  "hooks": {
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "sh '$SCRIPT' working '$FOLDER'", "timeout": 5 }] }],
    "PostToolUse": [{ "matcher": "*", "hooks": [{ "type": "command", "command": "sh '$SCRIPT' working '$FOLDER'", "timeout": 5 }] }],
    "PreToolUse": [{ "matcher": "AskUserQuestion|ExitPlanMode", "hooks": [{ "type": "command", "command": "sh '$SCRIPT' waiting '$FOLDER'", "timeout": 5 }] }],
    "PermissionRequest": [{ "matcher": "*", "hooks": [{ "type": "command", "command": "sh '$SCRIPT' waiting '$FOLDER'", "timeout": 5 }] }],
    "Stop": [{ "hooks": [{ "type": "command", "command": "sh '$SCRIPT' waiting '$FOLDER'", "timeout": 5 }] }],
    "StopFailure": [{ "hooks": [{ "type": "command", "command": "sh '$SCRIPT' waiting '$FOLDER'", "timeout": 5 }] }],
    "SessionEnd": [{ "hooks": [{ "type": "command", "command": "sh '$SCRIPT' end '$FOLDER'", "timeout": 5 }] }]
  }
}
```

«Ti aspetta» vuol dire che Claude ha finito o chiede qualcosa; dopo 30 minuti non conta più. Interrompendo
Claude non arriva nessun avviso: la sessione risulta al lavoro per altri 15 minuti al massimo.

## In arrivo

- Altre informazioni dal vivo sui tasti (stato dei server)
- Azioni pronte per altre app (browser, VS Code)
- Plugin scritti da altri, più avanti

## Sviluppo

Rust + [Tauri 2](https://tauri.app) + React.

| Percorso | Contenuto |
|---|---|
| `crates/core` | modello, salvataggio, navigazione, gesti, disegno dei tasti (senza dispositivo) |
| `crates/device`, `crates/engine` | comunicazione con l'AKP03E |
| `crates/actions`, `crates/apps` | cosa fanno i tasti su Windows, app installate e loro icone |
| `app/` | la finestra: React + TypeScript e Tauri |
| `crates/app` | lo stesso motore senza finestra |
| `docs/` | specifica, architettura, formato dei dati, note sul dispositivo, decisioni |
| `opendocky.html` | il prototipo interattivo da cui è nata l'interfaccia |

[GitHub Actions](.github/workflows/test.yml) lancia i test del motore e dell'interfaccia a ogni pull request.
Per lanciarli da sé:

```sh
cargo test -p opendocky-core -p opendocky-apps -p opendocky-actions
```

```sh
cd app && npm test
```

L'app accetta `--senza-dispositivo` (non tocca l'AKP03E) e `--dati <cartella>` (usa un'altra cartella dei
dati), utili per provare modifiche accanto a quella installata.

## Riconoscimenti

- [mirajazz](https://github.com/4ndv/mirajazz) (MPL-2.0), il protocollo del dispositivo
- [Simple Icons](https://simpleicons.org) (CC0) per i loghi di Spotify, Discord e Claude, che restano dei
  rispettivi proprietari
- [tapo](https://github.com/mihai-dinculescu/tapo) (MIT), libreria non ufficiale per i dispositivi Tapo di TP-Link;
  il nome e il logo Tapo sono di TP-Link
- [Phosphor Icons](https://phosphoricons.com) (MIT), vedi `assets/phosphor/LICENSE`
- [Tauri](https://tauri.app) e [resvg](https://github.com/linebender/resvg)

Progetti collegati: [ajazz-mixer](https://github.com/TheCorpsDev/ajazz-mixer) e
[opendeck-mixer](https://github.com/TheCorpsDev/opendeck-mixer), plugin del volume per altri software.

## Licenza

[MIT](LICENSE). OpenDocky è un progetto indipendente, non affiliato ad Ajazz o Mirabox né approvato da
loro. Nomi e marchi dei prodotti appartengono ai rispettivi proprietari.
