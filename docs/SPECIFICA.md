# Specifica funzionale

Tutto ciò che il prototipo `opendocky.html` mostra, descritto per poterlo sviluppare. Dove il
prototipo simula (dati vivi, invio al dispositivo) è indicato.

## 0. Prima versione: tutto quello che fa il software Ajazz

Obiettivo della prima versione: poter disinstallare il software Ajazz. Quindi **ogni azione della
sua libreria deve esistere**, con lo stesso effetto (e possibilmente meglio). Elenco preso dalla
libreria del software Ajazz "Stream Dock AJAZZ" 3.10 installato sul PC dell'autore.

| Software Ajazz | OpenDocky | Cosa fa | Impostazioni | Su |
|---|---|---|---|---|
| **Stream Dock AJAZZ** | | | | |
| Creare una cartella | Cartella | Altri tasti dentro un tasto, su una o più pagine; il primo torna indietro | nome, icona, simbolo cartella | tasto |
| Cambio di scena | Cambia profilo | Passa a un altro profilo | profilo di destinazione | tasto, tondo |
| Precedente / Prossimo | Pagina precedente / successiva | Cambia pagina, ricomincia dall'inizio dopo l'ultima | — | tasto, tondo |
| Vai alla pagina | Vai alla pagina | Salta a una pagina precisa | numero di pagina | tasto, tondo |
| Casella indicatore pagina | Indicatore pagina | Display che mostra la pagina attuale (es. 2/3) | — | tasto |
| Luminosità | Luminosità display | Regola la luminosità dei 6 display | valore o passo | tasto, manopola |
| Spegnere lo schermo | Spegni i display | Spegne i display; il primo tocco li riaccende senza eseguire azioni | — | tasto, tondo |
| **Cassetta degli attrezzi** | | | | |
| Sito | Sito web | Apre un URL nel browser predefinito | indirizzo, finestra separata | tasto, tondo |
| Hotkey | Scorciatoia | Invia una combinazione di tasti | si registra premendola | tasto, tondo |
| HotkeySwitch | Interruttore | Alterna due azioni e due aspetti | stati acceso/spento | tasto |
| Evento Mouse | Evento mouse | Clic, rotella, spostamento | tipo, pulsante, quantità | tasto, tondo, manopola |
| Aprilo | Apri file o cartella | Apre un file, una cartella o un programma con il programma predefinito | percorso | tasto, tondo |
| Aprire un'app | Apri app | Apre un'app scelta dall'elenco di quelle installate; se è aperta la porta avanti | app | tasto, tondo |
| chiusura | Chiudi app | Chiude l'app scelta o quella attiva | app | tasto, tondo |
| Testo | Testo | Scrive un testo salvato | testo, incolla o digita | tasto |
| Parola d'ordine | Password | Scrive una password cifrata con l'account Windows, mai esportata | password, Invio dopo | tasto |
| Multimedia | Tasto multimediale (+ Play/Pausa, Successivo, Precedente) | Tasti multimediali di Windows | play/pausa, avanti, indietro, stop, volume su/giù, muto | tasto, tondo |
| **Lettore audio** | | | | |
| Riproduci audio | Riproduci suono | Suona un file audio | file, volume, uscita, ripeti, ferma alla seconda pressione | tasto, tondo |
| Interrompi audio | Interrompi suoni | Ferma i suoni avviati dai tasti | — | tasto, tondo |
| **Passare da un dispositivo audio all'altro** | Cambia uscita | Alterna le uscite audio (cuffie ⇄ casse) | elenco uscite | tasto |
| **Mixer** (nostro plugin) | Volume master, Volume app | Volume e muto da manopola, con popup | app, passo, popup | manopola |

Tutte queste azioni sono nel prototipo (scheda **Azioni**) e si possono provare con "Simula".
In più, sempre nella prima versione: **Flusso di azioni** (il "Flusso operativo" di Ajazz),
cambio profilo automatico in base all'app attiva, avvio con Windows nell'area di notifica.

Fuori dalla prima versione: display dinamici e integrazioni (Claude, GitHub, Orbital, VPS, WUD),
vista Plugin, salvaschermo.

## 1. Struttura dell'app

Barra superiore + barra laterale con tre viste (instradate con l'hash: `#configura`, `#plugin`,
`#dispositivo`).

**Barra superiore**
- Nome app, chip del dispositivo collegato (modello, seriale, ID, pallino di stato).
- Stato di sincronizzazione: "Sincronizzato" / "Modifiche non inviate".
- "Cerca" (Ctrl+K), interruttore **Simula**, Annulla/Ripeti, **Invia al dispositivo** (Ctrl+S).

