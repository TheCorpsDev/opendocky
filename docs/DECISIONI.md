# Decisioni

Cosa è deciso e cosa è ancora aperto. Aggiornare man mano. Per ogni scelta aperta c'è la
raccomandazione del momento, che non è una decisione.

## Decise

| # | Scelta | Decisione | Quando |
|---|---|---|---|
| 1 | Stack | **Da zero con Tauri 2 + Rust + mirajazz.** Niente fork di OpenDeck (GPL) | 7 dic 2026 |
| 5 | Mixer | **Integrato in Rust dentro l'app**, non più plugin separato in C# | 7 dic 2026 |
| 6 | Compatibilità plugin Stream Deck | **Rimandata** a dopo la prima versione, solo se servirà | 7 dic 2026 |
| 3 | Dispositivi supportati | **Solo AKP03E rev. 2** | 7 dic 2026 |
| 7 | Disegno delle immagini dei tasti | **In Rust** (SVG con resvg, icone del prototipo, font di Windows) | 7 dic 2026 |
| — | Cartelle | Appartengono al profilo, non sono condivise | 7 dic 2026 |
| — | Pagine delle cartelle | Una cartella ha una o più pagine. Con più d'una, "Pagina precedente/successiva" e "Indicatore pagina" valgono per le sue; con una sola, per quelle del profilo. "Vai alla pagina" porta sempre a quelle del profilo. La prima nasce con "Indietro", le altre con "Pagina precedente". Tondi e manopole diversi valgono per tutta la cartella | 30 dic 2026 |
| — | Tasti tondi e manopole | Per profilo; pagine e cartelle possono sostituirne alcuni | 7 dic 2026 |
| 4 | Framework dell'interfaccia | **React + TypeScript** (con Vite) | 7 dic 2026 |
| 15 | Compilazione dell'app | **Su Windows** (Rust MSVC + Build Tools 2019 già presenti), lanciata da WSL con `scripts/build-windows.sh`; `core` e i test restano su WSL | 7 dic 2026 |
| — | Modifiche dall'interfaccia | Subito sul dispositivo e salvate, con annulla/ripeti: niente pulsante "Invia" | 7 dic 2026 |
| — | Forma del prodotto | App desktop installabile, Windows per primo, niente web né mobile | 17 nov 2026 |
| — | Nome | OpenDocky | 17 nov 2026 |
| — | Dati | Tutto in locale, senza account né cloud; password cifrate con l'account Windows | 17 nov 2026 |
| — | Obiettivo della prima versione | Parità completa con il software Ajazz (SPECIFICA §0), per poterlo disinstallare | 17 nov 2026 |
| 9 | Importare i profili dal software Ajazz | **No**, non si fa | 11 dic 2026 |
| 2 | Licenza di OpenDocky | **MIT** | 14 dic 2026 |
| — | Prese smart | **Tapo**, con la libreria `tapo` (non ufficiale) ed email e password dell'account TP-Link: comandi in rete locale, password cifrata. Una password rifiutata non si riprova da sola, per non bloccare la presa | 16 dic 2026 |
| 11 | Avviso SmartScreen e firma | **Microsoft Store** con un pacchetto MSIX, che firma Microsoft, accanto all'installer non firmato di GitHub ([STORE.md](STORE.md)) | 24 dic 2026 |
| 13 | Repo pubblico o privato | **Pubblico**, ripartendo da una cronologia pulita | 14 dic 2026 |

## Aperte

| # | Scelta | Opzioni | Raccomandazione | Serve entro |
|---|---|---|---|---|
| 8 | Contenuto della prima versione | parità con Ajazz, flussi, cambio profilo automatico, area di notifica | Confermare il taglio; display dinamici, vista Plugin e salvaschermo dopo | prima della fase 2 |
| 10 | Modalità "Simula" nell'app vera | solo nel prototipo, oppure anche nell'app | Utile per sviluppare, non obbligatoria | fase 3 |
| 12 | Logo e icona dell'app | oggi c'è un segnaposto | Da disegnare, lontano da "Stream Deck" e "OpenDeck" | prima di pubblicare |
| 14 | Integrazioni (Claude, GitHub CI, Orbital, VPS, WUD): moduli interni o plugin | interni all'app, oppure plugin esterni | Moduli interni finché non c'è l'host plugin. Dal 14 dic 2026 Spotify, Discord, Orbital, Claude Code e le Impostazioni di Windows sono **plugin inclusi**: si accendono, spengono e impostano nella sezione Plugin | fase 6 |

Nota sul numero 14: nasce dalla decisione 6. Senza host plugin le integrazioni devono vivere
dentro l'app o come piccoli programmi collegati in altro modo.
