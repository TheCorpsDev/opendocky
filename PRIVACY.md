# Privacy

**English** | [Italiano](#italiano)

*Last updated: 30 December 2026*

OpenDocky has no account, no ads, no analytics and no telemetry. Its author receives no data from it. Everything
you set up stays on your PC.

## What stays on your PC

- Your profiles, images, settings, their backups and a log of what the app did. They are in the app's data folder
  and you can delete them at any time. Uninstalling the Microsoft Store version deletes them too.
- Passwords and access keys you type in (password keys, web request credentials, the TP-Link account for Tapo
  plugs, the Orbital key). They are encrypted by Windows with your account.
- What the app reads from Windows to work, such as the app in the foreground, the apps playing audio, the track
  being played and the installed apps. It is used on the spot and is not sent anywhere.

## What goes over the network

OpenDocky connects only to these addresses, and only for the features you use:

| Feature | Where | What is sent |
|---|---|---|
| Update check (only the version installed from GitHub; you can turn it off) | GitHub | A request for a public file, nothing about you |
| A Spotify playlist, album or artist on a key | Spotify | The link you entered, to get its name and cover |
| Tapo plugs | The plugs on your home network | The commands, and a sign-in with the TP-Link account you entered. Nothing goes through the cloud |
| Orbital keys | The address you entered | The access key you entered |
| Web request and address status keys | The address you entered | What you wrote in the key |
| Installing WebView2, if it is missing on Windows 10 and you say yes | Microsoft | The request for its installer, which then follows Microsoft's own rules |

As with any connection, whoever receives a request sees your IP address. Their own privacy policies apply.

The Microsoft Store version does not check for updates: the Store delivers them. The window is drawn by Microsoft
Edge WebView2, a part of Windows that follows your Windows privacy settings.

## Questions

Open an issue at <https://github.com/TheCorpsDev/opendocky/issues>. Issues are public: do not write personal data
in them.

---

## Italiano

*Ultimo aggiornamento: 30 dicembre 2026*

OpenDocky non ha account, pubblicità, statistiche o telemetria. Chi lo sviluppa non riceve nessun dato. Tutto quello
che imposti resta sul tuo PC.

### Cosa resta sul PC

- Profili, immagini, impostazioni, le loro copie di sicurezza e un registro di quello che l'app ha fatto. Stanno
  nella cartella dei dati dell'app e puoi cancellarli quando vuoi. Disinstallando la versione del Microsoft Store si
  cancellano anche loro.
- Le password e le chiavi di accesso che scrivi (tasti con password, credenziali delle richieste web, account TP-Link
  per le prese Tapo, chiave di Orbital). Le cifra Windows con il tuo account.
- Quello che l'app legge da Windows per funzionare: l'app in primo piano, le app che usano l'audio, il brano in ascolto,
  le app installate. Serve sul momento e non viene inviato a nessuno.

### Cosa passa dalla rete

OpenDocky si collega solo a questi indirizzi, e solo per le funzioni che usi:

| Funzione | Dove | Cosa invia |
|---|---|---|
| Controllo degli aggiornamenti (solo la versione installata da GitHub; si può spegnere) | GitHub | La richiesta di un file pubblico, niente su di te |
| Una playlist, un album o un artista di Spotify su un tasto | Spotify | Il link che hai messo, per averne nome e copertina |
| Prese Tapo | Le prese nella rete di casa | I comandi e l'accesso con l'account TP-Link che hai scritto. Niente passa dal cloud |
| Tasti Orbital | L'indirizzo che hai scritto | La chiave di accesso che hai scritto |
| Tasti con richiesta web e stato di un indirizzo | L'indirizzo che hai scritto | Quello che hai scritto nel tasto |
| Installazione di WebView2, se manca su Windows 10 e dici di sì | Microsoft | La richiesta del suo installer, che poi segue le regole di Microsoft |

Come in ogni collegamento, chi riceve una richiesta vede il tuo indirizzo IP. Valgono le sue regole sulla privacy.

La versione del Microsoft Store non cerca aggiornamenti: li porta lo Store. La finestra è disegnata da Microsoft Edge
WebView2, una parte di Windows che segue le tue impostazioni di privacy di Windows.

### Domande

Apri una segnalazione su <https://github.com/TheCorpsDev/opendocky/issues>. Le segnalazioni sono pubbliche: non
scriverci dati personali.