**Simula**: acceso, i clic sul dispositivo disegnato eseguono le azioni (in modo simulato); spento,
i clic selezionano soltanto il controllo da configurare.

## 2. Modello dei dati

```
Profilo
  id, nome, icona
  app            eseguibile che lo attiva in automatico (es. "Spotify.exe") o null
  pagine[]       ciascuna: { tasti[6], sfondo: null | "emblema" }
  tastiTondi[3]  { titolo, icona, img?, azione }
  manopole[3]    vedi sotto
  cartelle{}     del profilo: { nome, pagine[] } con { tasti[6], sfondo } per pagina; il primo tasto
                 è "Indietro" nella prima pagina, "Pagina precedente" nelle altre
(tasti tondi e manopole valgono per il profilo; pagine e cartelle possono sostituirne alcuni.
 Il formato salvato su disco è in MODELLO.md)

Tasto LCD (kind):
  app        apre un programma (percorso), se già aperto lo porta in primo piano
  site       apre un URL
  window     riduce a icona, ingrandisce o riporta normale la finestra di un'app (o quella in primo piano)
  hotkey     combinazione registrata premendola (es. ["Ctrl","Shift","T"])
  text       scrive un testo salvato
  password   scrive una password cifrata (DPAPI), mai esportata
  multi      flusso di passaggi: app | site | hotkey | text | wait | media | profile
  openfile   apre un file o una cartella con il programma predefinito
  nav        pagina precedente | successiva (della cartella aperta, se ne ha più d'una) |
             vai alla pagina N (del profilo) | spegni i display
  sound      suona un file audio (volume, uscita, ripeti); soundstop li ferma
  media      tasto multimediale di Windows
  toggle     due stati (titolo, icona, colore per ciascuno) legati a un flag
  cycle      alterna valori (es. uscita audio Cuffie/Casse)
  folder     apre una cartella (target)
  back       torna indietro (primo tasto delle cartelle)
  confirm    va tenuto premuto 1,2 s (es. deploy)
  live       display dinamico: spotify | claude | github | orbital | vps | wud | clock | page
  tapo       accende, spegne o inverte una presa smart Tapo in rete locale; il tasto mostra stato e watt
  empty      libero
  comuni: titolo, posizione titolo (alto/basso/nascosto), dimensione titolo, colore,
          icona | img (immagine caricata), badge cartella on/off, gesti

Manopola:
  bind: master | app (apps[] in ordine di priorità) | value (label, unità, min, max, v)
  passo per scatto, accelerazione, popup (Windows per il master, OpenDocky per le app)
  gesti: ruota, premi, ruota tenendo premuto, tieni premuto
  iconName | img (solo nel software: logo al centro del pomello, popup e ispettore)
```

## 3. Vista Configura

**Profili (menu in alto a sinistra, sopra il dispositivo)**: il pulsante col nome del profilo apre l'elenco, con badge **AUTO** se il
profilo ha un'app che lo attiva; da lì si crea un profilo, si duplica, si elimina (in due tempi) e si
apre la finestra delle impostazioni del profilo (nome, icona, app che lo attiva, profilo di sistema).
Realizzati; resta da fare l'esportazione.

**Barra in alto**: logo, stato del dispositivo, **Cerca** (Ctrl+K: tavolozza dei
comandi), luminosità, Annulla e Ripristina (solo icone) e **Log** (cassetto con gli ultimi eventi). A
sinistra una barra di icone passa tra Configura, Plugin e Dispositivo.

**Modifica** è una matita in alto a destra sopra il dispositivo, spenta all'avvio: spenta, un clic sul
tasto lo preme davvero; accesa, apre il suo menu e sopra il dispositivo compare la scritta «Modalità modifica
attiva».

**Guida al primo avvio**: sette passi che oscurano la finestra e illuminano un pezzo alla volta (tasti,
colonna delle azioni, Modifica, Plugin, Dispositivo). «Salta» o Esc la chiudono; non torna più, e si rivede
da Dispositivo › Informazioni. Chi aggiorna da una versione precedente non la vede da solo
(`tour_seen` nelle impostazioni).

**Banco con il dispositivo (centro)**
- Riproduzione frontale fedele dell'AKP03E (geometria in `DISPOSITIVO.md`), leggermente inclinata
  seguendo il puntatore.
- **Tasti LCD**: premendo si abbassano e lampeggiano; il contenuto cambia con un'animazione a
  ribaltamento (sfalsata tasto per tasto) quando si cambia pagina o cartella.
