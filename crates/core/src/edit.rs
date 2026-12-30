//! Le modifiche fatte dalla finestra: dove, cosa, e la cronologia per annullare e ripristinare.
//!
//! Ogni modifica dice **dove** va applicata (profilo, pagina, cartella): se intanto si naviga dal
//! dispositivo, non finisce sul tasto sbagliato.

use crate::lang::tr;
use crate::tf;
use serde::{Deserialize, Serialize};

use crate::{
    plugins::{DiscordOp, Plugin},
    gesture::Gesture,
    icons,
    nav::FolderAt,
    model::{wall_color, WALL_EMBLEM, Action, AppRef, Button, Folder, FolderPage, ImageFit, Key, Knob, WindowOp, Overrides, Page, Profile, Rotate, Screensaver, TitlePosition, BUTTONS, KNOBS, LCD_KEYS},
};

const MAX_TITLE: usize = 40;
const HISTORY: usize = 100;
pub const MIN_IMAGE_SIZE: u8 = 40;
pub const MAX_STEP: u8 = 20;
/// Pagine di un profilo (quante ne raggiunge "Vai alla pagina") o di una cartella.
pub const MAX_PAGES: usize = 99;
pub const MAX_FOLDERS: usize = 100;
pub const MEDIA_KEYS: [&str; 7] = ["play_pause", "next", "previous", "stop", "volume_up", "volume_down", "mute"];
/// Modifiche ravvicinate allo stesso testo (si sta scrivendo) valgono un solo "annulla".
const MERGE_MS: u64 = 1500;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub profile: String,
    /// Pagina contata da 0. Dentro una cartella è la pagina del profilo da cui si è entrati.
    pub page: usize,
    pub folder: Option<FolderAt>,
}

impl Location {
    /// La cartella, se si è dentro una, e la pagina: sua o del profilo.
    fn sheet(&self) -> (Option<&str>, usize) {
        match &self.folder {
            Some(open) => (Some(&open.id), open.page),
            None => (None, self.page),
        }
    }

    /// Un'altra pagina dello stesso posto: della cartella, se si è dentro una, o del profilo.
    pub fn on_page(mut self, page: usize) -> Self {
        match &mut self.folder {
            Some(open) => open.page = page,
            None => self.page = page,
        }
        self
    }
}

/// Il controllo da modificare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "index", rename_all = "snake_case")]
pub enum Target {
    /// Tasto con display, in ordine di lettura.
    Key(usize),
    /// Tasto tondo, da sinistra.
    Button(usize),
    /// Manopola: grande, piccola sinistra, piccola destra.
    Knob(usize),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "field", content = "value", rename_all = "snake_case")]
pub enum Change {
    Title(String),
    TitlePosition(TitlePosition),
    /// Il simbolo cartella di un tasto.
    HideBadge(bool),
    /// Scegliere un'icona toglie l'immagine, che altrimenti la coprirebbe.
    Icon(Option<String>),
    /// `#rrggbb`.
    Color(Option<String>),
    /// Nome di un file nella cartella `images`.
    Image(Option<String>),
    ImageFit(ImageFit),
    /// Percentuale, da `MIN_IMAGE_SIZE` a 100.
    ImageSize(u8),
    /// Svuota il controllo, azioni comprese.
    Clear,
    /// Cosa succede con un gesto. `Action::None` lo toglie.
    Action { trigger: Gesture, action: Action },
    /// Un'azione insieme a nome e immagine (scegliendo un'app): si annulla in un colpo.
    Assign { trigger: Gesture, action: Action, title: Option<String>, image: Option<String> },
    Rotate(Rotate),
    /// Un'azione insieme a icona e colore (messa dal catalogo su un tasto senza un aspetto suo):
    /// si annulla in un colpo.
    Dressed { trigger: Gesture, action: Action, icon: String, color: String },
    /// Le app di una manopola insieme a nome e immagine (la prima scelta): si annulla in un colpo.
    AppVolume { apps: Vec<AppRef>, title: Option<String>, image: Option<String> },
    /// Punti per scatto della manopola.
    Step(u8),
    Acceleration(bool),
    /// Il popup del volume della manopola.
    Popup(bool),
    /// Tasto tondo o manopola: diverso solo in questa pagina o cartella.
    Local(bool),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    Edit { at: Location, target: Target, change: Change },
    /// Uno scatto di una manopola dalla finestra.
    Turn { knob: usize, direction: i8 },
    Undo,
    Redo,
    SetPopupOverGames { on: bool },
    /// Apre o riduce la colonna delle azioni.
    SetActionsOpen { on: bool },
    /// La guida al primo avvio è stata vista (o chiusa con «Salta»).
    SetTourSeen { on: bool },
    SetCheckUpdates { on: bool },
    /// `it`, `en`, o vuota per seguire la lingua di Windows.
    SetLanguage { language: String },
    SetScreensaver { screensaver: Screensaver, minutes: u16 },
    /// Mostra subito il salvaschermo scelto, per vederlo.
    TryScreensaver,
    /// L'indirizzo di Orbital e la sua chiave, già cifrata; `None` = resta quella. Indirizzo vuoto =
    /// scollega.
    SetOrbital { url: String, key: Option<String> },
    /// L'account TP-Link delle prese Tapo, con la password già cifrata; `None` = resta quella.
    /// Email vuota = scollega.
    SetTapo { email: String, password: Option<String> },
    /// Le prese trovate con la ricerca, che la finestra ha appena fatto.
    SetTapoPlugs { plugs: Vec<crate::tapo::Plug> },
    /// Accende o spegne un plugin.
    SetPlugin { plugin: Plugin, on: bool },
    /// La scorciatoia di Discord per muto, audio o webcam; vuota = quella di Discord, se ne ha una.
    SetDiscord { op: DiscordOp, keys: Vec<String> },
    /// L'immagine dei display spenti; `None` = neri.
    SetScreenOffImage { image: Option<String> },
    /// Mette o toglie lo sfondo unico alla pagina (o cartella) in vista.
    SetWall { at: Location, wall: Option<String> },
    /// Una pagina in fondo al profilo, vuota, o in fondo alla cartella `folder`, col tasto «Pagina precedente».
    AddPage {
        profile: String,
        #[serde(default)]
        folder: Option<String>,
    },
    /// Scambia di posto due tasti della pagina (o cartella) in vista, o due tasti tondi.
    Swap { at: Location, a: Target, b: Target },
    /// Sposta un tasto in un'altra pagina (contate da 0) del profilo o della stessa cartella;
    /// `to: None` = in una pagina nuova.
    MoveKey {
        at: Location,
        key: usize,
        to: Option<usize>,
        /// Il posto scelto nella pagina di arrivo: quello che c'è si scambia.
        #[serde(default)]
        slot: Option<usize>,
    },
    /// Porta un tasto fuori dalla cartella in cui sta: in una pagina (contata da 0) del profilo, o
    /// della cartella `folder` da cui era stata aperta; `to: None` = in una pagina nuova.
    TakeOut {
        at: Location,
        key: usize,
        folder: Option<String>,
        to: Option<usize>,
        /// Il posto scelto nella pagina di arrivo: quello che c'è si scambia.
        #[serde(default)]
        slot: Option<usize>,
    },
    /// Mette un tasto (di una pagina o di un'altra cartella) nella cartella `folder`, al primo posto libero.
    PutInFolder { at: Location, key: usize, folder: String },
    /// Il profilo che si usa quando davanti non c'è un'app con un suo profilo.
    SetDefaultProfile { profile: String },
    /// Sposta un profilo nella posizione `to` dell'elenco (contata da 0).
    MoveProfile { profile: String, to: usize },
    /// Sposta una pagina (contate da 0) in un altro posto; i "Vai alla pagina" la seguono. Con
    /// `folder` è una pagina di quella cartella.
    MovePage {
        profile: String,
        #[serde(default)]
        folder: Option<String>,
        from: usize,
        to: usize,
    },
    /// Toglie una pagina (contata da 0) con tutti i suoi tasti. Con `folder` è una pagina di quella
    /// cartella.
    RemovePage {
        profile: String,
        #[serde(default)]
        folder: Option<String>,
        page: usize,
    },
    /// Una cartella nuova, aperta da questo controllo con questo gesto.
    NewFolder { at: Location, target: Target, trigger: Gesture },
    RenameFolder { profile: String, folder: String, name: String },
    /// Toglie una cartella con i suoi tasti; chi la apriva non fa più niente.
    RemoveFolder { profile: String, folder: String },
    /// Un profilo nuovo, con i tasti vuoti e gli stessi tasti tondi e manopole di quello in vista.
    NewProfile { name: String },
    /// Una copia di un profilo, senza l'app che lo attiva.
    DuplicateProfile { profile: String },
    RenameProfile { profile: String, name: String },
    /// L'app che attiva il profilo da sola (come in `open_app`), o nessuna.
    SetProfileApp { profile: String, app: Option<String>, name: Option<String> },
    /// L'icona del profilo nell'elenco; senza né icona né immagine torna automatica.
    SetProfileLook { profile: String, icon: Option<String>, image: Option<String> },
    /// Accende o spegne il cambio automatico di un profilo senza toglierne l'app.
    SetProfileAuto { profile: String, on: bool },
    SetSleepWhenLocked { on: bool },
    /// Prova i passaggi di un flusso dalla finestra.
    TryFlow { steps: Vec<Action> },
    /// Aggiunge i profili letti da un file esportato; con `replace` prendono il posto di quelli che
    /// ci sono, e `default` (id nel file) torna il profilo di sistema.
    ImportProfiles {
        profiles: Vec<Profile>,
        #[serde(default)]
        replace: bool,
        #[serde(default)]
        default: String,
    },
    /// Toglie un profilo: una copia resta nelle copie di sicurezza.
    RemoveProfile { profile: String },
    /// Luminosità dei display scelta nella finestra.
    Brightness { value: u8 },
    /// Spostarsi dalla finestra: il dispositivo segue.
    Goto { profile: String, page: usize, folders: Vec<FolderAt> },
    /// Premere un controllo dalla finestra: fa quello che farebbe un tocco sul dispositivo.
    Press { target: Target },
    /// Ghiera girata dalla finestra: porta quello che regola a questo valore (0-100).
    Dial { knob: usize, percent: u8 },
}

/// Applica la modifica. `Ok(false)` se non cambia niente.
pub fn apply(profile: &mut Profile, at: &Location, target: Target, change: &Change) -> Result<bool, String> {
    if let Change::Assign { trigger, action, title, image } = change {
        let mut next = profile.clone();
        let mut changed = apply(&mut next, at, target, &Change::Action { trigger: *trigger, action: action.clone() })?;
        if let Some(title) = title {
            changed |= apply(&mut next, at, target, &Change::Title(title.clone()))?;
        }
        if let Some(image) = image {
            changed |= apply(&mut next, at, target, &Change::Image(Some(image.clone())))?;
            // la copertina di una playlist riempie il tasto: piccola sopra il nome non si vede
            if matches!(action, Action::Spotify { .. }) {
                changed |= apply(&mut next, at, target, &Change::ImageFit(ImageFit::Fill))?;
            }
            // il colore di prima stava bene con l'icona di prima: si riparte da quello di base
            changed |= apply(&mut next, at, target, &Change::Color(None))?;
        }
        *profile = next;
        return Ok(changed);
    }
    if let Change::Dressed { trigger, action, icon, color } = change {
        let mut next = profile.clone();
        let mut changed = apply(&mut next, at, target, &Change::Action { trigger: *trigger, action: action.clone() })?;
        changed |= apply(&mut next, at, target, &Change::Icon(Some(icon.clone())))?;
        changed |= apply(&mut next, at, target, &Change::Color(Some(color.clone())))?;
        *profile = next;
        return Ok(changed);
    }
    if let Change::AppVolume { apps, title, image } = change {
        let mut next = profile.clone();
        let mut changed = apply(&mut next, at, target, &Change::Rotate(Rotate::VolumeApp { apps: apps.clone() }))?;
        if let Some(title) = title {
            changed |= apply(&mut next, at, target, &Change::Title(title.clone()))?;
        }
        if let Some(image) = image {
            changed |= apply(&mut next, at, target, &Change::Image(Some(image.clone())))?;
        }
        *profile = next;
        return Ok(changed);
    }
    check(profile, change)?;
    let (folder, page) = at.sheet();
    keys_at(profile, folder, page)?;
    let before = profile.clone();
    match target {
        Target::Key(i) => key(profile, at, i, change)?,
        Target::Button(i) => button(profile, at, i, change)?,
        Target::Knob(i) => knob(profile, at, i, change)?,
    }
    Ok(*profile != before)
}

fn no_folder() -> String {
    tr("la cartella non esiste più", "the folder no longer exists").into()
}

fn no_page() -> String {
    tr("la pagina non esiste più", "the page no longer exists").into()
}

fn folder_mut<'a>(profile: &'a mut Profile, id: &str) -> Result<&'a mut Folder, String> {
    profile.folders.get_mut(id).ok_or_else(no_folder)
}

/// I tasti di una pagina del profilo, o della cartella `folder`.
fn keys_at<'a>(profile: &'a mut Profile, folder: Option<&str>, page: usize) -> Result<&'a mut [Option<Key>; LCD_KEYS], String> {
    match folder {
        Some(id) => folder_mut(profile, id)?.pages.get_mut(page).map(|p| &mut p.keys),
        None => profile.pages.get_mut(page).map(|p| &mut p.keys),
    }
    .ok_or_else(no_page)
}

