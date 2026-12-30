# Architettura

Stato: **stack deciso** (7 dicembre 2026): da zero con Tauri 2 + Rust + mirajazz, Mixer integrato
in Rust, niente fork di OpenDeck. Le altre scelte sono in `DECISIONI.md`.

## Forma del prodotto

**Solo applicazione desktop, installabile.** Niente versione web e niente app per telefono: il
prototipo HTML gira nel browser soltanto perché è un prototipo.

- **Piattaforma**: Windows prima di tutto (è dove vive il dispositivo dell'autore). Tauri permette
  poi Linux e macOS, ma non sono un obiettivo iniziale.
- **Installazione**: installer Windows (`.exe` / `.msi`) come OpenDeck e il software Ajazz.
- **Finestra**: l'interfaccia web viene mostrata in una finestra nativa tramite WebView2, già
  presente in Windows 11 e installato se manca in Windows 10; nessun server, nessun browser da aprire.
- **Comportamento**: parte con Windows e resta nell'area di notifica, perché deve restare attiva
  per far funzionare tasti e manopole anche a finestra chiusa.
- **Dati**: tutto in locale (profili in JSON, password cifrate con l'account Windows). Nessun
  account, nessun cloud.
- **Aggiornamenti**: aggiornamento automatico dell'app (Tauri updater) da GitHub Releases.

## Stack

**Tauri 2 + backend Rust + interfaccia web** (deciso).

- **mirajazz è solo il driver.** Il backend Rust lo usa per parlare con l'AKP03E via HID: trovare
  il dispositivo, inviare le immagini ai tasti, leggere gli eventi di tasti e manopole,
  keep-alive e standby. Tutto il resto lo scriviamo noi: mappa del dispositivo, disegno dei
  display, profili, azioni, flussi, cambio profilo automatico, interfaccia.
- L'interfaccia web riprende il prototipo `opendocky.html` (CSS, disegno del dispositivo,
  interazioni) spezzato in componenti.
- **Il Mixer sta dentro l'app**, scritto in Rust (API audio di Windows): niente più plugin C# da
  ~50 MB, un'unica installazione leggera.
- **Plugin Stream Deck compatibili: dopo la prima versione**, se servirà. Non sono più un
  requisito: le azioni integrate bastano per la parità con Ajazz.

Alternativa scartata: **fork di OpenDeck** (Rust/Tauri + Svelte). Avrebbe dato subito gestione
plugin, profili e supporto AKP03, ma impone la licenza GPL-3.0 a tutta l'app e porta con sé un
frontend da sostituire comunque.

## Cosa riutilizzare

| Pezzo | Licenza | Come |
|---|---|---|
| [mirajazz](https://github.com/4ndv/mirajazz) (Rust) | MPL-2.0 | Dipendenza per il protocollo HID: immagini, tasti, encoder. MPL obbliga a condividere solo le modifiche ai suoi file. |
| Protocollo plugin Stream Deck / Stream Dock | SDK Mirabox MIT | **Rimandato** a dopo la prima versione: ospitare plugin come processi separati via WebSocket JSON (`-port -pluginUUID -registerEvent -info`). |
| [opendeck-mixer](https://github.com/TheCorpsDev/opendeck-mixer) (C#) | MIT | Non entra nell'app: serve come **riferimento** per portare in Rust volume per app, tasti volume, popup con icone ed estrazione delle icone dagli exe. |
| Prototipo `opendocky.html` | nostro | Specifica e base del frontend. |
| [OpenDeck](https://github.com/nekename/OpenDeck) | GPL-3.0 | Solo come riferimento (es. come ospita i pannelli impostazioni dei plugin). Copiarne codice rende l'app GPL. |
| [opendeck-akp03](https://github.com/4ndv/opendeck-akp03) | GPL-3.0 | Riferimento per mappature e correzioni del dispositivo (keep-alive, ridisegno dopo lo standby). |
| Software Ajazz | chiuso | Niente codice; solo compatibilità con il formato `.sdPlugin`. |

## Componenti

```
app (Tauri)
├─ device/      mirajazz: scoperta, connessione, keep-alive, invio immagini, eventi
├─ render/      disegno delle immagini dei 6 display (icona, titolo, badge cartella,
│               sfondo unico, display dinamici) → JPEG/PNG nel formato del dispositivo
├─ profiles/    modello dati (vedi SPECIFICA §2), salvataggio JSON, import/export
├─ actions/     azioni integrate (app, sito, scorciatoie, testo, password DPAPI, flussi…)
├─ audio/       mixer in Rust: volume master e per app, muto, tasti volume, popup con icone
├─ watcher/     app in primo piano → cambio profilo automatico
├─ ui/          frontend web (dal prototipo)
└─ plugins/     (dopo la prima versione) host WebSocket compatibile Stream Deck
integrazioni (Claude, GitHub CI, Orbital, VPS, WUD): moduli interni o plugin, da decidere
```

## Codice

```
crates/core     modello, salvataggio, navigazione, gesti, ingressi, disegno dei tasti, logica di
                controllo e schermata da mostrare
                (nessuna dipendenza dal dispositivo: `cargo test -p opendocky-core`)
crates/device   AKP03E tramite mirajazz: immagini, luminosità, keep-alive, ingressi
crates/engine   il motore: unisce core e device, collegamento e ricollegamento, eventi
crates/apps     app installate e loro icone (cartella virtuale AppsFolder di Windows)
crates/actions  esegue le azioni sul computer (apertura, tasti simulati, mixer), su un thread a parte;
                prove su Windows: `--example prova` (tasti fermati), `finestre` e `audio`
crates/app      programma senza interfaccia (a riga di comando) sopra il motore
app/            l'app con la finestra: interfaccia React + TypeScript (app/src) e Tauri
                (app/src-tauri). Si compila con `scripts/build-windows.sh`
probe/          programma di prova della fase 1
```

`./build.sh` esegue i test e compila per Windows il programma senza finestra. Il motore gira
identico nei due programmi: l'app Tauri lo esegue su un thread a parte e ne manda gli eventi alla
finestra.

## Fasi

1. **Dispositivo**: connessione con mirajazz, immagini statiche sui 6 tasti, eventi di tasti e
   manopole stampati a log.
2. **Modello e salvataggio**: profili, pagine, cartelle; invio al dispositivo.
3. **Interfaccia Configura** dal prototipo, collegata ai dati veri.
4. **Audio nativo**: il Mixer in Rust dentro l'app (volume master e per app, tasti volume, popup).
5. **Azioni integrate: parità con il software Ajazz** (tabella in SPECIFICA §0) e flussi.
   Qui si può disinstallare il software Ajazz.
6. **Display dinamici** e integrazioni (Claude, GitHub CI, Orbital, VPS, WUD).
7. **Dispositivo** (salvaschermo, regole), backup, aggiornamenti; **host plugin** compatibile
   Stream Deck e vista Plugin, se servono.

## Prima prova da fare

Il programma è in `probe/` (vedi `probe/README.md`). Prima di costruire altro: un piccolo programma Rust che, con il software Ajazz e OpenDeck chiusi,
si collega all'AKP03E con mirajazz, mostra un'immagine su un tasto e stampa gli eventi di tasti
e manopole. Serve a confermare mappa dei controlli, formato delle immagini e versione del
protocollo sul dispositivo vero (vedi `DISPOSITIVO.md`, "Da confermare col test").
