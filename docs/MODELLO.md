# Dati di OpenDocky (schema 1)

Cartella: `%APPDATA%\OpenDocky` (si cambia con `--dati <cartella>`).

```
settings.json            profilo attivo, luminosità, lato delle immagini dei tasti
profiles/<id>.json       un file per profilo (id: lettere, cifre, - e _)
images/                  immagini usate dai tasti (quelle scelte nell'app diventano PNG, max 256 px)
backups/                 ultime 10 copie di ogni profilo (modificando: al più una ogni 10 minuti)
opendocky.log
```

Modificando un file mentre il programma gira, il dispositivo si aggiorna entro un secondo. Un
errore nel JSON viene segnalato e resta in uso la versione precedente.

## Profilo

Un profilo con `app` (percorso, nome del programma o `shell:AppsFolder\<id>`, come in `open_app`; `app_name` è come
mostrarla) parte ogni volta che quell'app torna in primo piano, anche dopo essere passati da OpenDocky o dal
desktop, e anche premendo un controllo che la apre. Lasciandola per un altro programma o per il desktop, riducendola
a icona o chiudendola si va al profilo di sistema (`default_profile` in `settings.json`, scelto dalle impostazioni
del profilo; se manca è il primo senza app). L'ordine dell'elenco dei profili è `profile_order`. Un profilo scelto a mano restando nella stessa app
rimane. Il controllo è ogni 700 ms. Eliminando un profilo il file passa tra le copie di sicurezza (`backups`).

```json
{
  "id": "windows",
  "name": "Windows",
  "app": null,
  "app_name": null,
  "pages": [ { "keys": [ {…}, null, null, null, null, null ] } ],
  "folders": { "dev": { "name": "Dev", "keys": [ … ] } },
  "buttons": [ {…}, {…}, {…} ],
  "knobs": [ {…}, {…}, {…} ]
}
```

- `keys`: 6 posti in ordine di lettura; `null` è un tasto libero.
- `folders`: appartengono al profilo. `keys` e `wall` sono la prima pagina; le altre, se ci sono, stanno in
  `more_pages`: `[ { "keys": [ … ], "wall": … } ]`. Una versione che non le conosce mostra la prima, ma salvando
  perde le altre. Gli `overrides` di una cartella valgono in tutte le sue pagine.
- `buttons` (tondi, da sinistra) e `knobs` (grande, piccola sinistra, piccola destra) valgono per
  tutto il profilo. Una pagina o una cartella può sostituirne alcuni:
  `"overrides": { "knobs": [ null, {…}, null ] }`.

**Tasto**: `title`, `icon` (nome di un'icona integrata), `image` (file in `images/`), `color`
(`#rrggbb`), `image_fit` (`contain` = intera, predefinito | `fill` = copre il tasto), `image_size`
(40-100, grandezza dell'immagine intera), `title_position` (`top` | `bottom` | `hidden`), `hide_badge` (su un tasto che apre una cartella toglie il
simbolo cartella), `action`, `hold`, `double`.

**Tasto tondo**: `title`, `icon`, `image`, `color` (sfondo, assente = automatico), `press`, `hold`,
`double`. Non ha display: icona, immagine e colore si vedono solo nella finestra.

**Manopola**: `title`, `icon` e `color` (assenti = in base alla rotazione), `image`, `rotate`, `step` (punti per scatto), `acceleration`, `press`, `hold`.
`rotate`: `{"type":"volume_master"}`, `{"type":"volume_app","apps":[{"name":"Spotify","path":"…"}]}`,
`{"type":"brightness"}`, `{"type":"none"}`, `{"type":"actions","left":{…},"right":{…}}`.
Con `actions` ogni scatto esegue un'azione, `left` girando a sinistra e `right` a destra: `mouse`, `hotkey`,
`media`, `page_next`, `page_previous`, `page_goto`, `back`, `switch_profile` o `brightness`. Con la rotella del
mouse e `acceleration`, girando veloce si scorre di più; il resto vale uno a scatto. Dalla finestra la ghiera
manda uno scatto ogni 15 gradi.
Sul dispositivo il volume generale si muove con i tasti volume di Windows (2 punti alla volta, col suo
riquadro). La ghiera girata nella finestra imposta il valore preciso: preme un tasto volume per far comparire lo
stesso riquadro e subito dopo rimette il valore voluto.
`volume_app` agisce sulla prima app dell'elenco (al massimo 8) che sta usando l'audio, su qualunque
uscita. `path` è come in `open_app` e l'app si riconosce come le finestre (id dello Store o nome del
programma). Senza `path` conta `name` come nome del programma, con o senza `.exe`; il vecchio formato
`["Spotify","chrome"]` si legge ancora e al primo salvataggio diventa quello nuovo. L'azione `mute` su una manopola zittisce quello che la manopola
regola; su un tasto, il volume generale.

**Azioni** (`{"type": …}`):

| Tipo e campi |
|---|
| `open_folder` (`folder`), `back` |
| `page_previous`, `page_next` (dentro una cartella con più pagine girano le sue, altrimenti quelle del profilo), `page_goto` (`page`, da 1, sempre del profilo) |
| `switch_profile` (`profile`) |
| `brightness` (`change`, `value`), `screen_off`, `none` |
| `open_app` (`path`, `name`), `open_url` (`url`, `new_window`) |
| `hotkey` (`keys`), `media` (`key`) |
| `window` (`op`, `path`, `name`, `front`) |
| `text` (`text`, `enter`, `paste`), `password` (`secret`, `enter`) |
| `play_sound` (`file`, `volume`, `output`, `repeat`, `stop_again`), `stop_sounds` |
| `switch_audio_output` (`outputs`) |
| `mouse` (`op`, `amount`, `x`, `y`) |
| `mute` |