fn back_key() -> Key {
    Key {
        title: tr("Indietro", "Back").into(),
        icon: Some("back".into()),
        color: Some("#2A2D36".into()),
        action: Action::Back,
        ..Default::default()
    }
}

/// «Pagina precedente», come nasce trascinandola dal catalogo.
fn previous_page_key() -> Key {
    Key { icon: Some("pageprev".into()), color: Some("#2B3140".into()), action: Action::PagePrevious, ..Default::default() }
}

/// Una pagina di cartella appena nata, col primo tasto già al suo posto.
fn folder_page(first: Key) -> FolderPage {
    let mut page = FolderPage::default();
    page.keys[0] = Some(first);
    page
}

/// Aggiunge una pagina in fondo al profilo, vuota, o alla cartella `folder`, col tasto «Pagina
/// precedente»: «Indietro», che esce, sta nella prima. Restituisce il suo indice.
pub fn add_page(profile: &mut Profile, folder: Option<&str>) -> Result<usize, String> {
    let Some(id) = folder else {
        if profile.pages.len() >= MAX_PAGES {
            return Err(tf!("un profilo ha al massimo {MAX_PAGES} pagine", "a profile has at most {MAX_PAGES} pages"));
        }
        profile.pages.push(Page::default());
        return Ok(profile.pages.len() - 1);
    };
    let pages = &mut folder_mut(profile, id)?.pages;
    if pages.len() >= MAX_PAGES {
        return Err(tf!("una cartella ha al massimo {MAX_PAGES} pagine", "a folder has at most {MAX_PAGES} pages"));
    }
    pages.push(folder_page(previous_page_key()));
    Ok(pages.len() - 1)
}

/// Scambia due controlli dello stesso genere. I tasti si scambiano nella pagina o cartella di `at`;
/// tondi e manopole valgono per tutto il profilo, quindi si scambiano ovunque, comprese le versioni
/// di pagine e cartelle. `Ok(false)` se non cambia niente.
pub fn swap(profile: &mut Profile, at: &Location, a: Target, b: Target) -> Result<bool, String> {
    if a == b {
        return Ok(false);
    }
    let before = profile.clone();
    match (a, b) {
        (Target::Key(a), Target::Key(b)) if a < LCD_KEYS && b < LCD_KEYS => {
            let (folder, page) = at.sheet();
            keys_at(profile, folder, page)?.swap(a, b);
        }
        (Target::Button(a), Target::Button(b)) if a < BUTTONS && b < BUTTONS => {
            profile.buttons.swap(a, b);
            profile.pages.iter_mut().for_each(|p| p.overrides.buttons.swap(a, b));
            profile.folders.values_mut().for_each(|f| f.overrides.buttons.swap(a, b));
        }
        (Target::Knob(a), Target::Knob(b)) if a < KNOBS && b < KNOBS => {
            profile.knobs.swap(a, b);
            profile.pages.iter_mut().for_each(|p| p.overrides.knobs.swap(a, b));
            profile.folders.values_mut().for_each(|f| f.overrides.knobs.swap(a, b));
        }
        _ => return Err(tr("questi due controlli non si possono scambiare", "these two controls cannot be swapped").into()),
    }
    Ok(*profile != before)
}

/// Sposta un tasto in un'altra pagina del profilo, o della cartella in cui sta; `None` = una nuova in
/// fondo, dove va al primo posto libero. Con `slot` (il posto scelto) i due tasti si scambiano; senza,
/// in una pagina che c'è già va nello stesso posto se è libero, altrimenti nel primo libero: un tasto
/// che non si è visto non viene mai toccato. Restituisce la pagina.
pub fn move_key(profile: &mut Profile, at: &Location, key: usize, to: Option<usize>, slot: Option<usize>) -> Result<usize, String> {
    let (folder, from) = at.sheet();
    if to == Some(from) {
        return Err(tr("il tasto è già in quella pagina", "the key is already on that page").into());
    }
    carry_key(profile, at, key, folder, to, slot)
}

/// Porta un tasto fuori dalla cartella in cui sta, in una pagina del profilo o della cartella `out`;
/// `to` e `slot` come in [`move_key`]. «Indietro» fuori non servirebbe, e una cartella non può prendere
/// il posto del tasto che esce: niente giri. Restituisce la pagina.
pub fn take_out(profile: &mut Profile, at: &Location, key: usize, out: Option<&str>, to: Option<usize>, slot: Option<usize>) -> Result<usize, String> {
    let (source, from) = at.sheet();
    if source.is_none() || source == out {
        return Err(tr("il tasto è già fuori dalla cartella", "the key is already out of the folder").into());
    }
    if keys_at(profile, source, from)?.get(key).and_then(Option::as_ref).is_some_and(|k| k.action == Action::Back) {
        return Err(tr("il tasto «Indietro» resta nella sua cartella", "the «Back» key stays in its folder").into());
    }
    if let (Some(to), Some(slot)) = (to, slot) {
        let there = keys_at(profile, out, to)?.get(slot).and_then(Option::as_ref);
        if there.is_some_and(|k| matches!(k.action, Action::OpenFolder { .. } | Action::Back)) {
            return Err(tr("una cartella o il tasto «Indietro» non si mettono in una cartella", "a folder or the «Back» key cannot be put in a folder").into());
        }
    }
    carry_key(profile, at, key, out, to, slot)
}

/// Quello che hanno in comune [`move_key`] e [`take_out`]: `folder` è la cartella d'arrivo.
fn carry_key(profile: &mut Profile, at: &Location, key: usize, folder: Option<&str>, to: Option<usize>, slot: Option<usize>) -> Result<usize, String> {
    if slot.is_some_and(|slot| slot >= LCD_KEYS || to.is_none()) {
        return Err(tr("quel posto non esiste", "that place does not exist").into());
    }
    let (source, from) = at.sheet();
    if keys_at(profile, source, from)?.get(key).is_none_or(Option::is_none) {
        return Err(tr("non c'è nessun tasto da spostare", "there is no key to move").into());
    }
    let (page, slot) = match to {
        None => {
            let page = add_page(profile, folder)?;
            let free = keys_at(profile, folder, page)?.iter().position(Option::is_none);
            (page, free.unwrap_or(0))
        }
        Some(to) => {
            let keys = keys_at(profile, folder, to)?;
            let free = || if keys[key].is_none() { Some(key) } else { keys.iter().position(Option::is_none) };
            let full = || tf!("la pagina {} è piena: fermati sulla miniatura per aprirla e scegli il tasto da scambiare", "page {} is full: rest on its thumbnail to open it and pick the key to swap", to + 1);
            (to, slot.or_else(free).ok_or_else(full)?)
        }
    };
    let moved = keys_at(profile, source, from)?[key].take();
    let there = std::mem::replace(&mut keys_at(profile, folder, page)?[slot], moved);
    keys_at(profile, source, from)?[key] = there;
    Ok(page)
}

/// Dove finirebbe un tasto lasciato su una cartella.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Room {
    /// In un posto libero di una delle sue pagine.
    #[default]
    Free,
    /// In una pagina nuova: quelle che ha sono piene.
    NewPage,
    /// Da nessuna parte: ha già tutte le pagine che può avere.
    Full,
}

pub fn room(folder: &Folder) -> Room {
    match free_place(folder) {
        Some(_) => Room::Free,
        None if folder.pages.len() < MAX_PAGES => Room::NewPage,
        None => Room::Full,
    }
}

/// Pagina e posto del primo tasto vuoto di una cartella.
fn free_place(folder: &Folder) -> Option<(usize, usize)> {
    folder.pages.iter().enumerate().find_map(|(page, p)| Some((page, p.keys.iter().position(Option::is_none)?)))
}

/// Mette il tasto `key` del posto `at` (pagina o cartella) nella cartella `folder`, al primo posto
/// libero delle sue pagine o in una pagina nuova; dove stava resta un posto vuoto. Restituisce la pagina e il posto d'arrivo.
/// Le cartelle e il tasto «Indietro» non si mettono dentro una cartella: niente giri.
pub fn put_in_folder(profile: &mut Profile, at: &Location, key: usize, folder: &str) -> Result<(usize, usize), String> {
    let place = free_place(profile.folders.get(folder).ok_or_else(no_folder)?);
    let (source, from) = at.sheet();
    if source == Some(folder) {
        return Err(tr("il tasto è già in quella cartella", "the key is already in that folder").into());
    }
    let moved = keys_at(profile, source, from)?.get(key).and_then(Option::as_ref).ok_or(tr("non c'è nessun tasto da spostare", "there is no key to move"))?;
    if matches!(moved.action, Action::OpenFolder { .. } | Action::Back) {
        return Err(tr("una cartella o il tasto «Indietro» non si mettono in una cartella", "a folder or the «Back» key cannot be put in a folder").into());
    }
    let (page, slot) = match place {
        Some(place) => place,
        // piena: gliene nasce una, e il primo posto è già di «Pagina precedente»
        None => (add_page(profile, Some(folder))?, 1),
    };
    let moved = keys_at(profile, source, from)?[key].take();
    keys_at(profile, Some(folder), page)?[slot] = moved;
    Ok((page, slot))
}

/// Un'immagine da dividere sui 6 tasti: quella inclusa o un file di `images`.
pub(crate) fn is_wall(name: &str) -> bool {
    name == WALL_EMBLEM || wall_color(name).is_some() || is_file_name(name)
}

/// Lo sfondo unico della pagina o cartella `at`. `false` se non cambia niente.
pub fn set_wall(profile: &mut Profile, at: &Location, wall: Option<&str>) -> Result<bool, String> {
    if wall.is_some_and(|name| !is_wall(name)) {
        return Err(tr("immagine dello sfondo non valida", "invalid wallpaper picture").into());
    }
    let current = match at.sheet() {
        (Some(id), page) => &mut folder_mut(profile, id)?.pages.get_mut(page).ok_or_else(no_page)?.wall,
        (None, page) => &mut profile.pages.get_mut(page).ok_or_else(no_page)?.wall,
    };
    let changed = current.as_deref() != wall;
    *current = wall.map(Into::into);
    Ok(changed)
}

/// Dove sta la pagina che era in `old`, dopo aver spostato quella in `from` al posto `to`.
pub fn after_move(old: usize, from: usize, to: usize) -> usize {
    match old {
        p if p == from => to,
        p if from < to && p > from && p <= to => p - 1,
        p if to < from && p >= to && p < from => p + 1,
        p => p,
    }
}

/// `false` se la pagina è già lì.
fn shift<T>(pages: &mut Vec<T>, from: usize, to: usize) -> Result<bool, String> {
    if from >= pages.len() || to >= pages.len() {
        return Err(no_page());
    }
    let page = pages.remove(from);
    pages.insert(to, page);
    Ok(from != to)
}

/// Sposta una pagina da `from` a `to`, nel profilo o nella cartella `folder`. I "Vai alla pagina"
/// puntano alla stessa pagina di prima, anche se ora è in un altro posto; portano solo alle pagine del
/// profilo, quindi quelle di una cartella non li toccano. Restituisce `false` se non cambia niente.
pub fn move_page(profile: &mut Profile, folder: Option<&str>, from: usize, to: usize) -> Result<bool, String> {
    if let Some(id) = folder {
        return shift(&mut folder_mut(profile, id)?.pages, from, to);
    }
    let count = profile.pages.len();
    if !shift(&mut profile.pages, from, to)? {
        return Ok(false);
    }
    for_each_action(profile, |action| {
        if let Action::PageGoto { page: number } = action {
            // `number` è contato da 1; i rimandi a pagine che non esistono restano come sono
            if (1..=count).contains(number) {
                *number = after_move(*number - 1, from, to) + 1;
            }
        }
    });
    Ok(true)
}

/// Toglie una pagina del profilo o della cartella `folder`. I "Vai alla pagina" che puntavano più
/// avanti scalano di uno, così continuano a portare allo stesso posto (con le pagine di una cartella
/// non c'entrano). Le cartelle restano: sono del profilo.
pub fn remove_page(profile: &mut Profile, folder: Option<&str>, page: usize) -> Result<(), String> {
    if let Some(id) = folder {
        let pages = &mut folder_mut(profile, id)?.pages;
        if page >= pages.len() {
            return Err(no_page());
        }
        if pages.len() == 1 {
            return Err(tr("è l'unica pagina della cartella", "it is the only page of the folder").into());
        }
        pages.remove(page);
        return Ok(());
    }
    if page >= profile.pages.len() {
        return Err(no_page());
    }
    if profile.pages.len() == 1 {
        return Err(tr("è l'unica pagina del profilo", "it is the only page of the profile").into());
    }
    profile.pages.remove(page);
    for_each_action(profile, |action| {
        if let Action::PageGoto { page: number } = action {
            // `number` è contato da 1
            if *number > page + 1 {
                *number -= 1;
            }
        }
    });
    Ok(())
}

pub const MAX_PROFILES: usize = 30;
pub const MAX_STEPS: usize = 30;
/// Millisecondi.
pub const MAX_WAIT: u32 = 60_000;
const MAX_PROFILE_NAME: usize = 40;

