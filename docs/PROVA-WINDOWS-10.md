# Prova su Windows 10

Guida per una sessione di Claude Code aperta **su un PC con Windows 10**, con una persona davanti allo
schermo e l'AKP03E collegabile. OpenDocky risulta compatibile dal codice, ma lì non è mai stato provato:
questa prova serve a saperlo davvero.

## Per chi sta davanti al PC

1. Apri PowerShell (non come amministratore) e installa Claude Code: `irm https://claude.ai/install.ps1 | iex`
2. Chiudi e riapri PowerShell, scrivi `claude` e fai l'accesso. Se risponde che `claude` non esiste, usa
   `& "$env:USERPROFILE\.local\bin\claude.exe"`.
3. Scrivi: «Scarica lo zip di main del repo GitHub TheCorpsDev/opendocky, leggi docs/PROVA-WINDOWS-10.md e
   facciamo la prova insieme».

Tieni pronti l'AKP03E e due uscite audio, per esempio casse e cuffie.

## Regole per Claude

- Parla in italiano. **Un passo alla volta**: di' cosa fare e cosa deve succedere, poi aspetta la risposta.
- I passi segnati **[tu]** li fa la persona, quelli segnati **[Claude]** li fai tu. Non dare per riuscito un
  passo [tu] senza la sua conferma.
- Dopo ogni passo [tu] leggi le ultime righe di `%APPDATA%\OpenDocky\opendocky.log` e annota l'esito in
  `%USERPROFILE%\opendocky-prova\risultati.md`: se la sessione si chiude, si riparte da lì.
- Se un passo fallisce, raccogli prima le informazioni (registro, messaggio, schermata), poi decidete insieme
  se andare avanti. Un problema non ferma le altre prove, se non dipendono da quella.
- I comandi sono per Windows PowerShell 5.1: niente `&&`.
- Non chiudere programmi, non modificare Windows e non cancellare dati senza chiederlo.
- Se `%APPDATA%\OpenDocky` esiste già, su questo PC c'erano dei profili: fermati e chiedi cosa farne.

## 1. Stato di partenza [Claude]

Va fatto **prima** di installare: dopo non si capisce più se WebView2 c'era già.

```powershell
New-Item -ItemType Directory -Force "$env:USERPROFILE\opendocky-prova" | Out-Null
$v = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
"{0} {1} build {2}.{3}" -f $v.ProductName, $v.DisplayVersion, $v.CurrentBuild, $v.UBR
"64 bit: {0}, processore {1}" -f [Environment]::Is64BitOperatingSystem, $env:PROCESSOR_ARCHITECTURE
$id = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
foreach ($k in "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$id", "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$id") {
  $w = Get-ItemProperty $k -ErrorAction SilentlyContinue
  "WebView2 in {0} {1}" -f $k.Substring(0, 4), $(if ($w) { $w.pv } else { 'no' })
}
Get-Process | Where-Object ProcessName -Match 'opendocky|opendeck|stream ?dock|ajazz' | Select-Object ProcessName, Id
"Profili presenti: " + (Test-Path "$env:APPDATA\OpenDocky")
```

- La build deve essere **sotto 22000**: da lì in su è Windows 11, anche se il nome dice «Windows 10». L'ideale è
  19045 (22H2).
- Il processore deve essere `AMD64`: OpenDocky non parte su Windows a 32 bit né su Windows 10 per ARM.
- Se è in esecuzione il software Ajazz (o OpenDeck) va chiuso anche vicino all'orologio: il dispositivo parla
  con un programma alla volta.

## 2. Installazione [tu]

Si fa dal browser apposta: scaricando da PowerShell si salterebbero gli avvisi che vedono tutti.

1. Collega l'AKP03E.
2. Scarica `OpenDocky-setup.exe` dall'[ultima versione](https://github.com/TheCorpsDev/opendocky/releases/latest)
   e aprilo. In alternativa c'è la versione del Microsoft Store, dalla 1.6.0: lì salta il punto 3.
3. Con SmartScreen: «Ulteriori informazioni», poi «Esegui comunque».

**Deve succedere:** l'installazione finisce senza errori e senza chiedere l'amministratore.

[Claude] Controlla che ci sia `%LOCALAPPDATA%\OpenDocky\opendocky-app.exe` e ripeti il controllo di WebView2:
se prima mancava e ora c'è, l'installer l'ha scaricato davvero.

## 3. Finestra e dispositivo [tu]

1. Apri OpenDocky: compare la guida iniziale, non una finestra bianca. Seguila fino in fondo.
2. I sei display si accendono, con le stesse immagini della finestra e leggibili.
3. Premi i sei tasti e i tre tondi: la finestra segue ogni pressione.
4. Gira le tre manopole nei due versi e premile: la finestra segue ogni scatto.
5. Scollega e ricollega il cavo: dopo qualche secondo il dispositivo riparte da solo.

[Claude] Se il dispositivo non risponde, guarda se Windows lo vede (`VID_0300`, prodotto `3002` o `1002`):

```powershell
Get-PnpDevice -PresentOnly | Where-Object InstanceId -Match 'VID_0300' | Select-Object Status, FriendlyName, InstanceId
```