- **Tasti tondi**: neri e concavi come quelli reali; il logo (o l'icona caricata) sta al centro, in un
  cerchio con anello lucido e sfondo colorato, e sotto c'è il nome. Play/Pausa si illumina di azzurro
  quando il brano è in riproduzione.
- **Manopole**: il logo dell'app (o l'icona caricata) sta **al centro del pomello**, dritto mentre il
  pomello gira, dentro un anello scuro lucido con lo sfondo del colore dell'app. Si girano trascinando in cerchio (il pallino resta sotto il mouse: 270° sono tutta la corsa), con la rotella del mouse (un passo a scatto)
  o con ←/→ quando hanno il focus; doppio clic = pressione (il clic seleziona). Durante la rotazione compare un arco con il
  livello attorno alla manopola (rosso se muto) e il **popup del volume**. Il **pallino sulla ghiera
  indica il livello**: a 0 sta all'inizio dell'arco, a 100 alla fine, e oltre non va; segue anche i
  cambi fatti da Windows. Le ghiere che non regolano niente girano libere.
- Selezione: bordo ambra sul controllo selezionato.
- Trascinamento: un'azione dalla libreria o **un file immagine dal desktop** su un controllo.
- **Svuota**: in cima al pannello di ogni controllo, toglie aspetto e azioni (Ctrl+Z li riporta).
- **Cartelle**: nelle azioni di un controllo, "Apri cartella" fa scegliere quale (la prima volta la
  crea), con **Nome**, **Apri**, **Nuova** ed **Elimina cartella**. Eliminandola, i tasti che la
  aprivano tornano vuoti (Ctrl+Z riporta tutto); le cartelle che conteneva restano nel profilo.
- Sopra il banco: percorso (Profilo › Cartella › …) e il pulsante **Sfondo unico sui 6 tasti**, che
  apre un menu con l'emblema, un'immagine o una **tinta unita** (dodici colori più un selettore
  libero), oppure toglie lo sfondo. Il menu non si chiude da solo scegliendo un colore.
- Sotto: **miniature delle pagine** (colori dei tasti), "+" (pagina vuota in fondo, al massimo 99) ed
  **Elimina pagina** (quella che si vede; resta sempre almeno una pagina, i "Vai alla pagina" scalano
  e Ctrl+Z la riporta). Dentro una cartella sono le **pagine della cartella**, con gli stessi comandi,
  accanto a "Esci dalla cartella": una pagina nuova nasce col tasto "Pagina precedente", la cartella si apre
  sempre dalla prima e "Indietro" ne esce da qualsiasi pagina. Un tasto lasciato su una cartella va
  nel primo posto libero; se è piena nasce una pagina, e mentre lo si porta lì sopra c'è scritto.
  Per toglierlo lo si porta su "Esci dalla cartella": lasciato lì va nel primo posto libero della
  pagina, fermandosi si esce col tasto e si sceglie dove.
- **Log** (cassetto dalla barra in alto): ultimi eventi in stile protocollo (`dialRotate enc 0 +1 → …`,
  `keyDown 0,1 → …`, `willAppear …`).

**Menu del controllo**: un clic su un tasto, un tondo o una manopola apre un menu attaccato al
controllo (si chiude con Esc o con un clic fuori; resta sempre dentro la finestra). In alto
anteprima, nome e riassunto, e **Svuota**; sotto, due schede.
- **Azione**: una riga per ogni gesto (tocco, doppio tocco, pressione lunga; per le manopole rotazione,
  pressione, rotazione tenendo premuto e pressione lunga). Si accende una riga e si sceglie l'azione
  dalla colonna a destra, oppure si **trascina** l'azione sul controllo: compaiono le zone dei gesti e si
  rilascia su quella voluta. Ogni azione mostra i suoi campi (percorso, URL, registratore di
  scorciatoie, testo, password, editor dei passaggi del flusso con "Prova", app controllate da una
  manopola con passo, accelerazione e popup).
- **Aspetto**: titolo, posizione, simbolo cartella, colore (anche libero), immagine tua, griglia di
  icone da espandere; per gli interruttori titolo e colore di spento e acceso.
- Tasto libero: "Scegli un'azione" o "Solo un'immagine".