/// Il nome di un profilo, senza spazi attorno; non può restare vuoto.
pub fn clean_profile_name(name: &str) -> Result<String, String> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_PROFILE_NAME).collect();
    if name.is_empty() { Err(tr("il profilo ha bisogno di un nome", "the profile needs a name").into()) } else { Ok(name) }
}

/// Un nome di file per il profilo: lettere e cifre del nome, e un numero se esiste già.
pub fn profile_id(profiles: &[Profile], name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "profilo" } else { slug };
    let taken = |id: &str| profiles.iter().any(|p| p.id == id);
    if !taken(slug) {
        return slug.into();
    }
    (2..).map(|n| format!("{slug}-{n}")).find(|id| !taken(id)).unwrap_or_default()
}

/// Un profilo vuoto: una pagina senza tasti, e tasti tondi e manopole come quelli di `like`.
pub fn new_profile(profiles: &[Profile], like: Option<&Profile>, name: &str) -> Result<Profile, String> {
    if profiles.len() >= MAX_PROFILES {
        return Err(tf!("al massimo {MAX_PROFILES} profili", "at most {MAX_PROFILES} profiles"));
    }
    let name = clean_profile_name(name)?;
    let mut profile = Profile { id: profile_id(profiles, &name), name, pages: vec![Page::default()], ..Default::default() };
    if let Some(like) = like {
        profile.schema = like.schema;
        profile.buttons = like.buttons.clone();
        profile.knobs = like.knobs.clone();
    }
    Ok(profile)
}

/// Una copia intera, con un altro nome e senza l'app che attiva l'originale.
pub fn duplicate_profile(profiles: &[Profile], source: &Profile) -> Result<Profile, String> {
    if profiles.len() >= MAX_PROFILES {
        return Err(tf!("al massimo {MAX_PROFILES} profili", "at most {MAX_PROFILES} profiles"));
    }
    let name = clean_profile_name(&tf!("{} (copia)", "{} (copy)", source.name.chars().take(MAX_PROFILE_NAME - 8).collect::<String>()))?;
    Ok(Profile { id: profile_id(profiles, &name), name, app: None, app_name: None, ..source.clone() })
}

/// I profili letti da un file, pronti da aggiungere a quelli che ci sono: id e nomi liberi, azioni
/// controllate. Un'app già presa da un altro profilo resta scritta ma spenta.
pub fn import_profiles(existing: &[Profile], incoming: &[Profile]) -> Result<Vec<Profile>, String> {
    if existing.len() + incoming.len() > MAX_PROFILES {
        return Err(tf!("al massimo {MAX_PROFILES} profili", "at most {MAX_PROFILES} profiles"));
    }
    let mut all = existing.to_vec();
    for source in incoming {
        let mut profile = source.clone();
        let wanted = clean_profile_name(&profile.name)?;
        let taken = |name: &str| all.iter().any(|p| p.name == name);
        let short: String = wanted.chars().take(MAX_PROFILE_NAME - 4).collect();
        profile.name = if taken(&wanted) {
            (2..).map(|n| format!("{short} {n}")).find(|n| !taken(n)).unwrap_or(wanted)
        } else {
            wanted
        };
        profile.id = profile_id(&all, &profile.name);
        if profile.pages.is_empty() || profile.pages.len() > MAX_PAGES {
            return Err(tf!("«{}» ha un numero di pagine non valido", "«{}» has an invalid number of pages", profile.name));
        }
        if let Some(folder) = profile.folders.values().find(|f| f.pages.is_empty() || f.pages.len() > MAX_PAGES) {
            return Err(tf!("«{}» ha un numero di pagine non valido", "«{}» has an invalid number of pages", folder.name));
        }
        let mut actions = Vec::new();
        for_each_action(&mut profile, |action| actions.push(action.clone()));
        // la visita entra anche nei flussi: le loro attese, entro il limite, qui vanno saltate
        actions.iter().filter(|a| !matches!(a, Action::Wait { ms } if *ms <= MAX_WAIT)).try_for_each(|a| check_action(&profile, a))?;
        profile.auto_off |= profile.app.is_some() && all.iter().any(|p| p.app == profile.app);
        all.push(profile);
    }
    let mut added = all.split_off(existing.len());
    // «vai al profilo» tra quelli del file deve seguire gli id nuovi
    let renamed: Vec<(&str, String)> = incoming.iter().zip(&added).map(|(old, new)| (old.id.as_str(), new.id.clone())).collect();
    for profile in &mut added {
        for_each_action(profile, |action| {
            if let Action::SwitchProfile { profile } = action
                && let Some((_, new)) = renamed.iter().find(|(old, _)| old == profile) {
                    *profile = new.clone();
                }
        });
    }
    Ok(added)
}

/// L'app che attiva il profilo; vuota = nessuna.
pub fn set_profile_app(profile: &mut Profile, app: Option<&str>, name: Option<&str>) -> Result<(), String> {
    let app = app.map(str::trim).filter(|a| !a.is_empty());
    if app.is_some_and(|a| a.len() > 1000) || name.is_some_and(|n| n.len() > 200) {
        return Err(tr("valore dell'app non valido", "invalid app value").into());
    }
    profile.app = app.map(Into::into);
    profile.app_name = app.and(name.map(str::trim).filter(|n| !n.is_empty()).map(Into::into));
    Ok(())
}

/// Icona o immagine del profilo: al più una delle due.
pub fn set_profile_look(profile: &mut Profile, icon: Option<&str>, image: Option<&str>) -> Result<(), String> {
    if let Some(name) = icon.filter(|n| icons::markup(n).is_none()) {
        return Err(tf!("icona sconosciuta: {name}", "unknown icon: {name}"));
    }
    if let Some(name) = image.filter(|n| !is_file_name(n)) {
        return Err(tf!("nome di immagine non valido: {name}", "invalid picture name: {name}"));
    }
    profile.image = image.map(Into::into);
    profile.icon = icon.filter(|_| image.is_none()).map(Into::into);
    Ok(())
}

/// Crea una cartella, col primo tasto per tornare indietro, e la fa aprire da un controllo.
/// Restituisce il nome. Un tasto ancora senza aspetto prende anche nome e icona.
pub fn new_folder(profile: &mut Profile, at: &Location, target: Target, trigger: Gesture) -> Result<String, String> {
    if profile.folders.len() >= MAX_FOLDERS {
        return Err(tf!("un profilo ha al massimo {MAX_FOLDERS} cartelle", "a profile has at most {MAX_FOLDERS} folders"));
    }
    let number = (1..).find(|n| !profile.folders.contains_key(&format!("cartella-{n}"))).unwrap_or(1);
    let (id, name) = (format!("cartella-{number}"), tf!("Cartella {number}", "Folder {number}"));
    let mut next = profile.clone();
    next.folders.insert(id.clone(), Folder { name: name.clone(), pages: vec![folder_page(back_key())], ..Default::default() });

    let (parent, page) = at.sheet();
    let key = match target {
        Target::Key(i) => keys_at(&mut next, parent, page)?.get(i).cloned(),
        _ => None,
    };
    let blank = key.as_ref().is_some_and(|k| {
        k.as_ref().is_none_or(|k| k.title.is_empty() && k.icon.is_none() && k.image.is_none() && k.color.is_none())
    });
    // il titolo era il nome della cartella che apriva prima: passa a quella nuova
    let follows = trigger == Gesture::Tap
        && key.flatten().is_some_and(|k| {
            matches!(&k.action, Action::OpenFolder { folder } if next.folders.get(folder).is_some_and(|f| f.name == k.title))
        });
    apply(&mut next, at, target, &Change::Action { trigger, action: Action::OpenFolder { folder: id } })?;
    if blank || follows {
        apply(&mut next, at, target, &Change::Title(name.clone()))?;
    }
    if blank {
        apply(&mut next, at, target, &Change::Icon(Some("folder".into())))?;
        apply(&mut next, at, target, &Change::Color(Some("#C99A2E".into())))?;
    }
    *profile = next;
    Ok(name)
}

/// Cambia nome a una cartella; i tasti che la aprono e portavano il vecchio nome lo seguono.
/// `Ok(false)` se non cambia niente (anche con un nome vuoto, mentre si riscrive).
pub fn rename_folder(profile: &mut Profile, id: &str, name: &str) -> Result<bool, String> {
    let name = clean_title(name);
    let folder = folder_mut(profile, id)?;
    if name.trim().is_empty() || folder.name == name {
        return Ok(false);
    }
    let old = std::mem::replace(&mut folder.name, name.clone());
    for key in all_keys(profile).filter_map(|k| k.as_mut()) {
        if key.title == old && matches!(&key.action, Action::OpenFolder { folder } if folder == id) {
            key.title.clone_from(&name);
        }
    }
    Ok(true)
}

/// Toglie una cartella e restituisce il suo nome. I tasti che la aprivano con un tocco tornano
/// vuoti, aspetto compreso. Le cartelle che conteneva restano nel profilo.
pub fn remove_folder(profile: &mut Profile, id: &str) -> Result<String, String> {
    let removed = profile.folders.remove(id).ok_or_else(no_folder)?;
    let opens = |action: &Action| matches!(action, Action::OpenFolder { folder } if folder == id);
    for key in all_keys(profile).filter_map(|k| k.as_mut()) {
        if opens(&key.action) {
            // pressione lunga e doppio tocco che fanno altro restano
            *key = Key { hold: key.hold.take(), double: key.double.take(), ..Default::default() };
        }
    }
    // anche i tasti tondi perdono nome e icona; quelli delle manopole descrivono la rotazione
    let own = profile.pages.iter_mut().map(|p| &mut p.overrides);
    let own = own.chain(profile.folders.values_mut().map(|f| &mut f.overrides));
    for button in profile.buttons.iter_mut().chain(own.flat_map(|o| o.buttons.iter_mut().flatten())) {
        if opens(&button.press) {
            (button.title, button.icon, button.image, button.color) = (String::new(), None, None, None);
        }
    }
    for_each_action(profile, |action| {
        if opens(action) {
            *action = Action::None;
        }
    });
    for key in all_keys(profile) {
        // un tasto che faceva solo quello torna libero
        if key.as_ref() == Some(&Key::default()) {
            *key = None;
        }
    }
    Ok(removed.name)
}

/// I posti di tutti i tasti con display, nelle pagine e nelle cartelle.
fn all_keys(profile: &mut Profile) -> impl Iterator<Item = &mut Option<Key>> {
    let pages = profile.pages.iter_mut().flat_map(|p| p.keys.iter_mut());
    pages.chain(profile.folders.values_mut().flat_map(|f| f.pages.iter_mut()).flat_map(|p| p.keys.iter_mut()))
}

/// Tutte le azioni di un profilo, ovunque siano.
pub(crate) fn for_each_action(profile: &mut Profile, mut visit: impl FnMut(&mut Action)) {
    let mut keys: Vec<&mut Key> = Vec::new();
    let mut buttons: Vec<&mut Button> = profile.buttons.iter_mut().collect();
    let mut knobs: Vec<&mut Knob> = profile.knobs.iter_mut().collect();
    let mut own: Vec<&mut Overrides> = Vec::new();
    for page in &mut profile.pages {
        keys.extend(page.keys.iter_mut().flatten());
        own.push(&mut page.overrides);
    }
    for folder in profile.folders.values_mut() {
        keys.extend(folder.pages.iter_mut().flat_map(|p| p.keys.iter_mut()).flatten());
        own.push(&mut folder.overrides);
    }
    for own in own {
        buttons.extend(own.buttons.iter_mut().flatten());
        knobs.extend(own.knobs.iter_mut().flatten());
    }
    for k in keys {
        deep(&mut k.action, &mut visit);
        visit_gesture(&mut k.hold, &mut visit);
        visit_gesture(&mut k.double, &mut visit);
    }
    for b in buttons {
        deep(&mut b.press, &mut visit);
        visit_gesture(&mut b.hold, &mut visit);
        visit_gesture(&mut b.double, &mut visit);
    }
    for k in knobs {
        deep(&mut k.press, &mut visit);
        visit_gesture(&mut k.hold, &mut visit);
        if let Rotate::Actions { left, right } = &mut k.rotate {
            deep(left, &mut visit);
            deep(right, &mut visit);
        }
    }
}

/// Visita un'azione e quelle che contiene.
fn deep(action: &mut Action, visit: &mut impl FnMut(&mut Action)) {
    visit(action);
    match action {
        Action::Toggle { turn_on, turn_off, .. } => {
            deep(turn_on, visit);
            deep(turn_off, visit);
        }
        Action::Flow { steps } => steps.iter_mut().for_each(|step| deep(step, visit)),
        _ => {}
    }
}

/// Un'azione dentro un interruttore: niente cartelle, indicatori o altri interruttori.
/// Un segreto cifrato da Windows (base64), o vuoto.
fn sealed_ok(secret: &str) -> bool {
    secret.len() <= 4000 && secret.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
}

fn check_branch(profile: &Profile, action: &Action) -> Result<(), String> {
    if matches!(action, Action::Toggle { .. } | Action::OpenFolder { .. } | Action::PageIndicator | Action::Clock | Action::Timer { .. } | Action::PcStatus { .. } | Action::ServerStatus { .. } | Action::NowPlaying { .. } | Action::Orbital { .. } | Action::Claude) {
        return Err(tr("quest'azione non può stare dentro un'altra", "this action cannot go inside another one").into());
    }
    check_action(profile, action)
}