**Non sono errori:** i profili di partenza aprono anche programmi che qui possono mancare (Discord, Spotify,
Docker, `wt.exe`, `wsl.exe`), e «Spegni» a pagina 2 spegne i display finché non si tocca qualcosa.

## 4. Audio e popup [tu]

1. Accendi la matita in alto a destra, vai a pagina 3 e trascina su due tasti vuoti «Mixer volume» e
   «Cambia uscita audio». Poi spegni la matita.
2. Avvia un video in **Chrome** (o un brano in Spotify) e gira la seconda manopola: il volume cambia e sul
   desktop compare il popup con il logo dell'app. Con Edge non succede niente, ed è giusto: quella manopola
   regola solo Spotify e Chrome.
3. Gira la prima manopola: cambia il volume generale e compare il riquadro di Windows.
4. Premi «Mixer volume»: si apre la pagina delle Impostazioni con il volume di ogni app.
5. Con due uscite collegate premi «Cambia uscita audio»: il suono passa all'altra; premendo ancora, torna. È il
   punto più incerto, perché usa una funzione di Windows non documentata (`crates/actions/src/output.rs`).

## 5. Prove automatiche [Claude]

Usano una copia dell'app senza dispositivo e con dati usa e getta: non toccano i profili veri. Durante la prova
può comparire una seconda finestra. Serve Node 22 o successivo; se manca basta la versione da estrarre, che non
installa niente. Da un terminale **non** di amministratore, con lo zip del repo estratto in `opendocky-prova`:

```powershell
$ProgressPreference = 'SilentlyContinue'
$dir = "$env:USERPROFILE\opendocky-prova"
$n = ((Invoke-RestMethod https://nodejs.org/dist/index.json) | Where-Object { $_.lts } | Select-Object -First 1).version
Invoke-WebRequest -UseBasicParsing "https://nodejs.org/dist/$n/node-$n-win-x64.zip" -OutFile "$dir\node.zip"
Expand-Archive -Force "$dir\node.zip" $dir
& "$dir\node-$n-win-x64\node.exe" "$dir\opendocky-main\app\e2e\smoke.mjs" "$env:LOCALAPPDATA\OpenDocky\opendocky-app.exe"
```

**Deve succedere:** solo righe che iniziano con `ok`, fino a «nessun errore nel registro», in
poco più di un minuto.

## 6. Avvio con Windows [tu], per ultimo

Il riavvio chiude anche questa sessione: prima [Claude] completa `risultati.md` e spiega come riprendere
(PowerShell nella stessa cartella, poi `claude --continue`).

1. Nella pagina Dispositivo accendi «Avvia con Windows» e riavvia il PC.
2. Dopo l'accesso OpenDocky è vicino all'orologio, senza finestra aperta, e i display sono accesi.

## Se qualcosa non funziona

1. [Claude] Cerca la causa: registro dell'app, Visualizzatore eventi (registro Applicazione), sorgenti nello
   zip. Scrivi in `risultati.md` i passi per rifarlo, cosa succede e la causa, separando ciò che è verificato
   da ciò che è un'ipotesi.
2. Se la correzione è nel codice, chiedi se accedere a GitHub da questo PC (servono `git` e `gh`):
   - **sì**: clona il repo, crea `fix/nome-breve` da `main`, correggi, apri la pull request seguendo
     [CONTRIBUTING.md](../CONTRIBUTING.md). I controlli su GitHub fanno girare i test su Windows;
   - **no**: salva la modifica in `opendocky-prova\correzione.patch`.
3. L'app corretta si compila **sul PC di sviluppo** con `scripts/build-windows.sh`, dal branch della correzione:
   lì ci sono già gli strumenti, che qui occuperebbero diversi GB. `OpenDocky-setup.exe` si porta qui con una
   chiavetta o una cartella condivisa e si installa sopra. Poi si ripete il passo fallito.
4. Unire la pull request e pubblicare una versione richiedono sempre un sì esplicito. **Mai pubblicare una
   versione solo per portare qui una prova**: la riceverebbero tutte le app installate. La chiave di firma
   non va mai copiata su questo PC.

## Alla fine

[Claude] Chiudi `risultati.md` con questo riepilogo e mostralo in chat, pronto da copiare:

```
Windows: nome, versione, build
OpenDocky: versione
WebView2: già presente / scaricato dall'installer
Installazione: ok / problema
Finestra e guida: ok / problema
Dispositivo (display, tasti, tondi, manopole, ricollegamento): ok / problema
Volume app e popup: ok / problema
Volume generale: ok / problema
Mixer volume: ok / problema
Cambio uscita audio: ok / problema / non provato
Prove automatiche: ok / passo fallito
Avvio con Windows: ok / problema
Correzioni: branch, pull request o patch
```

Se il PC è di un'altra persona, chiedi se rimettere tutto com'era: disinstallare OpenDocky, cancellare
`%APPDATA%\OpenDocky` e `opendocky-prova`, uscire da GitHub (`gh auth logout`) e da Claude Code (`/logout`).

Con l'esito si aggiornano `README.md` e `README.it.md`, che oggi dicono che OpenDocky è stato provato su
Windows 10 solo in una macchina virtuale, senza il dispositivo.
