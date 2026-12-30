# Microsoft Store

Pubblicato dalla 1.4.0: <https://apps.microsoft.com/detail/9NC0S27Z2CBF>.

OpenDocky va nello Store come pacchetto MSIX. Lo firma Microsoft, quindi non serve un certificato e l'avviso
SmartScreen non compare. Il programma è lo stesso dell'installer: all'avvio si accorge di essere nel pacchetto
(`crates/actions/src/package.rs`) e cambia queste cose.

| | Installer da GitHub | Microsoft Store |
|---|---|---|
| Dati | `%APPDATA%\OpenDocky` | `%LOCALAPPDATA%\Packages\<pacchetto>\LocalState\OpenDocky` |
| Dati di WebView2 | `%LOCALAPPDATA%\it.thecorpscloud.opendocky` | `LocalState\WebView` del pacchetto |
| Avvio con Windows | registro, chiave `Run` | attività di avvio del pacchetto |
| Aggiornamenti | dall'app, con `latest.json` | dallo Store; l'app non controlla niente |
| Windows | 10 e 11 | 10 dalla 2004 e 11 |
| WebView2, se manca | lo scarica l'installer | lo propone l'app all'avvio (`crates/actions/src/webview.rs`) |

Al primo avvio la copia dello Store parte da profili, immagini e impostazioni di quella installata da GitHub, se ci
sono, e li lascia dove sono. I backup dei profili non li copia. Poi le due copie vanno ognuna per conto suo.
Disinstallando quella dello Store Windows cancella anche i suoi dati.

Chi passa allo Store dovrebbe disinstallare la copia di GitHub (`%APPDATA%\OpenDocky` resta): ne gira una alla volta, e
se partono tutte e due con Windows la seconda apre la finestra della prima. Chi usa il tasto **Sessioni di Claude** deve
anche cambiare la cartella negli hook di Claude Code, perché è dentro i dati: quella giusta è scritta in
Plugin › Claude Code.

## Una volta sola (già fatto)

1. Account sviluppatore **individuale**, gratuito: <https://storedeveloper.microsoft.com>. Chiede un account Microsoft
   personale, un documento e un selfie. Il nome dell'editore è pubblico e non deve sembrare quello di un'azienda,
   altrimenti serve un account aziendale (regola 10.14).
2. Su Partner Center: nuovo prodotto, **app MSIX**, riserva il nome `OpenDocky`.
3. In *Product management › Product identity* ci sono tre valori. Copiali, uguali anche nelle maiuscole, in
   `packaging/msix/identity.env`. Non sono segreti: finiscono in ogni pacchetto.

   ```sh
   NAME="…"             # Package/Identity/Name
   PUBLISHER="CN=…"     # Package/Identity/Publisher
   PUBLISHER_NAME="…"   # Package/Properties/PublisherDisplayName
   DISPLAY_NAME="OpenDocky"
   ```

## A ogni versione

1. Alza il numero di versione come in [RILASCIO.md](RILASCIO.md) e unisci in `main`: l'informativa sulla privacy che lo
   Store controlla è quella lì. La quarta cifra la mette lo script ed è sempre 0.