/// I passaggi di un flusso: come sopra, ma niente flussi annidati; l'attesa vale solo qui.
pub fn check_steps(profile: &Profile, steps: &[Action]) -> Result<(), String> {
    if steps.len() > MAX_STEPS {
        return Err(tf!("un flusso ha al massimo {MAX_STEPS} passaggi", "a flow has at most {MAX_STEPS} steps"));
    }
    steps.iter().try_for_each(|step| match step {
        Action::Wait { ms } if *ms <= MAX_WAIT => Ok(()),
        Action::Wait { .. } => Err(tr("l'attesa è troppo lunga", "the wait is too long").into()),
        Action::Flow { .. } => Err(tr("un flusso non può contenerne un altro", "a flow cannot contain another one").into()),
        other => check_branch(profile, other),
    })
}

/// Un gesto svuotato va tolto: un doppio tocco "niente" farebbe comunque aspettare il tocco.
fn visit_gesture(slot: &mut Option<Action>, visit: &mut impl FnMut(&mut Action)) {
    if let Some(action) = slot {
        deep(action, visit);
        if *action == Action::None {
            *slot = None;
        }
    }
}

/// Il tocco comincia ora ad aprire un'app (non un documento, e non al posto di un'altra app): doppio
/// tocco e pressione lunga, se liberi, ne riducono a icona e chiudono la finestra.
fn first_app(before: &Action, after: &Action) -> bool {
    let chosen = |action: &Action| match action {
        Action::OpenApp { path, .. } => {
            let path = path.trim().to_lowercase();
            path.ends_with(".exe") || path.ends_with(".lnk") || path.starts_with("shell:appsfolder\\")
        }
        _ => false,
    };
    chosen(after) && !matches!(before, Action::OpenApp { path, .. } if !path.trim().is_empty())
}

/// Il primo timer su un tasto si porta dietro la pressione lunga che lo azzera, ben visibile nel menu e
/// cambiabile; se il timer se ne va, se ne va anche quella.
fn timer_hold(hold: &mut Option<Action>, before: &Action, after: &Action) {
    let reset = |action: &Action| matches!(action, Action::Timer { op: crate::timer::Op::Reset, .. });
    match (before, after) {
        (Action::Timer { .. }, Action::Timer { .. }) => {}
        (_, Action::Timer { op: crate::timer::Op::Toggle, mode, minutes, pause, sound }) if hold.is_none() => {
            *hold = Some(Action::Timer { op: crate::timer::Op::Reset, mode: *mode, minutes: *minutes, pause: *pause, sound: sound.clone() });
        }
        (Action::Timer { .. }, _) if hold.as_ref().is_some_and(reset) => *hold = None,
        _ => {}
    }
}

fn window_action(op: WindowOp) -> Action {
    Action::Window { op, path: String::new(), name: String::new(), front: false }
}

fn wrong() -> &'static str {
    tr("questa modifica non vale per questo controllo", "this change does not apply to this control")
}

fn key(profile: &mut Profile, at: &Location, index: usize, change: &Change) -> Result<(), String> {
    if index >= LCD_KEYS {
        return Err(tf!("il tasto {index} non esiste", "key {index} does not exist"));
    }
    let (folder, page) = at.sheet();
    let keys = keys_at(profile, folder, page)?;
    let mut new = keys[index].clone().unwrap_or_default();
    match change {
        Change::Title(title) => new.title = clean_title(title),
        Change::TitlePosition(position) => new.title_position = *position,
        Change::HideBadge(hide) => new.hide_badge = *hide,
        Change::Icon(icon) => {
            new.icon = icon.clone();
            set_image(&mut new, None);
        }
        Change::Color(color) => new.color = color.clone(),
        Change::Image(image) => set_image(&mut new, image.clone()),
        Change::ImageFit(fit) => new.image_fit = *fit,
        Change::ImageSize(size) => {
            new.image_size = Some((*size).clamp(MIN_IMAGE_SIZE, 100)).filter(|s| *s < 100);
        }
        Change::Clear => new = Key::default(),
        Change::Action { trigger, action } => match trigger {
            Gesture::Tap => {
                follow_icon(&mut new.icon, new.image.is_some(), &new.action, action);
                if first_app(&new.action, action) {
                    new.double.get_or_insert(window_action(WindowOp::Minimize));
                    new.hold.get_or_insert(window_action(WindowOp::Close));
                }
                timer_hold(&mut new.hold, &new.action, action);
                new.action = action.clone();
            }
            Gesture::Hold => new.hold = optional(action),
            Gesture::Double => new.double = optional(action),
        },
        _ => return Err(wrong().into()),
    }
    // un tasto senza niente è un tasto libero
    keys[index] = (new != Key::default()).then_some(new);
    Ok(())
}

/// L'icona che un'azione sulle Impostazioni mette da sé sul controllo.
fn settings_icon(action: &Action) -> Option<&'static str> {
    match action {
        Action::OpenMixer => Some("mixer"),
        Action::OpenTaskManager => Some("list"),
        Action::OpenSettings { page } => Some(page.icon()),
        _ => None,
    }
}

/// L'icona che la stessa azione metteva prima: nei profili salvati vale ancora come automatica.
fn former_settings_icon(action: &Action) -> Option<&'static str> {
    use crate::model::SettingsPage as Page;
    match action {
        Action::OpenMixer => Some("sliders"),
        Action::OpenSettings { page: Page::System } => Some("monitor"),
        Action::OpenSettings { page: Page::Display } => Some("sun"),
        Action::OpenSettings { page: Page::Sound } => Some("speaker"),
        Action::OpenSettings { page: Page::Apps } => Some("grid"),
        Action::OpenSettings { page: Page::Time } => Some("clock"),
        Action::OpenSettings { page: Page::Privacy } => Some("lock"),
        _ => None,
    }
}

/// Scegliendo un'altra pagina l'icona la segue, a meno che ne sia stata scelta una a mano.
fn follow_icon(icon: &mut Option<String>, pictured: bool, old: &Action, new: &Action) {
    let Some(wanted) = settings_icon(new) else { return };
    if !pictured && (icon.is_none() || icon.as_deref() == settings_icon(old) || icon.as_deref() == former_settings_icon(old)) {
        *icon = Some(wanted.into());
    }
}

fn overrides<'a>(profile: &'a mut Profile, at: &Location) -> Result<&'a mut Overrides, String> {
    match at.sheet() {
        (Some(id), _) => Ok(&mut folder_mut(profile, id)?.overrides),
        (None, page) => Ok(&mut profile.pages.get_mut(page).ok_or_else(no_page)?.overrides),
    }
}

fn button(profile: &mut Profile, at: &Location, index: usize, change: &Change) -> Result<(), String> {
    let base = profile.buttons.get(index).ok_or(tr("il tasto tondo non esiste", "the round button does not exist"))?.clone();
    let over = &mut overrides(profile, at)?.buttons[index];
    if let Change::Local(local) = change {
        *over = local.then(|| over.clone().unwrap_or(base));
        return Ok(());
    }
    // si modifica quello che si sta guardando: la versione di qui se c'è, altrimenti quella comune
    let local = over.is_some();
    let button: &mut Button = if local {
        overrides(profile, at)?.buttons[index].as_mut().ok_or(wrong())?
    } else {
        &mut profile.buttons[index]
    };
    match change {
        Change::Clear => *button = Button::default(),
        Change::Title(title) => button.title = clean_title(title),
        Change::Icon(icon) => {
            button.icon = icon.clone();
            button.image = None;
        }
        Change::Image(image) => button.image = image.clone(),
        Change::Color(color) => button.color = color.clone(),
        Change::Action { trigger, action } => match trigger {
            Gesture::Tap => {
                follow_icon(&mut button.icon, button.image.is_some(), &button.press, action);
                if first_app(&button.press, action) {
                    button.double.get_or_insert(window_action(WindowOp::Minimize));
                    button.hold.get_or_insert(window_action(WindowOp::Close));
                }
                button.press = action.clone();
            }
            Gesture::Hold => button.hold = optional(action),
            Gesture::Double => button.double = optional(action),
        },
        _ => return Err(wrong().into()),
    }
    Ok(())
}

fn knob(profile: &mut Profile, at: &Location, index: usize, change: &Change) -> Result<(), String> {
    let base = profile.knobs.get(index).ok_or(tr("la manopola non esiste", "the knob does not exist"))?.clone();
    let over = &mut overrides(profile, at)?.knobs[index];
    if let Change::Local(local) = change {
        *over = local.then(|| over.clone().unwrap_or(base));
        return Ok(());
    }
    let local = over.is_some();
    let knob: &mut Knob = if local {
        overrides(profile, at)?.knobs[index].as_mut().ok_or(wrong())?
    } else {
        &mut profile.knobs[index]
    };
    match change {
        Change::Clear => *knob = Knob::default(),
        Change::Title(title) => knob.title = clean_title(title),
        Change::Icon(icon) => {
            knob.icon = icon.clone();
            knob.image = None;
        }
        Change::Image(image) => knob.image = image.clone(),
        Change::Color(color) => knob.color = color.clone(),
        Change::Action { trigger, action } => match trigger {
            Gesture::Tap => knob.press = action.clone(),
            Gesture::Hold => knob.hold = optional(action),
            Gesture::Double => return Err(tr("le manopole non hanno il doppio tocco", "knobs have no double tap").into()),
        },
        Change::Rotate(rotate) => knob.rotate = rotate.clone(),
        Change::Step(step) => knob.step = (*step).clamp(1, MAX_STEP),
        Change::Acceleration(on) => knob.acceleration = *on,
        Change::Popup(on) => knob.popup = *on,
        _ => return Err(wrong().into()),
    }
    Ok(())
}

fn optional(action: &Action) -> Option<Action> {
    (*action != Action::None).then(|| action.clone())
}

fn clean_title(title: &str) -> String {
    title.chars().filter(|c| !c.is_control()).take(MAX_TITLE).collect()
}

/// Un'immagine nuova riparte dall'adattamento automatico.
fn set_image(key: &mut Key, image: Option<String>) {
    key.image = image;
    key.image_fit = ImageFit::default();
    key.image_size = None;
}

/// Le azioni che ha senso ripetere a ogni scatto di una manopola.
fn turnable(action: &Action) -> bool {
    matches!(
        action,
        Action::None
            | Action::Mouse { .. }
            | Action::Hotkey { .. }
            | Action::Media { .. }
            | Action::PageNext
            | Action::PagePrevious
            | Action::PageGoto { .. }
            | Action::Back
            | Action::SwitchProfile { .. }
            | Action::Brightness { .. }
    )
}

fn check(profile: &Profile, change: &Change) -> Result<(), String> {
    match change {
        Change::Icon(Some(name)) if icons::markup(name).is_none() => Err(tf!("icona sconosciuta: {name}", "unknown icon: {name}")),
        Change::Color(Some(color)) if !is_color(color) => Err(tf!("colore non valido: {color}", "invalid colour: {color}")),
        Change::Image(Some(name)) if !is_file_name(name) => Err(tf!("nome di immagine non valido: {name}", "invalid picture name: {name}")),
        Change::Action { action, .. } => check_action(profile, action),
        Change::Rotate(Rotate::VolumeApp { apps })
            if apps.len() > 8 || apps.iter().any(|a| a.name.len() > 200 || a.path.len() > 1000) =>
        {
            Err(tr("troppe app per una manopola", "too many apps for one knob").into())
        }
        Change::Rotate(Rotate::Actions { left, right }) => [left, right].into_iter().try_for_each(|action| {
            if !turnable(action) {
                return Err(tr("questa azione non si può mettere sulla rotazione", "this action cannot go on the rotation").into());
            }
            check_action(profile, action)
        }),
        _ => Ok(()),
    }
}

fn check_action(profile: &Profile, action: &Action) -> Result<(), String> {
    let ok = match action {
        Action::Flow { steps } => {
            check_steps(profile, steps)?;
            true
        }
        Action::Wait { .. } => false,
        Action::Toggle { turn_on, turn_off, title, icon, color } => {
            check_branch(profile, turn_on)?;
            check_branch(profile, turn_off)?;
            title.chars().count() <= 40
                && icon.as_deref().is_none_or(|n| icons::markup(n).is_some())
                && color.as_deref().is_none_or(is_color)
        }
        Action::OpenFolder { folder } => profile.folders.contains_key(folder),
        Action::PageGoto { page } => (1..=99).contains(page),
        Action::Brightness { change, value } => (-100..=100).contains(change) && value.is_none_or(|v| (10..=100).contains(&v)),
        Action::OpenApp { path, name, .. } | Action::Window { path, name, .. } => path.len() <= 1000 && name.len() <= 200,
        Action::PlaySound { file, volume, output, .. } => file.len() <= 1000 && *volume <= 100 && output.len() <= 300,
        Action::OpenUrl { url, .. } => url.len() <= 2000,
        Action::Text { text, .. } => text.len() <= 5000,
        // un blocco cifrato da Windows in base64: qualche centinaio di byte
        Action::Password { secret, .. } => sealed_ok(secret),
        Action::WebRequest { url, body, auth, .. } => crate::web::valid_url(url) && body.len() <= crate::web::MAX_BODY && sealed_ok(auth),
        Action::ServerStatus { url, auth } => crate::web::valid_url(url) && sealed_ok(auth),
        Action::SwitchAudioOutput { outputs, icons } => {
            outputs.len() <= 16 && outputs.iter().all(|o| o.len() <= 200)
                && icons.len() <= 16 && icons.iter().all(|(id, icon)| id.len() <= 200 && icon.len() <= 40)
        }
        Action::Mouse { amount, x, y, .. } => (-100..=100).contains(amount) && x.abs() <= 5000 && y.abs() <= 5000,
        Action::Hotkey { keys } => keys.len() <= 8 && keys.iter().all(|k| k.len() <= 20),
        Action::Media { key } => MEDIA_KEYS.contains(&key.as_str()),
        Action::Timer { minutes, pause, sound, .. } => {
            let range = 1..=crate::timer::MAX_MINUTES;
            range.contains(minutes) && range.contains(pause) && sound.len() <= 1000
        }
        _ => true,
    };
    ok.then_some(()).ok_or_else(|| tr("valore dell'azione non valido", "invalid action value").into())
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_file_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\', ':']) && name != "." && name != ".."
}