`open_app.path` è un percorso, un nome che Windows conosce (`calc.exe`) o `shell:AppsFolder\<id>`.
Se un programma ha già una finestra, `open_app` la porta
avanti: la riconosce dall'id dell'app o dal nome del programma. Documenti e cartelle si riaprono.
`open_url` senza `https://` lo aggiunge; con `new_window` chiede al browser predefinito (Chrome, Edge, Brave,
Vivaldi, Opera, Firefox e derivati) una finestra nuova, con un altro lo apre come sempre e lo dice nel registro.
`hotkey.keys` sono i nomi mostrati nella finestra (`Ctrl`,
`Shift`, `Alt`, `Win`, `AltGr`, lettere, cifre, `F1`–`F24`, `Num0`–`Num9`, `Enter`, `Up`, `Plus`…),
premuti nell'ordine e rilasciati al contrario. `media.key`: `play_pause`, `next`, `previous`, `stop`,
`volume_up`, `volume_down`, `mute`.

`brightness` cambia la luminosità di `change` punti; con `value` (da 10 a 100) va invece a quel valore.

`switch_audio_output` passa all'uscita audio successiva (cuffie, casse, monitor) tra quelle in `outputs` (id di
Windows; vuoto = tutte le attive), per i suoni, i giochi e le chiamate; usa `IPolicyConfig`, non documentata da
Microsoft ma usata dal pannello Suono. Con una sola uscita collegata dà errore. Il tasto che lo fa col tocco mostra
l'icona dell'uscita in uso: quella del suo genere (cuffie, casse, monitor, digitale) o quella scelta in `icons`
(id → nome dell'icona). `open_mixer` apre la pagina «Mixer volume» delle Impostazioni di Windows.

`open_settings.page` apre un'altra pagina delle Impostazioni: `home`, `system`, `display`, `sound`, `bluetooth`,
`network`, `personalization`, `apps`, `accounts`, `time`, `gaming`, `accessibility`, `privacy`, `update`.
Scegliendola il controllo prende la sua icona, se non ne ha una scelta a mano.

`mouse.op`: `click`, `right_click`, `middle_click`, `double_click` (dove si trova il puntatore), `wheel_up`,
`wheel_down` (`amount` scatti) e `move` (di `x`, `y` punti dalla posizione attuale).

`play_sound` suona il file (wav, mp3, m4a, wma, flac) col lettore multimediale di Windows, senza aspettare la
fine; più suoni insieme si sovrappongono e `stop_sounds` li ferma tutti. `volume` va da 0 a 100 (se manca, 100);
`output` è l'id di un'uscita (vuoto, o uscita non collegata = quella di Windows); con `repeat` ricomincia
finché non lo si ferma; con `stop_again` una seconda pressione ferma lo stesso file invece di farne partire un
altro. Un file che manca o non si apre dà un errore nel registro.

`text` con `paste` non si digita: passa dagli appunti e si incolla con Ctrl+V (dove Ctrl+V non incolla va
lasciato digitato). Gli appunti tornano com'erano dopo meno di mezzo secondo, e quel passaggio resta fuori dalla
cronologia di Win+V. Le password si possono solo digitare.

`text` e `password` scrivono come se si battesse sulla tastiera, nella finestra in primo piano (se davanti c'è
OpenDocky, prima si passa all'ultimo programma usato). Vanno bene tutte le lettere, i simboli e le emoji,
qualunque sia la tastiera; a capo e tabulazioni diventano Invio e Tab; `enter` preme Invio alla fine.
`password.secret` è la password cifrata da Windows (DPAPI, base64): in chiaro non si salva né si mostra mai, e
si decifra solo al momento di scriverla. Vale per questo utente su questo computer: portando il profilo
altrove l'azione dà errore e la password va reimpostata. Non protegge da un programma che gira con lo stesso
utente; il campo `text`, invece, è in chiaro.

`window.op`: `minimize`, `toggle_maximize` (da ingrandita torna normale, altrimenti si ingrandisce; da
ridotta a icona si ingrandisce), `close` (come la X: l'app può ancora chiedere di salvare, niente di
forzato) e `close_app` (la stessa richiesta a tutte le finestre dell'app) sono quelle nell'elenco;
`maximize` e `restore` si possono scrivere a mano. La finestra è quella dell'app che lo stesso controllo apre (`open_app`, con qualunque gesto); se il
controllo non apre un'app l'azione non fa niente. Per agire sulla finestra in primo piano lo si sceglie apposta
(`front: true`, voci «Finestra in primo piano»); se davanti c'è OpenDocky o il desktop vale l'ultimo programma.
`path` e `name`, se scritti, scelgono un'altra app. Scegliendo un'app sul tocco di un tasto o di un tondo, doppio
tocco e pressione lunga, se liberi, diventano «riduci a icona» e «chiudi la finestra».
Un'app senza finestre aperte non viene avviata: l'azione dà errore.
Ingrandire e ripristinare portano anche avanti la finestra. Windows non lascia agire sulle finestre
dei programmi avviati come amministratore.

## Gesti

- Senza `hold` né `double`, il tocco parte alla pressione.
- Con `hold`: tocco al rilascio, pressione lunga dopo 500 ms.
- Con `double`: il tocco singolo aspetta 300 ms un secondo tocco.
- Manopole con `acceleration`: uno scatto entro 60 ms dal precedente, nello stesso verso, vale
  doppio.
