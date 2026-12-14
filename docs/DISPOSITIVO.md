# Ajazz AKP03E: dati raccolti

Fatti verificati sul dispositivo dell'autore (16 novembre 2026) o letti nel codice dei progetti
citati. Dove un dato è stimato è scritto.

## Identificazione

| Dato | Valore | Fonte |
|---|---|---|
| Modello | AKP03E rev. 2 | software Ajazz: `DeviceUUID` = `AKP03EV25` |
| USB VID:PID | `0300:3002` (rev. 2); `0300:1002` la prima revisione | opendeck-akp03 |
| Famiglia | Mirabox N3 (stesso protocollo: AKP03, AKP03R, Soomfon SE, …) | opendeck-akp03 |
| Griglia esposta dal software Ajazz | `columns: 4, rows: 3` | evento `deviceDidConnect` |

## Controlli

- 6 tasti LCD (3×2), 3 tasti tondi senza display, 3 manopole (encoder infiniti, premibili).
- Coordinate inviate dal software Ajazz nei payload:
  - manopola grande: colonna 3, riga 0
  - manopola piccola sinistra: colonna 3, riga 1
  - manopola piccola destra: colonna 4, riga 1
- In OpenDeck le manopole sono `Encoder` 0, 1, 2 (0 = grande, "middle/top" in opendeck-akp03).
- Eventi manopola: `dialRotate` con `ticks` (±1 per scatto, più scatti se si gira veloce),
  `dialDown`, `dialUp`. Una pressione genera un solo `dialDown` (verificato).

## Geometria (per il disegno)

Misurata su una foto frontale; unità in percentuale della larghezza del corpo
(proporzioni del corpo 396 × 250, ≈ 1,584 : 1; raggio angoli ≈ 3,6%). Valori stimati dalla foto.

| Elemento | x | y | lato/diametro |
|---|---|---|---|
| Tasti LCD (col c, riga r) | 11,1 + 15,3·c | 10,1 + 14,65·r | 12,1 |
| Tasti tondi | 12,4 · 27,5 · 43,2 | 45,7 | 10,6 |
| Manopola grande | 64,2 | 9,9 | 23,2 |
| Manopole piccole | 60,65 · 80,35 | 43,65 | 11,1 |

`x`, `y` = angolo in alto a sinistra; `y` nella stessa unità della larghezza (altezza totale
63,13).

Aspetto: corpo piatto nero opaco; tasti LCD in vetro nero quasi a filo; tasti tondi neri concavi
con anello lucido; manopole nere con piano spazzolato concentrico e base ad anello, senza
indicatore.

## Cosa offre il driver (mirajazz 0.16, letto nel codice il 7 dicembre 2026)