/// Le modifiche che arrivano a raffica, mentre si scrive o si trascina un cursore: che campo e che
/// genere di valore. Una scelta da un elenco non è tra queste e si annulla da sola.
fn burst(change: &Change) -> Option<(&'static str, u8)> {
    Some(match change {
        Change::Title(_) => ("title", 0),
        Change::Color(_) => ("color", 0),
        Change::ImageSize(_) => ("size", 0),
        Change::Step(_) => ("step", 0),
        Change::Action { trigger, action } => {
            let written = match action {
                Action::OpenUrl { .. } => 1,
                Action::Text { .. } => 2,
                Action::Password { .. } => 6,
                Action::OpenApp { .. } => 3,
                Action::PlaySound { .. } => 4,
                Action::Hotkey { .. } => 5,
                Action::Timer { .. } => 7,
                _ => return None,
            };
            let field = match trigger {
                Gesture::Tap => "tap",
                Gesture::Hold => "hold",
                Gesture::Double => "double",
            };
            (field, written)
        }
        _ => return None,
    })
}

struct Step {
    profile: Profile,
    at: Location,
}

#[derive(Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Ultima modifica "a raffica": dove, cosa (controllo e campo, o cartella) e quando.
    typing: Option<(Location, String, u64)>,
}

impl History {
    /// Registra com'era il profilo prima di una modifica riuscita.
    pub fn record(&mut self, before: Profile, at: &Location, target: Target, change: &Change, now: u64) {
        let what = burst(change).map(|kind| format!("{target:?} {kind:?}"));
        self.add(before, at, what, now);
    }

    /// Come `record`, per il nome di una cartella che si sta scrivendo.
    pub fn record_rename(&mut self, before: Profile, at: &Location, folder: &str, now: u64) {
        self.add(before, at, Some(format!("cartella {folder}")), now);
    }

    /// `what` riconosce le modifiche a raffica, che si uniscono alla precedente.
    fn add(&mut self, before: Profile, at: &Location, what: Option<String>, now: u64) {
        let merge = what.is_some()
            && self.typing.as_ref().is_some_and(|(l, w, when)| {
                l == at && Some(w) == what.as_ref() && now.saturating_sub(*when) < MERGE_MS
            });
        if merge {
            self.redo.clear();
        } else {
            self.push(before, at.clone());
        }
        self.typing = what.map(|w| (at.clone(), w, now));
    }

    /// Un passo che si annulla da solo: chiude anche la raffica in corso.
    pub fn push(&mut self, before: Profile, at: Location) {
        self.redo.clear();
        self.typing = None;
        self.undo.push(Step { profile: before, at });
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
    }

    /// Dimentica i passi di un profilo che non c'è più.
    pub fn forget(&mut self, profile: &str) {
        self.undo.retain(|s| s.profile.id != profile);
        self.redo.retain(|s| s.profile.id != profile);
        self.typing = None;
    }

    /// Annulla (o ripristina): scambia il profilo salvato con quello attuale e dice dove guardare.
    pub fn step(&mut self, profiles: &mut [Profile], redo: bool) -> Option<Location> {
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let step = from.pop()?;
        let current = profiles.iter_mut().find(|p| p.id == step.profile.id)?;
        let previous = std::mem::replace(current, step.profile);
        to.push(Step { profile: previous, at: step.at.clone() });
        self.typing = None;
        Some(step.at)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_page(profile: &Profile) -> Location {
        Location { profile: profile.id.clone(), page: 0, folder: None }
    }

    #[test]
    fn profili_nuovi_copiati_e_con_un_app() {
        let mut library = crate::example::library();
        let like = library.profiles[0].clone();
        let created = new_profile(&library.profiles, Some(&like), "  Giochi   del   sabato ").unwrap();
        assert_eq!((created.id.as_str(), created.name.as_str()), ("giochi-del-sabato", "Giochi del sabato"));
        assert_eq!((created.pages.len(), created.knobs.clone(), created.buttons.clone()), (1, like.knobs.clone(), like.buttons.clone()));
        assert!(created.pages[0].keys.iter().all(Option::is_none));
        library.profiles.push(created);
        // un nome già preso o senza lettere dà un nome di file libero
        assert_eq!(profile_id(&library.profiles, "Giochi del sabato"), "giochi-del-sabato-2");
        assert_eq!(profile_id(&library.profiles, "😀"), "profilo");
        assert!(new_profile(&library.profiles, None, "   ").is_err());
        assert!(clean_profile_name(&"x".repeat(100)).unwrap().len() <= 40);

        let mut source = library.profiles[1].clone();
        set_profile_app(&mut source, Some(" Spotify.exe "), Some("Spotify")).unwrap();
        assert_eq!((source.app.as_deref(), source.app_name.as_deref()), (Some("Spotify.exe"), Some("Spotify")));
        let copy = duplicate_profile(&library.profiles, &source).unwrap();
        assert_eq!((copy.app.clone(), copy.pages.clone()), (None, source.pages.clone()));
        assert!(copy.name.ends_with("(copia)") && copy.id != source.id);
        set_profile_app(&mut source, Some("  "), Some("Spotify")).unwrap();
        assert_eq!((source.app, source.app_name), (None, None));
    }

    #[test]
    fn le_pagine_delle_impostazioni_portano_la_loro_icona() {
        use crate::model::SettingsPage;
        let mut profile = crate::example::library().profiles.remove(0);
        let at = Location { profile: profile.id.clone(), page: 0, folder: None };
        let choose = |profile: &mut Profile, action: Action| {
            let change = Change::Action { trigger: Gesture::Tap, action };
            apply(profile, &at, Target::Button(0), &change).unwrap();
            profile.buttons[0].icon.clone()
        };
        let page = |page| Action::OpenSettings { page };
        profile.buttons[0] = Button::default();
        assert_eq!(choose(&mut profile, page(SettingsPage::Network)).as_deref(), Some("wifi"));
        assert_eq!(choose(&mut profile, page(SettingsPage::Bluetooth)).as_deref(), Some("bluetooth"));
        assert_eq!(choose(&mut profile, Action::OpenMixer).as_deref(), Some("mixer"));
        assert_eq!(choose(&mut profile, Action::OpenTaskManager).as_deref(), Some("list"));
        // un'icona scelta a mano resta
        profile.buttons[0].icon = Some("heart".into());
        assert_eq!(choose(&mut profile, page(SettingsPage::Update)).as_deref(), Some("heart"));
        // ogni pagina ha un'icona che esiste e un indirizzo delle Impostazioni
        for page in [SettingsPage::Home, SettingsPage::Bluetooth, SettingsPage::Gaming, SettingsPage::Accessibility] {
            assert!(crate::icons::markup(page.icon()).is_some(), "{}", page.icon());
            assert!(page.uri(false).starts_with("ms-settings:"));
        }
        // Windows 10 non apre queste tre con l'indirizzo di Windows 11; le altre sono uguali
        for (page, old, new) in [
            (SettingsPage::System, "ms-settings:display", "ms-settings:system"),
            (SettingsPage::Accounts, "ms-settings:yourinfo", "ms-settings:accounts"),
            (SettingsPage::Accessibility, "ms-settings:easeofaccess-display", "ms-settings:easeofaccess"),
            (SettingsPage::Update, "ms-settings:windowsupdate", "ms-settings:windowsupdate"),
        ] {
            assert_eq!((page.uri(true), page.uri(false)), (old, new));
        }
    }

    #[test]
    fn scambiando_tasti_e_tondi() {
        let mut profile = crate::example::library().profiles.remove(0);
        let at = Location { profile: profile.id.clone(), page: 0, folder: None };
        let before = profile.clone();
        assert_eq!(swap(&mut profile, &at, Target::Key(0), Target::Key(4)), Ok(true));
        assert_eq!(profile.pages[0].keys[4], before.pages[0].keys[0]);
        assert_eq!(profile.pages[0].keys[0], before.pages[0].keys[4]);
        // gli altri restano dove sono
        assert_eq!(profile.pages[0].keys[1..4], before.pages[0].keys[1..4]);
        assert_eq!(profile.pages[1..], before.pages[1..]);

        // un tondo si sposta ovunque, anche dove ha una versione di quella pagina
        let local = Button { title: "Locale".into(), ..Default::default() };
        profile.pages[1].overrides.buttons[0] = Some(local.clone());
        assert_eq!(swap(&mut profile, &at, Target::Button(0), Target::Button(2)), Ok(true));
        assert_eq!((&profile.buttons[2], &profile.buttons[0]), (&before.buttons[0], &before.buttons[2]));
        assert_eq!(profile.pages[1].overrides.buttons[2], Some(local));
        assert_eq!(profile.pages[1].overrides.buttons[0], None);

        assert_eq!(swap(&mut profile, &at, Target::Key(1), Target::Key(1)), Ok(false));
        assert!(swap(&mut profile, &at, Target::Key(1), Target::Button(1)).is_err());
        let (first, second) = (profile.knobs[0].clone(), profile.knobs[1].clone());
        profile.pages[1].overrides.knobs[0] = Some(second.clone());
        assert_eq!(swap(&mut profile, &at, Target::Knob(0), Target::Knob(1)), Ok(true));
        assert_eq!((&profile.knobs[0], &profile.knobs[1]), (&second, &first));
        assert_eq!(profile.pages[1].overrides.knobs[1], Some(second));
        assert_eq!(profile.pages[1].overrides.knobs[0], None);
        assert!(swap(&mut profile, &at, Target::Knob(0), Target::Knob(3)).is_err());
        assert!(swap(&mut profile, &at, Target::Key(0), Target::Key(9)).is_err());

        // dentro una cartella si scambiano i suoi
        let folder = profile.folders.keys().next().unwrap().clone();
        let inside = Location { folder: Some(FolderAt { id: folder.clone(), page: 0 }), ..at };
        let keys = profile.folders[&folder].pages[0].keys.clone();
        assert_eq!(swap(&mut profile, &inside, Target::Key(0), Target::Key(5)), Ok(true));
        assert_eq!(profile.folders[&folder].pages[0].keys[5], keys[0]);
    }

    #[test]
    fn scegliendo_un_app_si_hanno_riduci_e_chiudi() {
        let mut library = crate::example::library();
        let profile = &mut library.profiles[0];
        let at = Location { profile: profile.id.clone(), page: 0, folder: None };
        let app = |path: &str| Change::Action { trigger: Gesture::Tap, action: Action::OpenApp { path: path.into(), name: "App".into(), show_running: false } };
        let slot = |p: &Profile| p.pages[0].keys[5].clone().unwrap();
        apply(profile, &at, Target::Key(5), &Change::Clear).unwrap();

        // prima la voce senza app, poi la scelta: è il percorso dell'interfaccia
        apply(profile, &at, Target::Key(5), &app("")).unwrap();
        assert_eq!((slot(profile).double, slot(profile).hold), (None, None));
        apply(profile, &at, Target::Key(5), &app("shell:AppsFolder\\Discord")).unwrap();
        let key = slot(profile);
        assert_eq!((key.double, key.hold), (Some(window_action(WindowOp::Minimize)), Some(window_action(WindowOp::Close))));

        // tolti, cambiando app non ritornano
        let none = Change::Action { trigger: Gesture::Double, action: Action::None };
        apply(profile, &at, Target::Key(5), &none).unwrap();
        apply(profile, &at, Target::Key(5), &app("chrome.exe")).unwrap();
        assert_eq!(slot(profile).double, None);

        // un documento non è un'app; sui tondi vale come sui tasti
        apply(profile, &at, Target::Key(5), &Change::Clear).unwrap();
        apply(profile, &at, Target::Key(5), &app(r"C:\note.txt")).unwrap();
        assert_eq!((slot(profile).double, slot(profile).hold), (None, None));
        apply(profile, &at, Target::Button(0), &Change::Clear).unwrap();
        apply(profile, &at, Target::Button(0), &app("spotify.exe")).unwrap();
        assert!(profile.buttons[0].double.is_some() && profile.buttons[0].hold.is_some());
    }

    #[test]
    fn la_password_deve_essere_un_blocco_cifrato() {
        let profile = Profile::default();
        let web = |url: &str, auth: &str| check_action(&profile, &Action::ServerStatus { url: url.into(), auth: auth.into() }).is_ok();
        assert!(web("", "") && web("https://", "") && web("https://example.com/x", "QmVhcmVy") && !web("ftp://example.com", "") && !web("https://example.com", "non cifrato!"));
        assert!(check_branch(&profile, &Action::ServerStatus { url: String::new(), auth: String::new() }).is_err(), "uno stato non sta dentro un altro tasto");
        let ok = |secret: &str| check_action(&profile, &Action::Password { secret: secret.into(), enter: false }).is_ok();
        assert!(ok("") && ok("AQIDBAUG+/==") && !ok("password in chiaro!") && !ok(&"A".repeat(4001)));
        assert!(check_action(&profile, &Action::Text { text: "x".repeat(5001), enter: false, paste: false }).is_err());
    }

    #[test]
    fn spostando_una_pagina_i_rimandi_la_seguono() {
        let goto = |page| Action::PageGoto { page };
        let mut p = Profile { id: "x".into(), pages: vec![Default::default(); 4], ..Default::default() };
        // le pagine si riconoscono dal primo tasto: A B C D
        for (i, name) in ["A", "B", "C", "D"].into_iter().enumerate() {
            p.pages[i].keys[0] = Some(Key { title: name.into(), action: goto(i + 1), ..Default::default() });
        }
        p.buttons[0].press = goto(1);
        p.pages[3].keys[1] = Some(Key { action: goto(9), ..Default::default() });

        assert_eq!(move_page(&mut p, None, 0, 2), Ok(true)); // B C A D
        let titles: Vec<_> = p.pages.iter().map(|g| g.keys[0].as_ref().unwrap().title.clone()).collect();
        assert_eq!(titles, ["B", "C", "A", "D"]);
        // ogni tasto porta ancora alla pagina che ha il suo nome: B ora è la 1, C la 2, A la 3
        let targets: Vec<_> = p.pages.iter().map(|g| g.keys[0].as_ref().unwrap().action.clone()).collect();
        assert_eq!(targets, [goto(1), goto(2), goto(3), goto(4)]);
        assert_eq!(p.buttons[0].press, goto(3)); // A è la terza
        assert_eq!(p.pages[3].keys[1].as_ref().unwrap().action, goto(9));

        assert_eq!(move_page(&mut p, None, 3, 0), Ok(true)); // D B C A
        assert_eq!(p.buttons[0].press, goto(4));
        assert_eq!(move_page(&mut p, None, 1, 1), Ok(false));
        assert!(move_page(&mut p, None, 1, 9).is_err());
    }

    #[test]
    fn togliendo_una_pagina_i_rimandi_scalano() {
        let goto = |page| Action::PageGoto { page };
        let mut p = Profile { id: "x".into(), pages: vec![Default::default(); 3], ..Default::default() };
        p.pages[0].keys[0] = Some(Key { action: goto(3), hold: Some(goto(1)), double: Some(goto(2)), ..Default::default() });
        p.pages[2].overrides.knobs[0] = Some(Knob { press: goto(3), ..Default::default() });
        p.buttons[1].press = goto(3);
        p.folders.entry("f".into()).or_default().pages[0].keys[5] = Some(Key { action: goto(3), ..Default::default() });

        remove_page(&mut p, None, 1).unwrap();
        assert_eq!(p.pages.len(), 2);
        let key = p.pages[0].keys[0].as_ref().unwrap();
        assert_eq!((&key.action, key.hold.as_ref(), key.double.as_ref()), (&goto(2), Some(&goto(1)), Some(&goto(2))));
        assert_eq!(p.pages[1].overrides.knobs[0].as_ref().unwrap().press, goto(2));
        assert_eq!(p.buttons[1].press, goto(2));
        assert_eq!(p.folders["f"].pages[0].keys[5].as_ref().unwrap().action, goto(2));

        assert!(remove_page(&mut p, None, 7).is_err());
        remove_page(&mut p, None, 0).unwrap();
        assert!(remove_page(&mut p, None, 0).is_err(), "l'ultima pagina resta");
        while add_page(&mut p, None).is_ok() {}
        assert_eq!(p.pages.len(), MAX_PAGES);
    }

    #[test]
    fn cartella_nuova_rinominata_ed_eliminata() {
        let mut p = Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() };
        let at = first_page(&p);
        p.pages[0].keys[1] = Some(Key { title: "Giochi".into(), ..Default::default() });
        new_folder(&mut p, &at, Target::Key(0), Gesture::Tap).unwrap();
        new_folder(&mut p, &at, Target::Key(1), Gesture::Tap).unwrap();
        assert_eq!(p.folders.keys().collect::<Vec<_>>(), ["cartella-1", "cartella-2"]);
        assert_eq!(p.folders["cartella-1"].pages[0].keys[0].as_ref().unwrap().action, Action::Back);
        let key = |p: &Profile, i: usize| p.pages[0].keys[i].clone().unwrap();
        // il tasto libero prende nome e icona, quello già configurato resta com'era
        assert_eq!((key(&p, 0).title.as_str(), key(&p, 0).icon.as_deref()), ("Cartella 1", Some("folder")));
        assert_eq!((key(&p, 1).title.as_str(), key(&p, 1).icon), ("Giochi", None));

        assert_eq!(rename_folder(&mut p, "cartella-1", "  "), Ok(false));
        assert_eq!(rename_folder(&mut p, "cartella-1", "Video\n"), Ok(true));
        assert_eq!((p.folders["cartella-1"].name.as_str(), key(&p, 0).title.as_str()), ("Video", "Video"));
        assert_eq!(rename_folder(&mut p, "cartella-2", "Musica"), Ok(true));
        assert_eq!(key(&p, 1).title, "Giochi", "un titolo diverso dal nome non si tocca");

        let open = Action::OpenFolder { folder: "cartella-1".into() };
        p.buttons[0] = Button { title: "Vai".into(), double: Some(open.clone()), ..Default::default() };
        p.buttons[1] = Button { title: "Video".into(), icon: Some("folder".into()), press: open.clone(), ..Default::default() };
        let other = Action::Media { key: "next".into() };
        p.pages[0].keys[3] = Some(Key { title: "Video".into(), action: open.clone(), hold: Some(other.clone()), ..Default::default() });
        p.pages[0].overrides.knobs[2] = Some(Knob { press: open.clone(), hold: Some(open.clone()), ..Default::default() });
        p.pages[0].keys[5] = Some(Key { action: open.clone(), ..Default::default() });
        p.folders.get_mut("cartella-2").unwrap().pages[0].keys[3] = Some(Key { action: open, ..Default::default() });
        assert_eq!(remove_folder(&mut p, "cartella-1"), Ok("Video".into()));
        assert!(p.pages[0].keys[0].is_none(), "il tasto che la apriva torna vuoto");
        assert_eq!(p.pages[0].keys[3], Some(Key { hold: Some(other), ..Default::default() }));
        // chi la apriva solo col doppio tocco tiene il suo aspetto
        assert_eq!((p.buttons[0].title.as_str(), p.buttons[0].double.clone()), ("Vai", None));
        assert_eq!(p.buttons[1], Button::default());
        let knob = p.pages[0].overrides.knobs[2].as_ref().unwrap();
        assert_eq!((&knob.press, &knob.hold), (&Action::None, &None));
        assert!(p.pages[0].keys[5].is_none() && p.folders["cartella-2"].pages[0].keys[3].is_none());
        assert_eq!(key(&p, 1).title, "Giochi", "il tasto di un'altra cartella non si tocca");
        assert!(remove_folder(&mut p, "cartella-1").is_err());
        // il numero libero si riusa
        new_folder(&mut p, &at, Target::Key(2), Gesture::Tap).unwrap();
        assert!(p.folders.contains_key("cartella-1"));

        // scelta una cartella esistente e poi "Nuova": il tasto senza aspetto lo prende lo stesso,
        // e rifacendo "Nuova" il nome segue
        p.pages[0].keys[4] = Some(Key { action: Action::OpenFolder { folder: "cartella-2".into() }, ..Default::default() });
        new_folder(&mut p, &at, Target::Key(4), Gesture::Tap).unwrap();
        assert_eq!((key(&p, 4).title.as_str(), key(&p, 4).icon.as_deref()), ("Cartella 3", Some("folder")));
        new_folder(&mut p, &at, Target::Key(4), Gesture::Tap).unwrap();
        assert_eq!(key(&p, 4).title, "Cartella 4");
    }