2. `./scripts/build-windows.sh`, poi `./scripts/build-msix.sh`.
3. Su [Partner Center](https://partner.microsoft.com/en-us/dashboard/products/9NC0S27Z2CBF/overview): *Start update*,
   carica `dist/windows/OpenDocky.msix`, scrivi le novità nelle due lingue (*What's new in this version*) e invia con
   *Submit for certification*.

L'esito arriva di solito in poche ore, al massimo in tre giorni lavorativi. Se passa, la versione si pubblica da sola.

## Provare il pacchetto

Con la **Modalità sviluppatore** di Windows accesa non serve una firma. Chiudi prima l'altra copia di OpenDocky: ne
gira una alla volta.

```powershell
./scripts/build-msix.sh --dev     # da WSL
Add-AppxPackage -Register $env:USERPROFILE\opendocky-build\msix\AppxManifest.xml
Get-AppxPackage OpenDocky.Dev | Remove-AppxPackage     # per toglierlo, con i suoi dati
```

Va aperta dal menu Start («OpenDocky (Dev)»), senza opzioni: con `--dati` e `--senza-dispositivo` è una prova e si
comporta come fuori dal pacchetto.

Prima di inviare conviene anche il Windows App Certification Kit, che è lo stesso controllo automatico dello Store. Con il
pacchetto di prova installato, da PowerShell come amministratore:

```powershell
& "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe" test -packagefullname (Get-AppxPackage OpenDocky.Dev).PackageFullName -reportoutputpath $env:TEMP\opendocky.xml
```

L'esito deve essere `PASS`. La voce facoltativa «Eseguibili bloccati» non passa e va bene così: segnala le app che avviano
altri programmi, che è il mestiere di OpenDocky, e conta solo per Windows in modalità S.

## Cosa scrivere nell'invio

Partner Center è in inglese: tra parentesi il nome della pagina.

- **Prezzo e disponibilità** (*Pricing and availability*): gratis, tutti i mercati, pubblicazione appena certificata.
- **Proprietà** (*Properties*):
  - categoria *Utilities & tools*;
  - alla domanda sui dati personali rispondi *Yes*, con l'informativa
    <https://github.com/TheCorpsDev/opendocky/blob/main/PRIVACY.md>;
  - sito <https://github.com/TheCorpsDev/opendocky>, supporto <https://github.com/TheCorpsDev/opendocky/issues>;
  - togli la spunta al backup automatico dei dati su OneDrive.
- **Classificazione per età** (*Age ratings*): questionario IARC, tipo *utilità*. L'app non ha contenuti, acquisti, chat
  né posizione. Va rifatto solo se una versione nuova cambia le risposte.
- **Pacchetto** (*Packages*): l'avviso su `runFullTrust` è previsto. La motivazione va in *Submission options*.
- **Scheda** (*Store listings*): una per lingua, coi testi qui sotto. Il controller richiesto sta nella prima riga della
  descrizione, perché nella scheda non c'è un campo per i requisiti aggiuntivi. È l'unico modello che l'app riconosce
  (`crates/device`).
- **Schermate** (almeno una, meglio quattro o più, per lingua) e **logo** 300×300. Da Windows, con l'app compilata:

  ```powershell
  node app/e2e/screenshots.mjs target/release/opendocky-app.exe dist/store/it it
  node app/e2e/screenshots.mjs target/release/opendocky-app.exe dist/store/en en
  npx --prefix app tauri icon app/app-icon.svg -o dist/store -p 300
  ```

Prima di salvare una scheda aspetta che tutte le schermate siano caricate e contale: se un caricamento non riesce,
l'immagine manca senza nessun avviso. Dopo aver salvato riapri la scheda e controlla anche i termini di ricerca: nel
primo invio quelli inglesi non erano rimasti.

### Perché `runFullTrust`

In *Submission options*, al massimo 500 caratteri:

> OpenDocky is a Win32 desktop app (Rust and WebView2) that configures a USB controller with LCD keys. It needs full
> trust to talk to the controller over HID and to do what the user assigns to keys and knobs: open programs and files,
> send shortcuts and clicks, change the volume of single apps, switch audio output, manage windows and follow the
> foreground app. None of this is available to an app container. It never asks for administrator rights and installs no
> drivers or services.

### Note per la certificazione

In *Additional Testing Information*, nel menu a sinistra del prodotto, fuori dall'invio:

> OpenDocky configures the Ajazz AKP03E, a USB controller with 6 LCD keys, 3 buttons and 3 knobs. YOU CAN TEST IT
> WITHOUT THE DEVICE: the window shows a full on-screen copy of the controller. Without the hardware the status at the
> top reads "Waiting for the AKP03E: connect it to the PC." This is expected: you can still create profiles, assign
> actions and run them from the window.
>
> 1. Start the app. A short guide opens; press Esc to skip it.
> 2. Example profiles are already there. With editing off (the pencil at the top right), click a key on the drawing to
>    run its action. For example, on page 2 the "Calculator" key opens the Windows calculator. The Spotify and Discord
>    keys need those apps.
> 3. Turn the pencil on and click a key to change its action, title, image or colour. The column on the right lists all
>    the actions; drag one onto a key.
> 4. Closing the window leaves the app in the notification area, next to the clock. To quit, right-click its icon.
> 5. Device > Startup turns on starting with Windows. It is off by default.
> 6. The window uses Microsoft Edge WebView2, always present on Windows 11. If it is missing on Windows 10, at launch the
>    app says so and, only if you choose Yes, runs Microsoft's own WebView2 installer. The listing discloses it.
>
> No account is needed. The Spotify, Discord, Orbital, Claude Code and Tapo plugins are optional and concern software or
> devices the user already has; everything else works without them. The app needs no non-Microsoft driver or service.
> Updates come only from the Store: the GitHub updater in the source code is disabled in this package.

### Scheda in inglese

**Short description:** Set up the keys and knobs of your Ajazz AKP03E: apps, shortcuts, per-app volume, flows and
profiles. Free, open source, no account.

**Description:**

> Requires an Ajazz AKP03E rev. 2 USB controller (6 LCD keys, 3 round buttons, 3 knobs; USB ID 0300:3002). OpenDocky is an independent,
> open-source project and is not affiliated with Ajazz. Close the vendor software before using it: only one program at a
> time can talk to the device. On Windows 10 it also needs Microsoft Edge WebView2, a free Microsoft component: if it is
> missing, OpenDocky offers to install it at the first launch.
>
> OpenDocky is a small app to decide what every key and knob of your controller does. The window mirrors the device in
> real time: drag an action onto a key and it is there.
>
> KEYS
> Open apps, files, folders and websites. Press keyboard shortcuts, type text, enter passwords encrypted by Windows.
> Control media, microphone, audio output and windows. Show the clock, a timer, the PC status or what is playing.
> Every key can do different things on tap, double tap and long press.
>
> KNOBS
> Master volume, the volume of a single app, display brightness, page scrolling, or any action you like.
>
> FLOWS AND SWITCHES
> Run several actions one after the other with a single key, or alternate between two.
>
> YOUR LOOK
> Titles, colours, built-in icons, your own images, and one picture across all six keys.
>
> PROFILES, PAGES AND FOLDERS
> As many as you want. A profile can switch on by itself when you open an app.
>
> OPTIONAL PLUGINS
> Extra keys for Spotify, Discord, TP-Link Tapo smart plugs, Orbital and Claude Code, if you already use them.
>
> PRIVATE
> No account, no ads, no telemetry. Your settings stay on your PC.
>
> In English and Italian. The source code is on GitHub under the MIT licence. Product names belong to their owners.

**Features:** A live view of the device · Tap, double tap and long press · Per-app volume on the knobs · Flows with
pauses · Automatic profiles · Pages and folders · Your own images and icons · Protected backup of your profiles

**Search terms** (al massimo 7, di 40 caratteri; Invio dopo ognuno): macro pad, lcd keys, macro keyboard, volume mixer,
shortcuts, hotkeys, usb controller

### Scheda in italiano

**Descrizione breve:** Imposta tasti e manopole del tuo Ajazz AKP03E: app, scorciatoie, volume per app, flussi e
profili. Gratis, open source, senza account.

**Descrizione:**

> Richiede un controller USB Ajazz AKP03E rev. 2 (6 tasti LCD, 3 pulsanti tondi, 3 manopole; ID USB 0300:3002). OpenDocky è un progetto
> indipendente e open source, non affiliato ad Ajazz. Prima di usarlo chiudi il software del produttore: il dispositivo
> parla con un programma alla volta. Su Windows 10 serve anche Microsoft Edge WebView2, un componente gratuito di
> Microsoft: se manca, al primo avvio OpenDocky propone di installarlo.
>
> OpenDocky è una piccola app per decidere cosa fa ogni tasto e ogni manopola del controller. La finestra mostra il
> dispositivo in tempo reale: trascini un'azione su un tasto ed è già lì.
>
> TASTI
> Apri app, file, cartelle e siti. Premi scorciatoie, scrivi testi, inserisci password cifrate da Windows. Comanda
> musica, microfono, uscita audio e finestre. Mostra l'orologio, un timer, lo stato del PC o il brano in ascolto. Ogni
> tasto può fare cose diverse con un tocco, un doppio tocco o una pressione lunga.
>
> MANOPOLE
> Volume generale, volume di una singola app, luminosità dei display, scorrimento delle pagine o l'azione che vuoi.
>
> FLUSSI E INTERRUTTORI
> Più azioni una dopo l'altra con un tasto solo, oppure due azioni che si alternano.
>
> IL TUO ASPETTO
> Titoli, colori, icone integrate, immagini tue e un'unica immagine su tutti e sei i tasti.
>
> PROFILI, PAGINE E CARTELLE
> Quanti ne vuoi. Un profilo può attivarsi da solo quando apri un'app.
>
> PLUGIN FACOLTATIVI
> Tasti in più per Spotify, Discord, prese smart TP-Link Tapo, Orbital e Claude Code, se già li usi.
>
> PRIVATO
> Niente account, pubblicità o telemetria. Le impostazioni restano sul tuo PC.
>
> In italiano e in inglese. Il codice è su GitHub con licenza MIT. I nomi dei prodotti sono dei rispettivi proprietari.

**Funzioni:** Il dispositivo dal vivo nella finestra · Tocco, doppio tocco e pressione lunga · Volume per app sulle
manopole · Flussi con pause · Profili automatici · Pagine e cartelle · Immagini e icone tue · Copia protetta dei profili

**Termini di ricerca:** macro pad, tasti lcd, tastiera macro, mixer volume, scorciatoie, controller usb