Dati letti nel codice e nel README di [mirajazz](https://github.com/4ndv/mirajazz), non ancora
provati sul dispositivo.

- **Protocollo**: nel README i dispositivi AKP03 "rev. 2, PID che inizia con 3" sono in
  `protocol_version = 3` (pacchetti da 1024 byte, serial unico, schermo da cancellare con un
  comando extra gestito dalla libreria). Questa versione **distingue pressione e rilascio** di
  tasti e manopole (quindi la pressione lunga si può fare) e **supporta le GIF**.
- **Immagini dei tasti**: nell'esempio per l'AKP03R (modello gemello, PID `1003`) sono
  **JPEG 60×60**, rotazione 0, nessuno specchio. Il valore per l'AKP03E rev. 2 è da confermare.
- **Conteggi nell'esempio**: 9 tasti e 3 encoder. I 3 tasti tondi contano quindi come tasti,
  oltre ai 6 LCD; gli indici esatti vanno confermati.
- **Funzioni**: connessione, luminosità, `set_button_image` / cancellazione, `keep_alive`,
  `sleep`, `shutdown`, `reset`, lettura degli eventi di tasti e manopole; opzionali LED,
  vibrazione e colori (non detto che l'AKP03E li abbia).
- **Il driver non contiene** la mappa dei controlli né le dimensioni dei display: sono dati per
  dispositivo, che mette chi lo usa (riferimento: i plugin di OpenDeck, GPL, da leggere senza
  copiare).
- **Limiti noti**: su Windows la versione del firmware non si legge (la libreria HID non supporta
  i feature report); dipende da tokio.

## Già confermato sul dispositivo

- **7 dicembre 2026**: `opendocky-probe --cerca` (solo enumerazione, senza aprire il dispositivo),
  eseguito su Windows con mirajazz 0.16, **trova `0300:3002`** con lo stesso
  seriale che il software Ajazz salva nei profili (`DeviceSerialNumber`).

- **7 dicembre 2026, prima prova (opendocky-probe 0.1.0)**, parziale, interrotta alla fase 2:
  - la connessione con **protocollo 3** riesce; il firmware non si legge (`None`), come previsto
    su Windows;
  - **JPEG 60×60** mostra le immagini sui display;
  - i tasti con display sono gli **indici 0-5**, nell'ordine di lettura (riga sopra da sinistra
    a destra, poi riga sotto);
  - con rotazione 0 e senza specchio l'immagine **non** era orientata correttamente (a detta
    dell'autore appariva girata): l'orientamento giusto è da trovare;
  - a un invio successivo i display sono rimasti sul simbolo del firmware: causa probabile la
    mancanza del keep-alive in quella versione (il plugin AKP03 di OpenDeck lo manda ogni 15 s),
    da confermare con la versione 0.1.1.

## Confermato con la prova completa (opendocky-probe 0.1.1, 7 dicembre 2026)

Mappa completa in `mappa-akp03e.json` (18 controlli su 18).

**Collegamento e display**
- Protocollo **3**, 9 tasti e 3 manopole. Il firmware non si legge su Windows.
- Immagini: **JPEG 60×60, rotazione 90° in senso orario, nessuno specchio**.
- I display sono gli **indici 0-5** in ordine di lettura (riga sopra da sinistra a destra, poi
  riga sotto) per l'invio delle immagini.

**Codici in ingresso** (byte 9; byte 10 = 1 premuto, 0 rilasciato)

| Controllo | Codice |
|---|---|
| Tasti con display, in ordine di lettura | `0x01` … `0x06` |
| Tasti tondi (sinistra, centro, destra) | `0x25`, `0x30`, `0x31` |
| Manopola grande: orario / antiorario / pressione | `0x51` / `0x50` / `0x35` |
| Manopola piccola sinistra: orario / antiorario / pressione | `0x91` / `0x90` / `0x33` |
| Manopola piccola destra: orario / antiorario / pressione | `0x61` / `0x60` / `0x34` |

Nota: i codici in ingresso dei tasti partono da 1, gli indici per le immagini da 0.

**Comportamenti**
- Tasti e pressione delle manopole mandano **pressione e rilascio** separati (pressione lunga di
  1,9 s rilevata): la pressione lunga si può implementare.
- La rotazione manda **un pacchetto per scatto**, senza contatore: 83 pacchetti in 3 secondi con
  rotazione veloce. L'accelerazione va calcolata dall'app; lo stato della rotazione è sempre 0.
- Dopo una rotazione veloce restano pacchetti in coda: chi legge deve smaltirli tutti.

**Verifica mirata (versione 0.1.2)**
- **Doppio tocco**: due pressioni distinte a 200 ms l'una dall'altra, ognuna con il suo rilascio
  (circa 100-120 ms di pressione).
- **Luminosità**: funziona (10%, 100% e 40% visibili). La risposta negativa della prima prova era
  una svista, non un limite del dispositivo.

**Ancora da verificare**
- **Standby, keep-alive e cavo**: prova saltata. Il keep-alive va tenuto comunque (ogni 10 s).
- GIF: non provate.

## Comportamenti osservati

- **Il dispositivo si apre anche mentre un altro programma lo usa** (7 dicembre 2026: collegamento
  e disegno riusciti con il software Ajazz in esecuzione). I due si sovrascrivono i display, quindi
  OpenDocky controlla i processi e aspetta che Ajazz e OpenDeck siano chiusi: quando trova il
  dispositivo e poi ogni 3 secondi. Li chiede direttamente a Windows (15 ms con 400 processi;
  `tasklist` ne impiegava circa 750 e fermava la lettura delle manopole).
- **Dimensione delle immagini: 64×64.** Anche 60×60 si vede, ma nel confronto affiancato
  (`opendocky.exe --confronto`, 7 dicembre 2026) è stato scelto 64.

## Prova della fase 2 (7 dicembre 2026)

Confermati sul dispositivo (dal log del programma): disegno dei tasti, pagine, cartelle, cambio di
profilo, luminosità, display spenti e riaccensione con un tocco, manopole; nessun errore e nessuna
disconnessione. In una seconda prova, confermati anche **pressione lunga, doppio tocco** e i **tre
tasti tondi**. Restano coperti solo dai test: ricaricamento dei file e riconnessione dopo aver
staccato il cavo.

- **Software Ajazz**: le impostazioni cambiate nel pannello non sempre arrivano al plugin con
  `didReceiveSettings`; vanno rilette dal `payload.settings` di ogni evento.
- **Software Ajazz**: il campo `controller` delle manopole vale `"Knob"` (OpenDeck usa
  `"Encoder"`); manifest con `SDKVersion: 1`, campo `Software`, icone PNG.
- **Software Ajazz**: non salva l'output dei plugin; riavvia subito un plugin chiuso (l'exe resta
  bloccato: per aggiornarlo si rinomina quello in esecuzione).
- **Firmware recente**: serve un keep-alive periodico (opendeck-akp03 0.11.0).
- **Dopo lo standby** le immagini vanno reinviate (opendeck-akp03 0.10.0).
- La risoluzione dei display dei tasti non è documentata ufficialmente: l'esempio di mirajazz per
  l'AKP03R usa 60×60, da confermare sull'AKP03E.

## Luminosità e display spenti

Osservato dal proprietario (8 dicembre 2026):

- Con il valore inviato così com'è, **80 sembra già il massimo**. L'app applica quindi una curva
  (valore/100)^2,2 prima di inviarlo: 80 → 61, 50 → 22.
- Con luminosità **0 la retroilluminazione resta visibile**. Per "Spegni i display" l'app manda
  anche sei immagini nere. Il comando di riposo del firmware (`HAN`) non è stato provato.