    #[test]
    fn svuota_anche_tondi_e_manopole() {
        let mut p = Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() };
        let at = first_page(&p);
        p.buttons[0] = Button { title: "Avanti".into(), press: Action::PageNext, ..Default::default() };
        p.knobs[0] = Knob { title: "Volume".into(), rotate: Rotate::VolumeMaster, ..Default::default() };
        assert_eq!(apply(&mut p, &at, Target::Button(0), &Change::Clear), Ok(true));
        assert_eq!(apply(&mut p, &at, Target::Knob(0), &Change::Clear), Ok(true));
        assert_eq!((&p.buttons[0], &p.knobs[0]), (&Button::default(), &Knob::default()));
    }

    #[test]
    fn modifica_crea_e_svuota_un_tasto() {
        let mut p = Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() };
        let at = first_page(&p);
        assert_eq!(apply(&mut p, &at, Target::Key(2), &Change::Title(String::new())), Ok(false));
        assert!(p.pages[0].keys[2].is_none());
        assert_eq!(apply(&mut p, &at, Target::Key(2), &Change::Title("Ciao".into())), Ok(true));
        assert_eq!(p.pages[0].keys[2].as_ref().unwrap().title, "Ciao");
        assert_eq!(apply(&mut p, &at, Target::Key(2), &Change::Clear), Ok(true));
        assert!(p.pages[0].keys[2].is_none());
    }

    #[test]
    fn l_icona_scelta_sostituisce_l_immagine() {
        let mut p = Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() };
        let at = first_page(&p);
        apply(&mut p, &at, Target::Key(0), &Change::Image(Some("a.png".into()))).unwrap();
        apply(&mut p, &at, Target::Key(0), &Change::Icon(Some("music".into()))).unwrap();
        let key = p.pages[0].keys[0].as_ref().unwrap();
        assert_eq!((key.image.as_deref(), key.icon.as_deref()), (None, Some("music")));
    }

    #[test]
    fn rifiuta_valori_e_posizioni_non_validi() {
        let mut p = Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() };
        let at = first_page(&p);
        for change in [
            Change::Icon(Some("non-esiste".into())),
            Change::Color(Some("rosso".into())),
            Change::Image(Some("../fuori.png".into())),
            Change::Image(Some("C:\\x.png".into())),
        ] {
            assert!(apply(&mut p, &at, Target::Key(0), &change).is_err(), "{change:?}");
        }
        assert!(apply(&mut p, &at, Target::Key(6), &Change::Clear).is_err());
        assert!(apply(&mut p, &Location { page: 9, ..at.clone() }, Target::Key(0), &Change::Clear).is_err());
        assert!(apply(&mut p, &Location { folder: Some(FolderAt { id: "no".into(), page: 0 }), ..at }, Target::Key(0), &Change::Clear).is_err());
    }

    #[test]
    fn scrivere_un_titolo_si_annulla_in_un_colpo() {
        let mut profiles = vec![Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() }];
        let at = first_page(&profiles[0]);
        let mut history = History::default();
        for (title, now) in [("C", 0), ("Ci", 300), ("Ciao", 600), ("Ciao!", 5000)] {
            let change = Change::Title(title.into());
            let before = profiles[0].clone();
            apply(&mut profiles[0], &at, Target::Key(0), &change).unwrap();
            history.record(before, &at, Target::Key(0), &change, now);
        }
        let title = |p: &[Profile]| p[0].pages[0].keys[0].as_ref().map(|k| k.title.clone());
        assert_eq!(history.step(&mut profiles, false), Some(at.clone()));
        assert_eq!(title(&profiles).as_deref(), Some("Ciao"));
        history.step(&mut profiles, false);
        assert_eq!(title(&profiles), None);
        assert!(!history.can_undo());
        history.step(&mut profiles, true);
        history.step(&mut profiles, true);
        assert_eq!(title(&profiles).as_deref(), Some("Ciao!"));
        assert!(!history.can_redo());
    }

    fn set(trigger: Gesture, action: Action) -> Change {
        Change::Action { trigger, action }
    }

    #[test]
    fn gesti_di_tasti_tondi_e_manopole() {
        let mut p = crate::example::library().profiles.into_iter().find(|p| p.id == "windows").unwrap();
        let at = first_page(&p);
        apply(&mut p, &at, Target::Key(4), &set(Gesture::Hold, Action::PagePrevious)).unwrap();
        assert_eq!(p.pages[0].keys[4].as_ref().unwrap().hold, Some(Action::PagePrevious));
        // "niente" toglie il gesto, così il tocco torna immediato
        apply(&mut p, &at, Target::Key(4), &set(Gesture::Hold, Action::None)).unwrap();
        assert_eq!(p.pages[0].keys[4].as_ref().unwrap().hold, None);

        apply(&mut p, &at, Target::Button(0), &set(Gesture::Double, Action::ScreenOff)).unwrap();
        assert_eq!(p.buttons[0].double, Some(Action::ScreenOff));
        apply(&mut p, &at, Target::Knob(2), &Change::Rotate(Rotate::Brightness)).unwrap();
        apply(&mut p, &at, Target::Knob(2), &Change::Step(200)).unwrap();
        assert_eq!((p.knobs[2].rotate.clone(), p.knobs[2].step), (Rotate::Brightness, MAX_STEP));
        assert!(apply(&mut p, &at, Target::Knob(2), &set(Gesture::Double, Action::Mute)).is_err());
        assert!(apply(&mut p, &at, Target::Button(0), &Change::Step(3)).is_err());
        let missing = set(Gesture::Tap, Action::OpenFolder { folder: "non-esiste".into() });
        assert!(apply(&mut p, &at, Target::Key(0), &missing).is_err());
        let media = set(Gesture::Tap, Action::Media { key: "boh".into() });
        assert!(apply(&mut p, &at, Target::Button(0), &media).is_err());
    }

    #[test]
    fn scelte_dall_elenco_si_annullano_una_alla_volta() {
        let mut profiles = vec![Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() }];
        let at = first_page(&profiles[0]);
        let mut history = History::default();
        let url = |u: &str| Action::OpenUrl { url: u.into(), new_window: false };
        for (action, now) in [(Action::PageNext, 0), (Action::Back, 100), (url("h"), 200), (url("ht"), 300)] {
            let change = set(Gesture::Tap, action);
            let before = profiles[0].clone();
            apply(&mut profiles[0], &at, Target::Key(0), &change).unwrap();
            history.record(before, &at, Target::Key(0), &change, now);
        }
        let action = |p: &[Profile]| p[0].pages[0].keys[0].as_ref().map(|k| k.action.clone());
        history.step(&mut profiles, false);
        assert_eq!(action(&profiles), Some(Action::Back), "il testo scritto va via tutto insieme");
        history.step(&mut profiles, false);
        assert_eq!(action(&profiles), Some(Action::PageNext));
    }

    #[test]
    fn scegliere_un_app_mette_azione_nome_e_logo_insieme() {
        let mut p = Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() };
        let at = first_page(&p);
        apply(&mut p, &at, Target::Key(0), &Change::Color(Some("#5865F2".into()))).unwrap();
        let action = Action::OpenApp { path: "shell:AppsFolder\\x".into(), name: "Spotify".into(), show_running: false };
        let change = Change::Assign {
            trigger: Gesture::Tap,
            action: action.clone(),
            title: Some("Spotify".into()),
            image: Some("a.png".into()),
        };
        assert_eq!(apply(&mut p, &at, Target::Key(0), &change), Ok(true));
        let key = p.pages[0].keys[0].as_ref().unwrap();
        assert_eq!((&key.action, key.title.as_str(), key.image.as_deref()), (&action, "Spotify", Some("a.png")));
        assert_eq!(key.color, None, "il vecchio colore non resta dietro il logo");
        // se una parte non è valida non cambia niente
        let before = p.clone();
        let bad = Change::Assign { trigger: Gesture::Tap, action: Action::Back, title: None, image: Some("../x".into()) };
        assert!(apply(&mut p, &at, Target::Key(0), &bad).is_err());
        assert_eq!(p, before);
    }

    #[test]
    fn un_azione_dal_catalogo_veste_il_controllo_in_un_colpo() {
        let mut p = Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() };
        let at = first_page(&p);
        let mute = |trigger| Change::Dressed { trigger, action: Action::Mute, icon: "speakerx".into(), color: "#5A2328".into() };
        assert_eq!(apply(&mut p, &at, Target::Key(2), &mute(Gesture::Tap)), Ok(true));
        let key = p.pages[0].keys[2].as_ref().unwrap();
        assert_eq!((&key.action, key.icon.as_deref(), key.color.as_deref()), (&Action::Mute, Some("speakerx"), Some("#5A2328")));
        assert_eq!(apply(&mut p, &at, Target::Button(0), &mute(Gesture::Tap)), Ok(true));
        let button = &p.buttons[0];
        assert_eq!((&button.press, button.icon.as_deref(), button.color.as_deref()), (&Action::Mute, Some("speakerx"), Some("#5A2328")));
        // se l'azione non va su quel controllo non cambia niente
        let before = p.clone();
        assert!(apply(&mut p, &at, Target::Knob(1), &mute(Gesture::Double)).is_err());
        assert_eq!(p, before);
    }

    #[test]
    fn la_prima_app_di_una_manopola_porta_nome_e_logo() {
        let mut p = Profile { id: "x".into(), pages: vec![Default::default()], ..Default::default() };
        let at = first_page(&p);
        let apps = vec![AppRef { name: "Spotify".into(), path: "shell:AppsFolder\\x".into() }];
        let change =
            Change::AppVolume { apps: apps.clone(), title: Some("Spotify".into()), image: Some("a.png".into()) };
        assert_eq!(apply(&mut p, &at, Target::Knob(1), &change), Ok(true));
        let knob = &p.knobs[1];
        assert_eq!(knob.rotate, Rotate::VolumeApp { apps });
        assert_eq!((knob.title.as_str(), knob.image.as_deref()), ("Spotify", Some("a.png")));
        let before = p.clone();
        let many = Change::AppVolume { apps: vec!["a".into(); 9], title: Some("a".into()), image: None };
        assert!(apply(&mut p, &at, Target::Knob(1), &many).is_err());
        assert_eq!(p, before);
    }

    #[test]
    fn sfondo_di_manopole_e_tasti_tondi() {
        let mut p = crate::example::library().profiles.remove(0);
        let at = first_page(&p);
        let color = |c: &str| Change::Color(Some(c.into()));
        for target in [Target::Knob(1), Target::Button(0)] {
            assert_eq!(apply(&mut p, &at, target, &color("#5865F2")), Ok(true));
            assert!(apply(&mut p, &at, target, &color("rosso")).is_err());
        }
        assert_eq!((p.knobs[1].color.as_deref(), p.buttons[0].color.as_deref()), (Some("#5865F2"), Some("#5865F2")));
        // solo in questa pagina
        apply(&mut p, &at, Target::Knob(1), &Change::Local(true)).unwrap();
        apply(&mut p, &at, Target::Knob(1), &color("#000000")).unwrap();
        assert_eq!(p.knobs[1].color.as_deref(), Some("#5865F2"));
        assert_eq!(p.pages[0].overrides.knobs[1].as_ref().unwrap().color.as_deref(), Some("#000000"));
        apply(&mut p, &at, Target::Button(0), &Change::Color(None)).unwrap();
        assert_eq!(p.buttons[0].color, None);
        apply(&mut p, &at, Target::Knob(1), &Change::Clear).unwrap();
        assert_eq!(p.pages[0].overrides.knobs[1].as_ref().unwrap().color, None);
    }

    #[test]
    fn manopola_diversa_solo_in_una_pagina() {
        let mut p = crate::example::library().profiles.remove(0);
        let at = first_page(&p);
        let common = p.knobs[0].clone();
        apply(&mut p, &at, Target::Knob(0), &Change::Local(true)).unwrap();
        apply(&mut p, &at, Target::Knob(0), &Change::Title("Qui".into())).unwrap();
        assert_eq!(p.knobs[0], common, "quella comune non cambia");
        assert_eq!(p.pages[0].overrides.knobs[0].as_ref().unwrap().title, "Qui");
        apply(&mut p, &at, Target::Knob(0), &Change::Local(false)).unwrap();
        assert!(p.pages[0].overrides.knobs[0].is_none());
        // senza versione locale si modifica quella comune
        apply(&mut p, &at, Target::Knob(0), &Change::Title("Tutti".into())).unwrap();
        assert_eq!(p.knobs[0].title, "Tutti");
    }

    #[test]
    fn si_importa_anche_un_flusso_con_attese() {
        let mut profile = crate::example::library().profiles.remove(0);
        let steps = vec![Action::PageNext, Action::Wait { ms: 3000 }];
        profile.pages[0].keys[0] = Some(Key { action: Action::Flow { steps }, ..Default::default() });
        assert!(import_profiles(&[], std::slice::from_ref(&profile)).is_ok());
        let steps = vec![Action::Wait { ms: MAX_WAIT + 1 }];
        profile.pages[0].keys[0] = Some(Key { action: Action::Flow { steps }, ..Default::default() });
        assert!(import_profiles(&[], &[profile]).is_err(), "un'attesa troppo lunga non passa");
    }

    #[test]
    fn a_key_dropped_on_a_folder_goes_to_its_first_free_place() {
        let key = |title: &str| Some(Key { title: title.into(), ..Default::default() });
        let back = Some(Key { action: Action::Back, ..Default::default() });
        let mut p = Profile { id: "x".into(), pages: vec![Page::default(), Page::default()], ..Default::default() };
        let mut videos = Folder { name: "Video".into(), ..Default::default() };
        videos.pages[0].keys[0] = back.clone();
        videos.pages[0].keys[2] = key("gia");
        p.folders.insert("video".into(), videos);
        p.folders.insert("altra".into(), Folder { name: "Altra".into(), ..Default::default() });
        p.pages[0].keys[0] = Some(Key { action: Action::OpenFolder { folder: "video".into() }, ..Default::default() });
        p.pages[0].keys[3] = key("film");
        p.pages[1].keys[5] = key("serie");
        let page = |n: usize| Location { profile: "x".into(), page: n, folder: None };

        // il primo posto libero: lo 0 è «Indietro», il 2 è occupato
        assert_eq!(put_in_folder(&mut p, &page(0), 3, "video"), Ok((0, 1)));
        assert!(p.pages[0].keys[3].is_none(), "dove stava resta vuoto");
        assert_eq!(p.folders["video"].pages[0].keys[1], key("film"));
        // da un'altra pagina, e tra cartelle
        assert_eq!(put_in_folder(&mut p, &page(1), 5, "video"), Ok((0, 3)));
        let inside = Location { profile: "x".into(), page: 0, folder: Some(FolderAt { id: "video".into(), page: 0 }) };
        assert_eq!(put_in_folder(&mut p, &inside, 3, "altra"), Ok((0, 0)));
        assert_eq!((p.folders["video"].pages[0].keys[3].is_none(), p.folders["altra"].pages[0].keys[0].clone()), (true, key("serie")));

        // niente giri: né cartelle, né «Indietro», né la stessa cartella, né posti vuoti
        assert!(put_in_folder(&mut p, &page(0), 0, "altra").is_err());
        assert!(put_in_folder(&mut p, &inside, 0, "altra").is_err());
        assert!(put_in_folder(&mut p, &inside, 1, "video").is_err());
        assert!(put_in_folder(&mut p, &page(0), 4, "video").is_err());
        assert!(put_in_folder(&mut p, &page(0), 9, "video").is_err());
        assert!(put_in_folder(&mut p, &page(0), 0, "non-esiste").is_err());

        // piena: il tasto va in una pagina nuova, dopo «Pagina precedente»; il successivo nella stessa
        let full = || FolderPage { keys: std::array::from_fn(|_| key("pieno")), ..Default::default() };
        p.folders.get_mut("altra").unwrap().pages = vec![full()];
        assert_eq!(room(&p.folders["altra"]), Room::NewPage);
        // quello che non può entrare non lascia una pagina vuota
        assert!(put_in_folder(&mut p, &page(0), 0, "altra").is_err());
        assert!(put_in_folder(&mut p, &page(0), 5, "altra").is_err());
        assert_eq!(p.folders["altra"].pages.len(), 1);
        p.pages[0].keys[4] = key("entra");
        p.pages[1].keys[0] = key("anche");
        assert_eq!(put_in_folder(&mut p, &page(0), 4, "altra"), Ok((1, 1)));
        assert_eq!(room(&p.folders["altra"]), Room::Free);
        assert_eq!(put_in_folder(&mut p, &page(1), 0, "altra"), Ok((1, 2)));
        assert_eq!((p.pages[0].keys[4].clone(), p.folders["altra"].pages.len()), (None, 2));
        let keys = &p.folders["altra"].pages[1].keys;
        assert_eq!((keys[0].as_ref().map(|k| k.action.clone()), keys[1].clone(), keys[2].clone()), (Some(Action::PagePrevious), key("entra"), key("anche")));

        // con tutte le pagine che può avere non prende altro, e il tasto non si perde
        p.folders.get_mut("altra").unwrap().pages = vec![full(); MAX_PAGES];
        p.pages[0].keys[4] = key("resta");
        assert_eq!(room(&p.folders["altra"]), Room::Full);
        assert!(put_in_folder(&mut p, &page(0), 4, "altra").is_err());
        assert_eq!((p.pages[0].keys[4].clone(), p.folders["altra"].pages.len()), (key("resta"), MAX_PAGES));
    }

    #[test]
    fn a_key_moves_to_another_page_without_touching_the_others() {
        let key = |title: &str| Some(Key { title: title.into(), ..Default::default() });
        let mut profile = crate::example::library().profiles.remove(0);
        profile.pages = vec![Page::default(), Page::default()];
        profile.pages[0].keys[1] = key("uno");
        profile.pages[0].keys[2] = key("due");
        profile.pages[1].keys[2] = key("occupato");
        let at = |page| Location { profile: profile.id.clone(), page, folder: None };
        let (first, second) = (at(0), at(1));

        // stesso posto se libero, altrimenti il primo libero
        assert_eq!(move_key(&mut profile, &first, 1, Some(1), None), Ok(1));
        assert_eq!(move_key(&mut profile, &first, 2, Some(1), None), Ok(1));
        let titles = |p: &Profile, page: usize| p.pages[page].keys.each_ref().map(|k| k.as_ref().map(|k| k.title.clone()).unwrap_or_default());
        assert_eq!(titles(&profile, 1), ["due", "uno", "occupato", "", "", ""]);
        assert_eq!(titles(&profile, 0), ["", "", "", "", "", ""]);

        // in una pagina nuova va al primo posto
        assert_eq!(move_key(&mut profile, &second, 2, None, None), Ok(2));
        assert_eq!(titles(&profile, 2), ["occupato", "", "", "", "", ""]);

        // una pagina piena non si tocca
        profile.pages[0].keys = std::array::from_fn(|_| key("pieno"));
        let before = profile.clone();
        assert_eq!(move_key(&mut profile, &second, 0, Some(0), None), Err("la pagina 1 è piena: fermati sulla miniatura per aprirla e scegli il tasto da scambiare".into()));
        assert!(move_key(&mut profile, &second, 0, Some(1), None).is_err());
        assert!(move_key(&mut profile, &second, 3, Some(2), None).is_err());
        assert!(move_key(&mut profile, &second, 0, Some(9), None).is_err());
        assert!(move_key(&mut profile, &second, 9, None, None).is_err());
        let inside = Location { folder: Some(FolderAt { id: "x".into(), page: 0 }), ..second.clone() };
        assert!(move_key(&mut profile, &inside, 0, None, None).is_err());
        assert!(move_key(&mut profile, &second, 0, Some(0), Some(6)).is_err());
        assert!(move_key(&mut profile, &second, 0, None, Some(1)).is_err());
        assert_eq!(profile, before);

        // con il posto scelto i due si scambiano, anche se la pagina è piena
        assert_eq!(move_key(&mut profile, &second, 0, Some(0), Some(4)), Ok(0));
        assert_eq!((titles(&profile, 0)[4].as_str(), titles(&profile, 1)[0].as_str()), ("due", "pieno"));
        // e su un posto libero è un semplice spostamento
        assert_eq!(move_key(&mut profile, &second, 0, Some(2), Some(5)), Ok(2));
        assert_eq!((titles(&profile, 2)[5].as_str(), titles(&profile, 1)[0].as_str()), ("pieno", ""));
    }

    /// Un profilo di due pagine con una cartella «f» che ne ha `count`; ogni tasto 2 porta il numero
    /// della sua pagina.
    fn with_folder(count: usize) -> Profile {
        let mut p = Profile { id: "x".into(), pages: vec![Page::default(), Page::default()], ..Default::default() };
        p.folders.insert("f".into(), Folder { name: "F".into(), pages: vec![folder_page(back_key()); count], ..Default::default() });
        for (i, page) in p.folders.get_mut("f").unwrap().pages.iter_mut().enumerate() {
            page.keys[1] = Some(Key { title: format!("{}", i + 1), ..Default::default() });
        }
        p
    }

    fn inside(page: usize) -> Location {
        Location { profile: "x".into(), page: 0, folder: Some(FolderAt { id: "f".into(), page }) }
    }

    /// I titoli dei tasti 2, pagina per pagina.
    fn numbers(p: &Profile) -> Vec<String> {
        p.folders["f"].pages.iter().map(|page| page.keys[1].as_ref().map(|k| k.title.clone()).unwrap_or_default()).collect()
    }

    #[test]
    fn the_pages_of_a_folder_leave_the_links_to_the_profile_pages_alone() {
        let goto = Action::PageGoto { page: 2 };
        let mut p = with_folder(3);
        p.buttons[0].press = goto.clone();
        p.folders.get_mut("f").unwrap().pages[2].keys[4] = Some(Key { action: goto.clone(), ..Default::default() });

        assert_eq!(move_page(&mut p, Some("f"), 0, 2), Ok(true));
        assert_eq!(numbers(&p), ["2", "3", "1"]);
        assert_eq!(move_page(&mut p, Some("f"), 1, 1), Ok(false));
        assert!(move_page(&mut p, Some("f"), 0, 3).is_err() && move_page(&mut p, Some("no"), 0, 1).is_err());
        assert_eq!(remove_page(&mut p, Some("f"), 0), Ok(()));
        assert_eq!(numbers(&p), ["3", "1"]);
        assert_eq!((&p.buttons[0].press, &p.folders["f"].pages[0].keys[4].as_ref().unwrap().action), (&goto, &goto));
        // quelle del profilo invece li spostano, anche nelle pagine di una cartella
        assert_eq!(move_page(&mut p, None, 1, 0), Ok(true));
        assert_eq!(p.folders["f"].pages[0].keys[4].as_ref().unwrap().action, Action::PageGoto { page: 1 });

        assert!(remove_page(&mut p, Some("f"), 5).is_err() && remove_page(&mut p, Some("no"), 0).is_err());
        assert_eq!(remove_page(&mut p, Some("f"), 1), Ok(()));
        assert!(remove_page(&mut p, Some("f"), 0).is_err(), "una cartella ha sempre una pagina");
        while add_page(&mut p, Some("f")).is_ok() {}
        assert_eq!((p.folders["f"].pages.len(), p.pages.len()), (MAX_PAGES, 2));
    }

    #[test]
    fn a_new_folder_page_starts_with_the_previous_page_key() {
        let mut p = with_folder(1);
        assert_eq!(add_page(&mut p, Some("f")), Ok(1));
        assert_eq!(p.folders["f"].pages[1].keys.iter().flatten().map(|k| &k.action).collect::<Vec<_>>(), [&Action::PagePrevious]);
        // un tasto portato sul «+» va accanto a «Pagina precedente», che resta al suo posto
        assert_eq!(move_key(&mut p, &inside(0), 1, None, None), Ok(2));
        assert_eq!(p.folders["f"].pages[2].keys[0], Some(previous_page_key()));
        assert_eq!(numbers(&p), ["", "", "1"]);
        assert_eq!(p.folders["f"].pages[0].keys[0], Some(back_key()));
    }

    #[test]
    fn keys_move_between_the_pages_of_a_folder() {
        let mut p = with_folder(2);
        let title = |p: &Profile, page: usize, key: usize| p.folders["f"].pages[page].keys[key].as_ref().map(|k| k.title.clone()).unwrap_or_default();
        // il posto 2 dell'altra pagina è occupato: va nel primo libero
        assert_eq!(move_key(&mut p, &inside(0), 1, Some(1), None), Ok(1));
        assert_eq!((title(&p, 0, 1), title(&p, 1, 1), title(&p, 1, 2)), (String::new(), "2".into(), "1".into()));
        // con il posto scelto si scambiano
        assert_eq!(move_key(&mut p, &inside(1), 2, Some(0), Some(0)), Ok(0));
        assert_eq!((title(&p, 0, 0), p.folders["f"].pages[1].keys[2].clone()), ("1".into(), Some(back_key())));
        assert!(move_key(&mut p, &inside(1), 1, Some(1), None).is_err() && move_key(&mut p, &inside(1), 1, Some(2), None).is_err());
        assert!(p.pages.iter().all(|page| *page == Page::default()), "le pagine del profilo non si toccano");
    }

    #[test]
    fn a_key_leaves_its_folder_for_a_page_of_the_profile_or_of_the_outer_folder() {
        let named = |title: &str| Some(Key { title: title.into(), ..Default::default() });
        let titles = |keys: &[Option<Key>; LCD_KEYS]| keys.iter().map(|k| k.as_ref().map_or(String::new(), |k| k.title.clone())).collect::<Vec<_>>();
        let opens = |id: &str| Some(Key { action: Action::OpenFolder { folder: id.into() }, ..Default::default() });
        let mut p = with_folder(2);
        p.pages[0].keys[0] = opens("f");
        p.pages[0].keys[1] = named("a");

        // senza scegliere il posto: il suo è occupato, va nel primo libero
        assert_eq!(take_out(&mut p, &inside(0), 1, None, Some(0), None), Ok(0));
        assert_eq!(titles(&p.pages[0].keys), ["", "a", "1", "", "", ""]);
        assert!(p.folders["f"].pages[0].keys[1].is_none());
        // scegliendolo si scambia con quello che c'è, ma non con una cartella
        assert!(take_out(&mut p, &inside(1), 1, None, Some(0), Some(0)).is_err());
        assert_eq!(take_out(&mut p, &inside(1), 1, None, Some(0), Some(1)), Ok(0));
        assert_eq!(titles(&p.pages[0].keys), ["", "2", "1", "", "", ""]);
        assert_eq!(numbers(&p), ["", "a"]);
        // in una pagina nuova del profilo
        let pages = p.pages.len();
        assert_eq!(take_out(&mut p, &inside(1), 1, None, None, None), Ok(pages));
        assert_eq!(titles(&p.pages[pages].keys)[0], "a");

        // quello che non può uscire resta dov'è
        let before = p.clone();
        assert!(take_out(&mut p, &inside(0), 0, None, Some(0), None).is_err(), "«Indietro» resta nella cartella");
        assert!(take_out(&mut p, &inside(0), 3, None, Some(0), None).is_err(), "un posto vuoto non ha niente da portare");
        assert!(take_out(&mut p, &inside(0), 0, Some("f"), Some(1), None).is_err());
        let outside = Location { profile: "x".into(), page: 0, folder: None };
        assert!(take_out(&mut p, &outside, 1, None, Some(1), None).is_err());
        assert!(take_out(&mut p, &inside(0), 1, None, Some(99), None).is_err());
        assert_eq!(p, before);

        // una pagina piena non ne prende altri, se non scambiandoli
        p.folders.get_mut("f").unwrap().pages[0].keys[1] = named("esce");
        p.pages[0].keys = std::array::from_fn(|_| named("pieno"));
        assert!(take_out(&mut p, &inside(0), 1, None, Some(0), None).is_err());
        assert_eq!(numbers(&p)[0], "esce");
        assert_eq!(take_out(&mut p, &inside(0), 1, None, Some(0), Some(5)), Ok(0));
        assert_eq!((numbers(&p)[0].as_str(), titles(&p.pages[0].keys)[5].as_str()), ("pieno", "esce"));

        // da una cartella dentro un'altra si torna in quella
        p.folders.insert("dentro".into(), Folder { name: "Dentro".into(), pages: vec![folder_page(back_key())], ..Default::default() });
        p.folders.get_mut("dentro").unwrap().pages[0].keys[3] = named("profondo");
        let deep = Location { profile: "x".into(), page: 0, folder: Some(FolderAt { id: "dentro".into(), page: 0 }) };
        assert_eq!(take_out(&mut p, &deep, 3, Some("f"), Some(1), None), Ok(1));
        assert_eq!(titles(&p.folders["f"].pages[1].keys)[3], "profondo");
    }

    #[test]
    fn edits_land_on_the_folder_page_on_screen() {
        let mut p = with_folder(2);
        assert_eq!(apply(&mut p, &inside(1), Target::Key(1), &Change::Title("Qui".into())), Ok(true));
        assert_eq!(numbers(&p), ["1", "Qui"]);
        assert_eq!(swap(&mut p, &inside(1), Target::Key(1), Target::Key(5)), Ok(true));
        assert_eq!(numbers(&p), ["1", ""]);
        assert_eq!(set_wall(&mut p, &inside(1), Some("emblem")), Ok(true));
        assert_eq!(p.folders["f"].pages.iter().map(|page| page.wall.as_deref()).collect::<Vec<_>>(), [None, Some("emblem")]);
        assert!(apply(&mut p, &inside(2), Target::Key(1), &Change::Clear).is_err() && set_wall(&mut p, &inside(2), None).is_err());
        // una manopola diversa vale in tutta la cartella
        assert_eq!(apply(&mut p, &inside(1), Target::Knob(0), &Change::Local(true)), Ok(true));
        assert!(p.folders["f"].overrides.knobs[0].is_some());

        // una cartella creata nella seconda pagina, poi tolta: il tasto che la apriva torna libero
        new_folder(&mut p, &inside(1), Target::Key(3), Gesture::Tap).unwrap();
        assert_eq!(p.folders["f"].pages[1].keys[3].as_ref().unwrap().title, "Cartella 1");
        assert_eq!(rename_folder(&mut p, "cartella-1", "Dentro"), Ok(true));
        assert_eq!(p.folders["f"].pages[1].keys[3].as_ref().unwrap().title, "Dentro");
        remove_folder(&mut p, "cartella-1").unwrap();
        assert!(p.folders["f"].pages[1].keys[3].is_none());
    }

    #[test]
    fn an_imported_folder_cannot_have_too_many_pages() {
        let named = |count| Profile { name: "X".into(), ..with_folder(count) };
        assert!(import_profiles(&[], &[named(MAX_PAGES)]).is_ok());
        assert!(import_profiles(&[], &[named(MAX_PAGES + 1)]).is_err());
        let mut odd = named(2);
        odd.folders.get_mut("f").unwrap().pages[1].keys[2] = Some(Key { action: Action::Media { key: "no".into() }, ..Default::default() });
        assert!(import_profiles(&[], &[odd]).is_err(), "anche le azioni della seconda pagina si controllano");
    }
}