**Colonna delle azioni (a destra)**: il catalogo, con ricerca per titolo (il pulsante "Cerca anche nelle
descrizioni" allarga la ricerca), categorie e azioni da trascinare o da toccare per assegnarle al
controllo aperto; quelle incompatibili con il controllo sono disattivate. Si può **chiudere**: resta
una maniglia verticale «Azioni» sul bordo destro. Aperta o chiusa si ricorda anche dopo un riavvio
(`Settings.actions_open`).

| Categoria | Azioni |
|---|---|
| Sistema | Apri app, Apri file o cartella, Chiudi app, Sito web, Scorciatoia, Interruttore, Evento mouse, Testo, Password, Flusso di azioni |
| Audio | Volume master, Volume app, Microfono, Cambia uscita, Riproduci suono, Interrompi suoni |
| Media | In riproduzione, Play/Pausa, Successivo, Precedente, Tasto multimediale |
| Sviluppo | Sessioni Claude, Stato CI GitHub, Task Orbital, Salute VPS, Deploy, Aggiornamenti WUD |
| Info | Orologio, Meteo, Calendario, Nota |
| Navigazione | Cartella, Pagina precedente, Pagina successiva, Vai alla pagina, Indicatore pagina, Cambia profilo, Spegni i display, Luminosità display |
| Plugin | azioni portate dai plugin installati (es. OBS · Scena, VS Code · Comando) |

Corrispondenza con il software Ajazz: "Cassetta degli attrezzi" (Sito, Hotkey, HotkeySwitch,
Evento Mouse, Apri, Aprire un'app, chiusura, Testo, Parola d'ordine, Multimedia) → Sistema/Media;
"Flusso operativo" → Flusso di azioni; i plugin installati → Plugin.

## 4. Display dei tasti

- **Simbolo cartella**: livello fisso in basso a destra sopra il contenuto, così una cartella si
  distingue da un'app con la stessa icona; non dipende dall'icona o immagine sotto.
- **Sfondo unico**: un'immagine divisa sui 6 tasti (ogni tasto ne mostra la sua porzione) oppure una
  tinta unita (`color:#RRGGBB`); i tasti liberi mostrano solo lo sfondo.
- **Display dinamici**: Spotify (copertina, titolo scorrevole, avanzamento, play/pausa), Claude
  (badge pulsante con le sessioni in attesa), GitHub (pallini CI per repo, PR aperte), Orbital
  (task aperti), VPS (CPU con grafico), WUD (container da aggiornare), orologio.
- Nell'app reale tutto (badge compreso) va disegnato nell'immagine inviata al display.

**Immagine a display spenti** (richiesta dell'8 dicembre 2026; facoltativa, da fare per ultima):
"Spegni i display" può mostrare, invece del nero, il logo di OpenDocky (come faceva Ajazz col suo)
oppure un'immagine caricata e divisa sui 6 tasti. Il primo tocco riaccende come ora.

## 5. Popup del volume

Stesso disegno del plugin Mixer reale: icona dell'app (o icona caricata), nome, barra con
pomello, valore; "Muto" con barra grigia. Il master usa il popup di Windows (tasti volume simulati).

## 6. Vista Plugin

Filtri (Tutti, Installati, Aggiornamenti, categorie), ricerca, schede con stato (Installato,
Aggiorna a x.y.z). Dettaglio a destra: autore, versione, azioni aggiunte, Installa / Aggiorna /
Disinstalla. Badge con il numero di aggiornamenti sulla barra laterale.

## 7. Vista Dispositivo

Un menu a sinistra con nove pagine, in tre gruppi.
- **Schermo**: **Display** (luminosità, spegnimento con PC bloccato, immagine a display spenti: niente,
  emblema o un'immagine), **Salvaschermo** (orologio sui 6 tasti / sfondo / spento, dopo N minuti,
  anteprima), **Aspetto** (lo sfondo unico della pagina).
- **Applicazione**: **Lingua** (automatica, italiano o inglese), **Avvio** (con Windows), **Popup del
  volume** (anche sopra i giochi) e **Aggiornamenti** (stato dell'ultimo controllo, controllo
  automatico, scarico dalla pagina del rilascio quando non si installa da soli).
- **Dati**: **Backup** (esporta o importa i profili) e **Informazioni** (versione, modello, USB,
  firmware) con la plancia vuota.

Il cambio profilo automatico (un'app che attiva un profilo) si imposta nelle impostazioni del profilo.

## 8. Trasversali

- **Italiano e inglese**: finestra, scritte sui tasti, registro, avvisi e menu vicino all'orologio. Di
  partenza si segue la lingua di Windows; chi aggiorna resta in italiano. I nomi dati a tasti, pagine e
  profili non si traducono.
- **Annulla/Ripeti** (Ctrl+Z / Ctrl+Y) su ogni modifica, fino a 60 passi.
- **Ricerca globale** (Ctrl+K): profili, azioni da assegnare, viste, comandi.
- **Invia al dispositivo** (Ctrl+S) e indicatore di modifiche non inviate.
- Accessibilità: manopole con ruolo slider e tastiera, focus visibile, riduzione del movimento.
