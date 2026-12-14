# opendocky-probe

Programma di prova per l'Ajazz AKP03E. Serve a verificare, con il dispositivo vero e la libreria
[mirajazz](https://github.com/4ndv/mirajazz), le cose che nel progetto sono ancora ipotesi
(vedi `docs/DISPOSITIVO.md`, "Da confermare col test").

## Come si usa

1. **Chiudi il software Ajazz e OpenDeck**, anche dall'icona vicino all'orologio: tengono occupato
   il dispositivo.
2. Doppio clic su `opendocky-probe.exe`. Si apre una finestra che ti guida in italiano.
3. Alla fine trovi tre file accanto al programma: `prova.log`, `risultati.json`,
   `mappa-akp03e.json`.

Per controllare soltanto che il dispositivo venga visto, senza aprirlo né mandargli niente:
`opendocky-probe.exe --cerca`.

Il programma non cancella né modifica profili. Manda immagini di prova ai display, cambia la
luminosità e, se lo accetti, prova lo standby e il cavo scollegato. Le immagini dei tuoi tasti
tornano quando riapri il software Ajazz. Se qualcosa non risponde, basta staccare e riattaccare il
cavo.

## Verifica mirata

Doppio clic su `verifica.bat` (oppure `opendocky-probe.exe --verifica`): ripete solo il doppio tocco
e la luminosità, circa un minuto. Salva `verifica.log` e `verifica.json` senza toccare i file della
prova completa.

## Le fasi

| # | Fase | Cosa chiede |
|---|---|---|
| 1 | Connessione | niente |
| 2 | Display: formato, dimensione e orientamento delle immagini | dire cosa vedi |
| 3 | Mappa dei controlli: 6 tasti LCD, 3 tondi, 3 manopole (orario, antiorario, pressione) | premere o girare quello che chiede (Invio per saltare) |
| 4 | Comportamenti: pressione lunga, rotazione veloce, doppio tocco | tenere premuto, girare veloce, premere due volte |
| 5 | Luminosità | dire se vedi la differenza |
| 6 | Standby, keep-alive e cavo (facoltativa, circa 5 minuti) | premere un tasto, dire quando i display tornano al simbolo, staccare e riattaccare il cavo |

Con le immagini di prova, l'orientamento giusto è: **bordo rosso in alto, bordo giallo a sinistra,
numero leggibile, freccia bianca verso l'alto**.

## Compilare

```bash
./build.sh
```

Compila da Linux/WSL per Windows con Rust, Zig e cargo-zigbuild (vedi i requisiti in
`build.sh`). Risultato: `dist/opendocky-probe.exe`.

## Note tecniche

- Protocollo: prova prima la versione 3, poi la 2. 9 tasti e 3 manopole, come nell'esempio di
  mirajazz per l'AKP03R.
- Legge i pacchetti grezzi: iniziano con `ACK` (65 67 75), il codice del controllo è al byte 9 e
  lo stato (premuto/rilasciato) al byte 10.
- **Keep-alive**: dal collegamento in poi manda un comando ogni 10 secondi. Il firmware recente,
  senza, riporta i display al simbolo (il plugin AKP03 di OpenDeck lo manda ogni 15 secondi). Nella
  versione 0.1.0 mancava nelle prime fasi, e nella prima prova i display sono rimasti sul simbolo
  dopo un invio (causa probabile, non ancora confermata). La fase 6 lo ferma apposta per misurare dopo quanto succede.
- Le prove di orientamento provano prima le sole rotazioni, poi quelle con lo specchio. Rispondi
  `r` se i display sono vuoti: la stessa prova viene reinviata.
- Non prova le GIF: mirajazz 0.16 non ha una funzione per inviarle.
