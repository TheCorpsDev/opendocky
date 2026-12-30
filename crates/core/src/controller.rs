//! La logica di funzionamento, senza dispositivo né orologio: riceve ingressi e tempo e dice
//! cosa fare. Così gesti, navigazione, luminosità e display spenti si provano con i test.

use crate::lang::{self, tr};
use crate::tf;
use std::collections::{HashMap, HashSet};

use crate::{
    plugins::{self, DiscordOp, Plugin},
    edit::{self, Change, Command, History, Location, Target},
    gesture::{Gesture, Press, Turn},
    input::Input,
    model::{Action, AppRef, MouseOp, Profile, Rotate, Screensaver, BUTTONS, KNOBS, LCD_KEYS},
    nav::{Effect, FolderAt, Nav},
    orbital::{self, Count},
    store::Library,
    timer,
};

/// Oltre questo il salvaschermo non aspetta.
const MAX_SCREENSAVER_MINUTES: u16 = 240;
const MIN_BRIGHTNESS: i16 = 10;

/// Dal valore scelto (0-100) a quello da mandare al dispositivo. L'occhio percepisce già quasi
/// piena una retroilluminazione all'80%: la curva distribuisce le differenze su tutta la scala.
pub fn device_brightness(percent: u8) -> u8 {
    if percent == 0 {
        return 0;
    }
    ((f32::from(percent.min(100)) / 100.0).powf(2.2) * 100.0).round().max(1.0) as u8
}
/// Tasti con display, tasti tondi e pressione delle manopole.
const SLOTS: usize = LCD_KEYS + BUTTONS + KNOBS;

#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Le sessioni di Claude in attesa sono state viste.
    ClaudeSeen,
    /// Ridisegnare i display (e la finestra).
    Redraw,
    /// Aggiornare solo la finestra: sui display non cambia niente.
    Refresh,
    /// Un timer in corso ha cambiato quello che mostra: si ridisegnano solo i suoi tasti.
    Timers,
    /// Impostare la luminosità del dispositivo (0 = display spenti).
    Brightness(u8),
    /// Salvare le impostazioni (profilo attivo o luminosità cambiati).
    SaveSettings,
    /// Salvare il profilo con questo id, appena modificato.
    SaveProfile(String),
    /// Il profilo non c'è più: via il file.
    DeleteProfile(String),
    /// Eseguire sul computer: app, siti, scorciatoie, tasti multimediali.
    Run(Action),
    /// Come `Run`, per tasti e testo: se davanti c'è OpenDocky vanno al programma usato prima, mai a lui.
    RunElsewhere(Action),
    /// Eseguire i passaggi di un flusso, in ordine.
    Flow { steps: Vec<Action> },
    /// Accendere o spegnere la presa Tapo con questo id.
    Tapo { plug: String, op: crate::tapo::TapoOp },
    /// Cambiare un volume o il muto.
    Audio(Audio),
    /// Un livello appena cambiato, da far vedere nella finestra.
    Level(Level),
    Log(String),
}

/// Una richiesta al mixer di Windows.
#[derive(Debug, Clone, PartialEq)]
pub struct Audio {
    /// Manopola da cui arriva, se arriva da una manopola.
    pub knob: Option<usize>,
    /// `None` = volume generale; altrimenti la prima app dell'elenco che sta usando l'audio.
    pub apps: Option<Vec<AppRef>>,
    pub change: AudioChange,
    /// Il volume di un'app mosso dal dispositivo: va mostrato il popup.
    pub popup: bool,
}

impl Audio {
    /// Di quanti punti cambierà il volume con questi scatti. Il generale passa dai tasti di
    /// Windows, che vanno di 2 in 2.
    pub fn points(&self) -> Option<i16> {
        let AudioChange::By(delta) = self.change else { return None };
        Some(match self.apps {
            None => delta.signum() * (delta.saturating_abs() / 2).max(1) * 2,
            Some(_) => delta,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AudioChange {
    /// Punti da aggiungere o togliere (uno scatto sul dispositivo).
    By(i16),
    /// Valore esatto (ghiera girata dalla finestra).
    To(u8),
    ToggleMute,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Level {
    pub knob: Option<usize>,
    pub name: String,
    pub percent: u8,
    pub muted: bool,
    /// Nessuna delle app richieste sta usando l'audio.
    pub missing: bool,
    /// Sotto questo valore non si scende.
    pub min: u8,
    /// Come in `Audio`.
    pub popup: bool,
}

/// Azioni catturate alla pressione: se nel frattempo cambia schermata, il gesto esegue comunque
/// quelle del controllo premuto.
#[derive(Debug, Default, Clone)]
struct Bound {
    name: String,
    tap: Action,
    hold: Option<Action>,
    double: Option<Action>,
    /// Per le manopole: così "Muto" agisce su quello che la manopola regola.
    knob: Option<usize>,
    apps: Option<Vec<AppRef>>,
    /// Per i tasti con il display: dove stanno, per sapere se l'interruttore è acceso.
    place: Option<String>,
}

impl Bound {
    /// L'app che questo controllo apre, con qualunque gesto: percorso e nome.
    fn app(&self) -> Option<(String, String)> {
        let gestures = [Some(&self.tap), self.double.as_ref(), self.hold.as_ref()];
        gestures.into_iter().flatten().flat_map(|action| match action {
            Action::Flow { steps } => steps.as_slice(),
            other => std::slice::from_ref(other),
        })
        .find_map(opens)
    }
}

/// Come si chiama un controllo negli eventi. Quello che sta tra «» la finestra lo mostra in grassetto.
fn subject(title: &str, kind: &str, alone: &str, number: usize) -> String {
    if title.trim().is_empty() {
        format!("«{alone} {number}»")
    } else {
        format!("«{title}» ({kind} {number})")
    }
}

/// L'app che l'azione apre: percorso e nome.
fn opens(action: &Action) -> Option<(String, String)> {
    match action {
        Action::OpenApp { path, name, .. } if !path.trim().is_empty() => Some((path.clone(), name.clone())),
        _ => None,
    }
}

pub struct Controller {
    pub library: Library,
    pub nav: Nav,
    /// Display spenti: il primo tocco li riaccende senza fare altro.
    pub dark: bool,
    toggled: HashSet<String>,
    /// I timer dei tasti, per posto come gli interruttori; durano finché il programma resta aperto.
    timers: HashMap<String, timer::Run>,
    /// Come stavano i timer all'ultimo disegno: serve a ridisegnare solo quando qualcosa cambia.
    timers_shown: HashMap<String, (timer::Look, String, String, String)>,
    /// L'ultimo istante visto da `input` o `tick`, per i timer.
    moment: u64,
    /// I display li ha spenti il blocco del PC: allo sblocco si riaccendono.
    slept: bool,
    /// Il PC è bloccato.
    pc_locked: bool,
    /// Se `dark`, a coprire i tasti è il salvaschermo (e non «Spegni i display» o il blocco del PC).
    saver: bool,
    /// L'ultima volta che il dispositivo o la finestra sono stati usati; `None`: adesso.
    touched: Option<u64>,
    /// Quello che si sta eseguendo viene dal dispositivo, non dalla finestra.
    by_hand: bool,
    pub history: History,
    presses: [Press; SLOTS],
    bound: [Bound; SLOTS],
    turns: [Turn; KNOBS],
    swallow: [bool; SLOTS],
    /// L'ultima lettura dell'app in primo piano (il suo profilo, se ne ha uno); `None` dopo una che non
    /// conta, così tornando all'app il profilo cambia di nuovo.
    front: Option<Option<String>>,
    /// Il profilo dell'app che si sta seguendo: lasciandola, riducendola o chiudendola si torna al
    /// profilo di sistema.
    following: Option<String>,
}

impl Controller {
    pub fn new(mut library: Library) -> Self {
        ensure_default(&mut library);
        lang::apply(&library.settings.language);
        let nav = Nav::new(&library);
        // all'avvio si può essere rimasti sul profilo di un'app che ora non è davanti
        let following = nav.current_profile(&library).filter(|p| p.app.is_some()).map(|p| p.id.clone());
        Self {
            library,
            nav,
            dark: false,
            slept: false,
            pc_locked: false,
            saver: false,
            touched: None,
            by_hand: false,
            toggled: HashSet::new(),
            timers: HashMap::new(),
            timers_shown: HashMap::new(),
            moment: 0,
            history: Default::default(),
            presses: Default::default(),
            bound: Default::default(),
            turns: Default::default(),
            swallow: [false; SLOTS],
            front: None,
            following,
        }
    }

    /// Stato da applicare a un dispositivo appena collegato.
    pub fn connected(&mut self) -> Vec<Out> {
        self.presses = Default::default();
        self.swallow = [false; SLOTS];
        self.dark = false;
        self.touched = None;
        vec![Out::Brightness(self.library.settings.brightness), Out::Redraw]
    }

    /// I file sono cambiati: tiene la posizione se esiste ancora.
    pub fn reload(&mut self, mut library: Library) -> Vec<Out> {
        ensure_default(&mut library);
        lang::apply(&library.settings.language);
        // la cronologia annullerebbe anche le modifiche fatte a mano nei file
        self.history.clear();
        self.library = library;
        self.nav.clamp(&self.library);
        self.dark = false;
        self.touched = None;
        vec![Out::Brightness(self.library.settings.brightness), Out::Redraw]
    }

    /// A che livello sono le manopole della schermata: la luminosità si sa già, i volumi vanno
    /// chiesti a Windows (`None` = volume generale).
    #[allow(clippy::type_complexity)]
    pub fn dials(&self) -> (Vec<Level>, Vec<(usize, Option<Vec<AppRef>>)>) {
        let (mut known, mut ask) = (Vec::new(), Vec::new());
        for index in 0..KNOBS {
            match self.nav.knob(&self.library, index).map(|k| &k.rotate) {
                Some(Rotate::Brightness) => known.push(self.brightness_level(index)),
                Some(Rotate::VolumeMaster) => ask.push((index, None)),
                Some(Rotate::VolumeApp { apps }) => ask.push((index, Some(apps.clone()))),
                Some(Rotate::None | Rotate::Actions { .. }) | None => {}
            }
        }
        (known, ask)
    }

    fn brightness_level(&self, knob: usize) -> Level {
        Level {
            knob: Some(knob),
            name: tr("Luminosità display", "Display brightness").into(),
            percent: self.library.settings.brightness,
            muted: false,
            missing: false,
            min: MIN_BRIGHTNESS as u8,
            popup: false,
        }
    }

    /// Un comando arrivato dalla finestra.
    pub fn command(&mut self, command: Command, now: u64) -> Vec<Out> {
        let mut out = Vec::new();
        self.moment = now;
        self.by_hand = false;
        self.touched = None;
        // chi usa la finestra chiude il salvaschermo; un clic sul dispositivo disegnato lo chiude e
        // basta, come un tocco su quello vero
        if self.resting().is_some() && !matches!(command, Command::Press { .. } | Command::Turn { .. } | Command::Dial { .. }) {
            self.wake(&mut out);
        }
        match command {
            Command::Edit { at, target, change } => self.edit(at, target, change, now, &mut out),
            Command::Undo => self.step_back(false, &mut out),
            Command::Redo => self.step_back(true, &mut out),
            Command::SetWall { at, wall } => self.set_wall(at, wall, &mut out),
            Command::SetScreenOffImage { image } => {
                if image.as_deref().is_some_and(|name| !edit::is_wall(name)) {
                    out.push(Out::Log(tr("Immagine non valida", "Invalid image").into()));
                } else {
                    self.library.settings.screen_off_image = image;
                    out.push(Out::SaveSettings);
                    self.wake_for_window(&mut out);
                    out.push(Out::Redraw);
                }
            }
            Command::SetPopupOverGames { on } => {
                self.library.settings.popup_over_games = on;
                out.push(Out::SaveSettings);
                out.push(Out::Refresh);
            }
            Command::SetActionsOpen { on } => {
                self.library.settings.actions_open = on;
                out.push(Out::SaveSettings);
                out.push(Out::Refresh);
            }
            Command::SetTourSeen { on } => {
                self.library.settings.tour_seen = on;
                out.push(Out::SaveSettings);
                out.push(Out::Refresh);
            }
            Command::SetCheckUpdates { on } => {
                self.library.settings.check_updates = on;
                out.push(Out::SaveSettings);
                out.push(Out::Refresh);
            }
            Command::SetLanguage { language } => {
                if matches!(language.as_str(), "" | "it" | "en") {
                    lang::apply(&language);
                    self.library.settings.language = language;
                    out.push(Out::SaveSettings);
                    out.push(Out::Redraw);
                }
            }
            Command::AddPage { profile, folder } => self.add_page(profile, folder, &mut out),
            Command::Swap { at, a, b } => self.swap(at, a, b, &mut out),
            Command::MoveKey { at, key, to, slot } => self.move_key(at, key, to, slot, &mut out),
            Command::TakeOut { at, key, folder, to, slot } => self.take_out(at, key, folder, to, slot, &mut out),
            Command::PutInFolder { at, key, folder } => self.put_in_folder(at, key, folder, &mut out),
            Command::MovePage { profile, folder, from, to } => self.move_page(profile, folder, from, to, &mut out),
            Command::RemovePage { profile, folder, page } => self.remove_page(profile, folder, page, &mut out),
            Command::NewFolder { at, target, trigger } => self.new_folder(at, target, trigger, &mut out),
            Command::RenameFolder { profile, folder, name } => self.rename_folder(profile, folder, name, now, &mut out),
            Command::RemoveFolder { profile, folder } => self.remove_folder(profile, folder, &mut out),
            Command::NewProfile { name } => self.new_profile(name, &mut out),
            Command::DuplicateProfile { profile } => self.duplicate_profile(profile, &mut out),
            Command::RenameProfile { profile, name } => self.rename_profile(profile, name, &mut out),
            Command::SetDefaultProfile { profile } => self.set_default_profile(profile, &mut out),
            Command::MoveProfile { profile, to } => self.move_profile(profile, to, &mut out),
            Command::SetProfileApp { profile, app, name } => self.set_profile_app(profile, app, name, &mut out),
            Command::SetProfileLook { profile, icon, image } => self.set_profile_look(profile, icon, image, &mut out),
            Command::RemoveProfile { profile } => self.remove_profile(profile, &mut out),
            Command::SetProfileAuto { profile, on } => self.set_profile_auto(profile, on, &mut out),
            Command::ImportProfiles { profiles, replace, default } => {
                let existing: &[Profile] = if replace { &[] } else { &self.library.profiles };
                match edit::import_profiles(existing, &profiles) {
                    Ok(added) if replace => {
                        let default = profiles.iter().position(|p| p.id == default).map(|i| added[i].id.clone());
                        self.replace_profiles(added, default.unwrap_or_default(), &mut out);
                    }
                    Ok(added) => {
                        for profile in added {
                            self.add_profile(profile, usize::MAX, &mut out);
                        }
                    }
                    Err(e) => out.push(Out::Log(tf!("Importazione non riuscita: {e}", "Import failed: {e}"))),
                }
            }
            Command::TryFlow { steps } => {
                match self.nav.current_profile(&self.library).map(|p| edit::check_steps(p, &steps)) {
                    Some(Ok(())) => {
                        self.execute(Action::Flow { steps }, &Bound::default(), &mut out);
                    }
                    Some(Err(e)) => out.push(Out::Log(tf!("Flusso non provato: {e}", "Flow not tried: {e}"))),
                    None => {}
                }
            }
            Command::SetScreensaver { screensaver, minutes } => {
                if matches!(&screensaver, Screensaver::Image { image } if !edit::is_wall(image)) {
                    out.push(Out::Log(tr("Immagine non valida", "Invalid image").into()));
                } else {
                    self.library.settings.screensaver = screensaver;
                    self.library.settings.screensaver_minutes = minutes.clamp(1, MAX_SCREENSAVER_MINUTES);
                    out.push(Out::SaveSettings);
                    out.push(Out::Refresh);
                }
            }
            Command::SetOrbital { url, key } => self.set_orbital(url, key, &mut out),
            Command::SetPlugin { plugin, on } => self.set_plugin(plugin, on, &mut out),
            Command::SetTapo { email, password } => self.set_tapo(email, password, &mut out),
            Command::SetTapoPlugs { plugs } => {
                self.library.settings.tapo_plugs = plugs;
                out.push(Out::SaveSettings);
                // i tasti mostrano il nome delle prese appena trovate
                out.push(Out::Redraw);
            }
            Command::SetDiscord { op, keys } => self.set_discord(op, keys, &mut out),
            Command::TryScreensaver => {
                if self.library.settings.screensaver != Screensaver::Never {
                    self.rest(&mut out);
                }
            }
            Command::SetSleepWhenLocked { on } => {
                self.library.settings.sleep_when_locked = on;
                out.push(Out::SaveSettings);
                out.push(Out::Refresh);
            }
            Command::Brightness { value } => self.set_brightness(value, &mut out),
            Command::Goto { profile, page, folders } => self.go(Nav { profile, page, folders }, &mut out),
            Command::Press { target } => self.press_from_window(target, &mut out),
            Command::Dial { knob, percent } => self.dial(knob, percent.min(100), &mut out),
            // uno scatto dalla finestra, per le rotazioni che non hanno un valore
            Command::Turn { knob, direction } => {
                if knob >= KNOBS || direction == 0 {
                } else if self.dark {
                    self.wake(&mut out);
                } else {
                    self.turn(knob, direction.signum(), now, &mut out);
                }
            }
        }
        // dopo un'app data o tolta (anche annullando) il profilo di sistema può non andare più bene
        if ensure_default(&mut self.library) {
            if !out.contains(&Out::SaveSettings) {
                out.push(Out::SaveSettings);
            }
            out.push(Out::Refresh);
        }
        out
    }

    /// Il PC è stato bloccato o sbloccato. Si riaccende solo quello che si è spento qui.
    pub fn locked(&mut self, locked: bool) -> Vec<Out> {
        let mut out = Vec::new();
        let pictured = self.dark_picture().is_some();
        self.pc_locked = locked;
        if !locked {
            // il conto alla rovescia del salvaschermo riparte da quando si torna
            self.touched = None;
            if std::mem::take(&mut self.slept) && self.dark {
                self.wake(&mut out);
            } else if self.dark && !pictured && self.dark_picture().is_some() {
                // era spento da prima del blocco: torna l'immagine
                out.push(Out::Brightness(self.library.settings.brightness));
                out.push(Out::Redraw);
            }
        } else if self.library.settings.sleep_when_locked && (!self.dark || self.saver) {
            self.dark = true;
            self.saver = false;
            self.slept = true;
            out.push(Out::Brightness(0));
            out.push(Out::Redraw);
            out.push(Out::Log(tr("«Display spenti»\tPC bloccato", "«Displays off»\tPC locked").into()));
        } else if pictured && self.dark_picture().is_none() {
            // a PC bloccato niente immagine
            out.push(Out::Brightness(0));
            out.push(Out::Redraw);
        }
        out
    }

    /// L'immagine da mostrare sui display spenti, se ce n'è una. A PC bloccato (con l'opzione
    /// attiva) restano neri.
    pub fn dark_picture(&self) -> Option<&str> {
        let blank = self.pc_locked && self.library.settings.sleep_when_locked;
        let picture = match self.resting() {
            Some(Screensaver::Image { image }) => Some(image.as_str()),
            Some(Screensaver::Clock) => None,
            _ => self.library.settings.screen_off_image.as_deref(),
        };
        picture.filter(|_| self.dark && !blank)
    }

    /// Il salvaschermo in vista, se c'è.
    pub fn resting(&self) -> Option<&Screensaver> {
        (self.dark && self.saver).then_some(&self.library.settings.screensaver)
    }

    /// Sui tasti c'è l'orologio del salvaschermo.
    pub fn clock_saver(&self) -> bool {
        self.resting() == Some(&Screensaver::Clock)
    }

    fn rest(&mut self, out: &mut Vec<Out>) {
        self.dark = true;
        self.saver = true;
        // l'orologio e le immagini si devono vedere: la luminosità resta
        if !self.clock_saver() && self.dark_picture().is_none() {
            out.push(Out::Brightness(0));
        }
        out.push(Out::Redraw);
        out.push(Out::Log(tr("«Salvaschermo»\tun tocco lo chiude", "«Screensaver»\ta tap closes it").into()));
    }

    fn set_profile_auto(&mut self, id: String, on: bool, out: &mut Vec<Out>) {
        let Some(profile) = self.library.profile(&id) else { return };
        if profile.auto_off != on {
            return;
        }
        let place = |_: &()| Location { profile: id.clone(), page: 0, folder: None };
        let set = |p: &mut Profile| {
            p.auto_off = !on;
            Ok(())
        };
        if self.change_profile(&id, set, place, out).is_some() {
            let what = if on { tr("attivo", "on") } else { tr("spento", "off") };
            let name = self.library.profile(&id).map_or("", |p| p.name.as_str());
            out.push(Out::Log(tf!("Cambio automatico {what} per «{name}»\tCtrl+Z per annullare", "Automatic switching {what} for «{name}»\tCtrl+Z to undo")));
            out.push(Out::Refresh);
        }
    }

    fn press_from_window(&mut self, target: Target, out: &mut Vec<Out>) {
        let slot = match target {
            Target::Key(i) if i < LCD_KEYS => i,
            Target::Button(i) if i < BUTTONS => LCD_KEYS + i,
            Target::Knob(i) if i < KNOBS => LCD_KEYS + BUTTONS + i,
            _ => return,
        };
        // come sul dispositivo: a display spenti il primo tocco li riaccende e basta, altrimenti
        // ripremendo "Spegni i display" si rispegnerebbero subito
        if self.dark {
            self.wake(out);
            return;
        }
        let bound = self.bind(slot);
        out.push(Out::Log(tf!("Clic su {}", "Click on {}", bound.name)));
        self.execute(bound.tap.clone(), &bound, out);
    }

    /// Gli indirizzi dei tasti di stato in vista, con l'intestazione cifrata (vuota se non c'è).
    pub fn servers_wanted(&self) -> Vec<(String, String)> {
        let mut wanted: Vec<(String, String)> = self
            .nav
            .keys(&self.library)
            .into_iter()
            .flatten()
            .filter_map(|key| match &key.action {
                Action::ServerStatus { url, auth } if !crate::web::blank(url) => Some((url.clone(), auth.clone())),
                _ => None,
            })
            .collect();
        wanted.sort();
        wanted.dedup();
        wanted
    }

    /// C'è in vista un tasto con lo stato del computer.
    pub fn shows_pc_status(&self) -> bool {
        self.nav.keys(&self.library).into_iter().flatten().any(|key| matches!(key.action, Action::PcStatus { .. }))
    }

    /// Le app dei tasti in vista che vogliono il puntino «aperta», come sono salvate nei tasti.
    pub fn apps_wanted(&self) -> Vec<String> {
        let mut wanted: Vec<String> = self
            .nav
            .keys(&self.library)
            .into_iter()
            .flatten()
            .filter_map(|key| match &key.action {
                Action::OpenApp { path, show_running: true, .. } if !path.trim().is_empty() => Some(path.clone()),
                _ => None,
            })
            .collect();
        wanted.sort();
        wanted.dedup();
        wanted
    }

    /// C'è in vista un tasto che mostra lo stato di Spotify.
    pub fn shows_spotify(&self) -> bool {
        self.plugin_on(Plugin::Spotify) && self.nav.keys(&self.library).into_iter().flatten().any(|key| matches!(key.action, Action::Spotify { op, .. } if op.shows_state()))
    }

    pub fn shows_claude(&self) -> bool {
        self.plugin_on(Plugin::Claude) && self.nav.keys(&self.library).into_iter().flatten().any(|key| key.action == Action::Claude)
    }

    /// Cosa devono contare i tasti di Orbital in vista.
    pub fn orbital_wanted(&self) -> Vec<Count> {
        let mut wanted = Vec::new();
        if !self.plugin_on(Plugin::Orbital) {
            return wanted;
        }
        for key in self.nav.keys(&self.library).into_iter().flatten() {
            if let Action::Orbital { show } = key.action
                && !wanted.contains(&show)
            {
                wanted.push(show);
            }
        }
        wanted
    }

    fn set_orbital(&mut self, url: String, key: Option<String>, out: &mut Vec<Out>) {
        let settings = &mut self.library.settings;
        if url.trim().is_empty() {
            settings.orbital_url.clear();
            settings.orbital_key.clear();
        } else {
            let url = match orbital::base_url(&url) {
                Ok(url) => url,
                Err(e) => return out.push(Out::Log(format!("Orbital: {e}"))),
            };
            // la chiave di un indirizzo non si manda a un altro
            if url != settings.orbital_url {
                settings.orbital_key.clear();
            }
            settings.orbital_url = url;
            if let Some(key) = key {
                settings.orbital_key = key;
            }
        }
        out.push(Out::SaveSettings);
        out.push(Out::Refresh);
    }

    fn set_tapo(&mut self, email: String, password: Option<String>, out: &mut Vec<Out>) {
        let settings = &mut self.library.settings;
        let email = email.trim().to_string();
        if email.is_empty() {
            settings.tapo_email.clear();
            settings.tapo_password.clear();
            settings.tapo_plugs.clear();
        } else {
            // la password di un account non si prova su un altro
            if email != settings.tapo_email {
                settings.tapo_password.clear();
            }
            settings.tapo_email = email;
            if let Some(password) = password {
                settings.tapo_password = password;
            }
        }
        out.push(Out::SaveSettings);
        out.push(Out::Redraw);
    }

    /// La presa ha un altro indirizzo da quello salvato.
    pub fn tapo_moved(&mut self, id: &str, ip: &str) -> Vec<Out> {
        match self.library.settings.tapo_plugs.iter_mut().find(|plug| plug.id == id && plug.ip != ip) {
            Some(plug) => {
                plug.ip = ip.to_string();
                vec![Out::SaveSettings]
            }
            None => Vec::new(),
        }
    }

    /// Le prese dei tasti in vista, da leggere; `true` = serve anche il consumo.
    pub fn tapo_wanted(&self) -> Vec<(String, bool)> {
        let mut wanted: Vec<(String, bool)> = Vec::new();
        if !self.plugin_on(Plugin::Tapo) {
            return wanted;
        }
        for key in self.nav.keys(&self.library).into_iter().flatten() {
            if let Action::Tapo { plug, watts, .. } = &key.action
                && !plug.is_empty()
            {
                match wanted.iter_mut().find(|(id, _)| id == plug) {
                    Some((_, power)) => *power |= *watts,
                    None => wanted.push((plug.clone(), *watts)),
                }
            }
        }
        wanted
    }

    fn plugin_on(&self, plugin: Plugin) -> bool {
        plugin.on(&self.library.settings.plugins_off)
    }

    fn set_plugin(&mut self, plugin: Plugin, on: bool, out: &mut Vec<Out>) {
        let off = &mut self.library.settings.plugins_off;
        let changed = if on { off.remove(plugin.id()) } else { off.insert(plugin.id().to_string()) };
        if !changed {
            return;
        }
        let what = if on { tr("acceso", "on") } else { tr("spento", "off") };
        out.push(Out::Log(format!("«{}» {what}", plugin.name())));
        out.push(Out::SaveSettings);
        out.push(Out::Redraw);
    }

    fn set_discord(&mut self, op: DiscordOp, keys: Vec<String>, out: &mut Vec<Out>) {
        match op {
            DiscordOp::Mute => self.library.settings.discord_mute = keys,
            DiscordOp::Deafen => self.library.settings.discord_deafen = keys,
            DiscordOp::Camera => self.library.settings.discord_camera = keys,
        }
        out.push(Out::SaveSettings);
        out.push(Out::Refresh);
    }

    /// La scorciatoia da premere per un'azione di Discord; senza, dice dove si sceglie.
    fn discord_keys(&self, op: DiscordOp, out: &mut Vec<Out>) -> Option<Action> {
        let (keys, what) = match op {
            DiscordOp::Mute => (&self.library.settings.discord_mute, tr("il muto", "mute")),
            DiscordOp::Deafen => (&self.library.settings.discord_deafen, tr("l'audio", "deafen")),
            DiscordOp::Camera => (&self.library.settings.discord_camera, tr("la webcam", "the webcam")),
        };
        if keys.is_empty() && !op.default_keys().is_empty() {
            return Some(Action::Hotkey { keys: op.default_keys().iter().map(|k| (*k).to_string()).collect() });
        }
        if keys.is_empty() {
            out.push(Out::Log(tf!("«Discord» non ha la scorciatoia per {what}\tsi sceglie in «Plugin»", "«Discord» has no shortcut for {what}\tpick it in «Plugins»")));
            return None;
        }
        Some(Action::Hotkey { keys: keys.clone() })
    }

    /// Se `action` è di un plugin spento lo dice e restituisce `true`.
    fn blocked(&self, action: &Action, out: &mut Vec<Out>) -> bool {
        let Some(plugin) = plugins::switched_off(action, &self.library.settings.plugins_off) else { return false };
        out.push(Out::Log(tf!("«{}» è spento\tsi accende in «Plugin»", "«{}» is off\tturn it on in «Plugins»", plugin.name())));
        true
    }

    fn set_brightness(&mut self, value: u8, out: &mut Vec<Out>) {
        let value = i16::from(value).clamp(MIN_BRIGHTNESS, 100) as u8;
        let was_dark = std::mem::take(&mut self.dark);
        self.library.settings.brightness = value;
        out.push(Out::Brightness(value));
        out.push(Out::SaveSettings);
        out.push(if was_dark { Out::Redraw } else { Out::Refresh });
    }

    fn edit(&mut self, at: Location, target: Target, change: Change, now: u64, out: &mut Vec<Out>) {
        let Some(profile) = self.library.profiles.iter_mut().find(|p| p.id == at.profile) else {
            out.push(Out::Log(tr("Modifica ignorata: il profilo non esiste più.", "Change ignored: the profile no longer exists.").into()));
            return;
        };
        let before = profile.clone();
        match edit::apply(profile, &at, target, &change) {
            Ok(false) => {}
            Ok(true) => {
                self.history.record(before, &at, target, &change, now);
                out.push(Out::SaveProfile(at.profile));
                self.wake_for_window(out);
                out.push(Out::Redraw);
            }
            Err(e) => out.push(Out::Log(tf!("Modifica ignorata: {e}", "Change ignored: {e}"))),
        }
    }

    /// Una pagina del profilo, o della sua cartella `folder`.
    fn sheet(&self, profile: &str, folder: Option<String>, page: usize) -> Location {
        Location { folder: folder.map(|id| FolderAt { id, page }), ..self.looking_at(profile) }.on_page(page)
    }

    /// Aggiunge una pagina e ci va: il dispositivo segue.
    fn add_page(&mut self, id: String, folder: Option<String>, out: &mut Vec<Out>) {
        let at = self.sheet(&id, folder.clone(), 0);
        let place = |page: &usize| at.clone().on_page(*page);
        let Some(page) = self.change_profile(&id, |p| edit::add_page(p, folder.as_deref()), place, out) else { return };
        out.push(Out::Log(tf!("«Pagina {}» aggiunta", "«Page {}» added", page + 1)));
        self.look_at(at.on_page(page), out);
    }

    fn swap(&mut self, at: Location, a: Target, b: Target, out: &mut Vec<Out>) {
        let place = |_: &bool| at.clone();
        let Some(true) = self.change_profile(&at.profile, |p| edit::swap(p, &at, a, b), place, out) else { return };
        let what = |t: Target| match t {
            Target::Key(i) => tf!("«Tasto {}»", "«Key {}»", i + 1),
            Target::Button(i) => tf!("«Tondo {}»", "«Round {}»", i + 1),
            Target::Knob(i) => tf!("«Manopola {}»", "«Knob {}»", i + 1),
        };
        out.push(Out::Log(tf!("Scambiati {} e {}\tCtrl+Z per annullare", "Swapped {} and {}\tCtrl+Z to undo", what(a), what(b))));
        self.wake_for_window(out);
        out.push(Out::Redraw);
    }

    /// Non cambia pagina: ci pensa la finestra. Annullando si torna dove si stava guardando: con un
    /// posto scelto è la pagina di arrivo, altrimenti quella di partenza.
    fn move_key(&mut self, at: Location, key: usize, to: Option<usize>, slot: Option<usize>, out: &mut Vec<Out>) {
        let place = |page: &usize| if slot.is_some() { at.clone().on_page(*page) } else { at.clone() };
        let Some(page) = self.change_profile(&at.profile, |p| edit::move_key(p, &at, key, to, slot), place, out) else { return };
        out.push(Out::Log(tf!("«Tasto {}» spostato nella pagina «{}»\tCtrl+Z per annullare", "«Key {}» moved to page «{}»\tCtrl+Z to undo", key + 1, page + 1)));
        self.wake_for_window(out);
        out.push(Out::Redraw);
    }

    fn take_out(&mut self, at: Location, key: usize, folder: Option<String>, to: Option<usize>, slot: Option<usize>, out: &mut Vec<Out>) {
        // scegliendo il posto si è già fuori: annullando si resta lì
        let place = |page: &usize| match slot {
            Some(_) => Location { folder: folder.clone().map(|id| FolderAt { id, page: 0 }), ..at.clone() }.on_page(*page),
            None => at.clone(),
        };
        let Some(page) = self.change_profile(&at.profile, |p| edit::take_out(p, &at, key, folder.as_deref(), to, slot), place, out) else { return };
        out.push(Out::Log(tf!("«Tasto {}» portato fuori dalla cartella, pagina «{}»\tCtrl+Z per annullare", "«Key {}» taken out of the folder, page «{}»\tCtrl+Z to undo", key + 1, page + 1)));
        self.wake_for_window(out);
        out.push(Out::Redraw);
    }

    fn put_in_folder(&mut self, at: Location, key: usize, folder: String, out: &mut Vec<Out>) {
        let place = |_: &(usize, usize)| at.clone();
        let Some((page, _)) = self.change_profile(&at.profile, |p| edit::put_in_folder(p, &at, key, &folder), place, out) else { return };
        out.push(Out::Log(tf!("«Tasto {}» messo nella cartella, pagina «{}»\tCtrl+Z per annullare", "«Key {}» put in the folder, page «{}»\tCtrl+Z to undo", key + 1, page + 1)));
        self.wake_for_window(out);
        out.push(Out::Redraw);
    }

    fn set_wall(&mut self, at: Location, wall: Option<String>, out: &mut Vec<Out>) {
        let place = |_: &bool| at.clone();
        let Some(true) = self.change_profile(&at.profile, |p| edit::set_wall(p, &at, wall.as_deref()), place, out) else { return };
        let what = if wall.is_some() { tr("messo", "set") } else { tr("tolto", "removed") };
        out.push(Out::Log(tf!("«Sfondo unico» {what}\tCtrl+Z per annullare", "«Single wallpaper» {what}\tCtrl+Z to undo")));
        self.wake_for_window(out);
        out.push(Out::Redraw);
    }

    fn move_page(&mut self, id: String, folder: Option<String>, from: usize, to: usize, out: &mut Vec<Out>) {
        let at = self.sheet(&id, folder.clone(), to);
        let Some(true) = self.change_profile(&id, |p| edit::move_page(p, folder.as_deref(), from, to), |_| at, out) else { return };
        out.push(Out::Log(tf!("«Pagina {}» spostata al posto «{}»\tCtrl+Z per annullare", "«Page {}» moved to position «{}»\tCtrl+Z to undo", from + 1, to + 1)));
        // si resta su quello che si guardava: la pagina spostata o quella che ha cambiato posto
        self.keep_looking(&id, folder.as_deref(), |page| edit::after_move(page, from, to), out);
    }

    fn remove_page(&mut self, id: String, folder: Option<String>, page: usize, out: &mut Vec<Out>) {
        let at = self.sheet(&id, folder.clone(), page);
        if self.change_profile(&id, |p| edit::remove_page(p, folder.as_deref(), page), |_| at, out).is_none() {
            return;
        }
        out.push(Out::Log(tf!("«Pagina {}» eliminata\tCtrl+Z per annullare", "«Page {}» deleted\tCtrl+Z to undo", page + 1)));
        // si resta sulla stessa pagina; se era quella tolta, su quella che ne prende il posto
        self.keep_looking(&id, folder.as_deref(), |shown| shown - usize::from(shown > page), out);
    }

    /// Le pagine del profilo `id`, o della sua cartella `folder`, hanno cambiato posto: `now` dice dove
    /// sta quella che si guardava.
    fn keep_looking(&mut self, id: &str, folder: Option<&str>, now: impl Fn(usize) -> usize, out: &mut Vec<Out>) {
        let mut nav = self.nav.clone();
        if nav.profile == id {
            match folder {
                Some(folder) => nav.folders.iter_mut().filter(|open| open.id == folder).for_each(|open| open.page = now(open.page)),
                None => nav.page = now(nav.page),
            }
        }
        self.go(nav, out);
    }

    /// Mette un profilo nuovo al posto `at` dell'elenco (oltre la fine: in fondo), segnando
    /// l'ordine per il ricaricamento, e ci va.
    fn add_profile(&mut self, profile: Profile, at: usize, out: &mut Vec<Out>) {
        let id = profile.id.clone();
        out.push(Out::Log(tf!("Profilo «{}» creato", "Profile «{}» created", profile.name)));
        let at = at.min(self.library.profiles.len());
        self.library.profiles.insert(at, profile);
        self.library.settings.profile_order = self.library.profiles.iter().map(|p| p.id.clone()).collect();
        out.push(Out::SaveProfile(id.clone()));
        out.push(Out::SaveSettings);
        self.go(Nav { profile: id, page: 0, folders: Vec::new() }, out);
    }

    /// Via tutti i profili, dentro quelli nuovi. Di ognuno di quelli tolti resta la copia di sicurezza.
    fn replace_profiles(&mut self, profiles: Vec<Profile>, default: String, out: &mut Vec<Out>) {
        if profiles.is_empty() {
            return;
        }
        for old in std::mem::replace(&mut self.library.profiles, profiles) {
            out.push(Out::DeleteProfile(old.id));
        }
        self.history.clear();
        self.toggled.clear();
        self.timers.clear();
        self.timers_shown.clear();
        self.front = None;
        self.following = None;
        let ids: Vec<String> = self.library.profiles.iter().map(|p| p.id.clone()).collect();
        let first = if ids.contains(&default) { default.clone() } else { ids[0].clone() };
        self.library.settings.profile_order = ids.clone();
        self.library.settings.default_profile = default;
        ensure_default(&mut self.library);
        out.extend(ids.into_iter().map(Out::SaveProfile));
        out.push(Out::SaveSettings);
        out.push(Out::Log(tf!("Profili sostituiti: ora sono «{}»\tcopia di sicurezza salvata", "Profiles replaced: now they are «{}»\tsafety copy saved", self.library.profiles.len())));
        self.go(Nav { profile: first, page: 0, folders: Vec::new() }, out);
    }

    fn new_profile(&mut self, name: String, out: &mut Vec<Out>) {
        let like = self.nav.current_profile(&self.library);
        match edit::new_profile(&self.library.profiles, like, &name) {
            Ok(profile) => self.add_profile(profile, usize::MAX, out),
            Err(e) => out.push(Out::Log(tf!("Profilo non creato: {e}", "Profile not created: {e}"))),
        }
    }

    fn duplicate_profile(&mut self, id: String, out: &mut Vec<Out>) {
        let Some(index) = self.library.profiles.iter().position(|p| p.id == id) else { return };
        match edit::duplicate_profile(&self.library.profiles, &self.library.profiles[index]) {
            // la copia sta sotto l'originale
            Ok(profile) => self.add_profile(profile, index + 1, out),
            Err(e) => out.push(Out::Log(tf!("Profilo non duplicato: {e}", "Profile not duplicated: {e}"))),
        }
    }

    fn rename_profile(&mut self, id: String, name: String, out: &mut Vec<Out>) {
        let place = |_: &()| self.looking_at(&id);
        let place = place(&());
        let rename = |p: &mut Profile| edit::clean_profile_name(&name).map(|n| p.name = n);
        if self.change_profile(&id, rename, |_| place.clone(), out).is_some() {
            out.push(Out::Refresh);
        }
    }

    fn set_profile_app(&mut self, id: String, app: Option<String>, name: Option<String>, out: &mut Vec<Out>) {
        let place = self.looking_at(&id);
        let set = |p: &mut Profile| edit::set_profile_app(p, app.as_deref(), name.as_deref());
        if self.change_profile(&id, set, |_| place.clone(), out).is_some() {
            out.push(Out::Refresh);
        }
    }

    fn set_profile_look(&mut self, id: String, icon: Option<String>, image: Option<String>, out: &mut Vec<Out>) {
        let place = self.looking_at(&id);
        let set = |p: &mut Profile| edit::set_profile_look(p, icon.as_deref(), image.as_deref());
        if self.change_profile(&id, set, |_| place.clone(), out).is_some() {
            out.push(Out::Refresh);
        }
    }

    fn remove_profile(&mut self, id: String, out: &mut Vec<Out>) {
        if self.library.profiles.len() <= 1 {
            out.push(Out::Log(tr("Profilo non eliminato: è l'unico.", "Profile not deleted: it is the only one.").into()));
            return;
        }
        let Some(at) = self.library.profiles.iter().position(|p| p.id == id) else { return };
        let removed = self.library.profiles.remove(at);
        self.history.forget(&id);
        out.push(Out::DeleteProfile(id.clone()));
        out.push(Out::Log(tf!("Profilo «{}» eliminato\tcopia di sicurezza salvata", "Profile «{}» deleted\tsafety copy saved", removed.name)));
        self.front = None;
        if self.nav.profile == id {
            let next = self.library.profiles.get(at.saturating_sub(1)).map(|p| p.id.clone()).unwrap_or_default();
            self.go(Nav { profile: next, page: 0, folders: Vec::new() }, out);
        } else {
            out.push(Out::Refresh);
        }
    }

    /// Le app che attivano un profilo, per chiedere a Windows quale è in primo piano.
    pub fn auto_profiles(&self) -> Vec<(String, AppRef)> {
        self.library
            .profiles
            .iter()
            .filter(|p| !p.auto_off)
            .filter_map(|p| {
                let path = p.app.clone()?;
                Some((p.id.clone(), AppRef { name: p.app_name.clone().unwrap_or_else(|| path.clone()), path }))
            })
            .collect()
    }

    /// Una lettura dell'app in primo piano. `None`: non conta (OpenDocky, il desktop, la barra);
    /// `Some(None)`: un'app senza profilo; `Some(Some(id))`: l'app del profilo `id`. Si agisce solo
    /// quando la lettura cambia: un profilo scelto a mano restando nella stessa app rimane.
    pub fn foreground(&mut self, reading: Option<Option<String>>) -> Vec<Out> {
        let mut out = Vec::new();
        // a display spenti non si cambia niente; si riprova al prossimo giro
        if self.dark {
            return out;
        }
        let Some(matched) = reading else {
            self.front = None;
            return out;
        };
        if self.front.as_ref() == Some(&matched) {
            return out;
        }
        self.front = Some(matched.clone());
        match matched {
            Some(id) => {
                let Some(name) = self.library.profile(&id).map(|p| p.name.clone()) else { return out };
                self.following = Some(id.clone());
                if self.nav.profile != id {
                    out.push(Out::Log(tf!("App in primo piano: profilo «{name}»", "App in front: profile «{name}»")));
                    self.go(Nav { profile: id, page: 0, folders: Vec::new() }, &mut out);
                }
            }
            None => {
                // un profilo senza app scelto a mano non viene tolto
                let on_app = self.nav.current_profile(&self.library).is_some_and(|p| p.app.is_some() && !p.auto_off);
                if self.following.take().is_some() && on_app {
                    self.go_default(tr("Lasciata l'app", "App left"), &mut out);
                }
            }
        }
        out
    }

    /// Quando davanti c'è qualcosa che non conta (OpenDocky, la barra): le app dei profili che hanno una
    /// finestra sullo schermo. Se quella seguita è stata ridotta a icona o chiusa si torna al profilo di
    /// sistema.
    pub fn on_screen(&mut self, shown: &[String]) -> Vec<Out> {
        let mut out = Vec::new();
        if self.dark || self.following.as_ref().is_none_or(|id| shown.contains(id)) {
            return out;
        }
        // un profilo scelto a mano nel frattempo resta
        if self.following.take().is_some_and(|id| id == self.nav.profile) {
            self.front = None;
            self.go_default(tr("App ridotta o chiusa", "App minimised or closed"), &mut out);
        }
        out
    }

    fn go_default(&mut self, why: &str, out: &mut Vec<Out>) {
        let id = self.library.settings.default_profile.clone();
        if id == self.nav.profile {
            return;
        }
        let Some(name) = self.library.profile(&id).map(|p| p.name.clone()) else { return };
        out.push(Out::Log(tf!("{why}: profilo di sistema «{name}»", "{why}: system profile «{name}»")));
        self.go(Nav { profile: id, page: 0, folders: Vec::new() }, out);
    }

    fn move_profile(&mut self, id: String, to: usize, out: &mut Vec<Out>) {
        let profiles = &mut self.library.profiles;
        let Some(from) = profiles.iter().position(|p| p.id == id) else { return };
        let to = to.min(profiles.len() - 1);
        if from == to {
            return;
        }
        let profile = profiles.remove(from);
        profiles.insert(to, profile);
        self.library.settings.profile_order = self.library.profiles.iter().map(|p| p.id.clone()).collect();
        out.push(Out::SaveSettings);
        out.push(Out::Refresh);
    }

    fn set_default_profile(&mut self, id: String, out: &mut Vec<Out>) {
        let Some(profile) = self.library.profile(&id) else { return };
        let name = profile.name.clone();
        // se si attivasse con un'app, lasciandola si resterebbe dove si è
        if profile.app.is_some() {
            out.push(Out::Log(tf!("«{name}» si attiva con un'app: non può essere il profilo di sistema", "«{name}» is activated by an app: it cannot be the system profile")));
            return;
        }
        if self.library.settings.default_profile == id {
            return;
        }
        self.library.settings.default_profile = id;
        out.push(Out::SaveSettings);
        out.push(Out::Log(tf!("«{name}» è il profilo di sistema", "«{name}» is the system profile")));
        out.push(Out::Refresh);
    }

    /// Un tasto ha appena aperto o richiamato l'app di un profilo: il suo profilo va rimesso, anche se
    /// l'app risultava già davanti.
    fn watch_again(&mut self, path: &str, name: &str) {
        let same = |p: &Profile| {
            p.app.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(path.trim()))
                || p.app_name.as_deref().is_some_and(|n| !name.is_empty() && n.eq_ignore_ascii_case(name))
        };
        if self.library.profiles.iter().any(same) {
            self.front = None;
        }
    }

    fn new_folder(&mut self, at: Location, target: Target, trigger: Gesture, out: &mut Vec<Out>) {
        let create = |p: &mut Profile| edit::new_folder(p, &at, target, trigger);
        let Some(name) = self.change_profile(&at.profile, create, |_| at.clone(), out) else { return };
        out.push(Out::Log(tf!("Cartella «{name}» creata", "Folder «{name}» created")));
        self.wake_for_window(out);
        out.push(Out::Redraw);
    }

    fn rename_folder(&mut self, id: String, folder: String, name: String, now: u64, out: &mut Vec<Out>) {
        let at = self.looking_at(&id);
        let Some(profile) = self.library.profiles.iter_mut().find(|p| p.id == id) else { return };
        let before = profile.clone();
        match edit::rename_folder(profile, &folder, &name) {
            Ok(false) => {}
            Ok(true) => {
                self.history.record_rename(before, &at, &folder, now);
                out.push(Out::SaveProfile(id));
                self.wake_for_window(out);
                out.push(Out::Redraw);
            }
            Err(e) => out.push(Out::Log(tf!("Modifica ignorata: {e}", "Change ignored: {e}"))),
        }
    }

    fn remove_folder(&mut self, id: String, folder: String, out: &mut Vec<Out>) {
        let mut at = self.looking_at(&id);
        if self.nav.profile == id {
            // annullando si torna dove si era, fuori dalla cartella tolta
            at.folder = self.nav.folders.iter().take_while(|open| open.id != folder).last().cloned();
        }
        let remove = |p: &mut Profile| edit::remove_folder(p, &folder);
        let Some(name) = self.change_profile(&id, remove, |_| at, out) else { return };
        out.push(Out::Log(tf!("Cartella «{name}» eliminata\tCtrl+Z per annullare", "Folder «{name}» deleted\tCtrl+Z to undo")));
        // se ci si era dentro, `clamp` riporta fuori
        self.go(self.nav.clone(), out);
    }

    /// Dove si sta guardando in un profilo.
    fn looking_at(&self, profile: &str) -> Location {
        let here = self.nav.profile == profile;
        Location {
            profile: profile.into(),
            page: if here { self.nav.page } else { 0 },
            folder: self.nav.folders.last().filter(|_| here).cloned(),
        }
    }

    /// Cambia un profilo, ricordando com'era. `place` dice dove guardare annullando.
    fn change_profile<T>(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Profile) -> Result<T, String>,
        place: impl FnOnce(&T) -> Location,
        out: &mut Vec<Out>,
    ) -> Option<T> {
        let Some(profile) = self.library.profiles.iter_mut().find(|p| p.id == id) else {
            out.push(Out::Log(tr("Modifica ignorata: il profilo non esiste più.", "Change ignored: the profile no longer exists.").into()));
            return None;
        };
        let before = profile.clone();
        match change(profile) {
            Ok(done) => {
                self.history.push(before, place(&done));
                out.push(Out::SaveProfile(id.into()));
                Some(done)
            }
            Err(e) => {
                out.push(Out::Log(tf!("Modifica ignorata: {e}", "Change ignored: {e}")));
                None
            }
        }
    }

    fn step_back(&mut self, redo: bool, out: &mut Vec<Out>) {
        let Some(at) = self.history.step(&mut self.library.profiles, redo) else { return };
        out.push(Out::SaveProfile(at.profile.clone()));
        out.push(Out::Log(if redo { tr("Ripristinato", "Redone") } else { tr("Annullato", "Undone") }.into()));
        // porta davanti agli occhi quello che è cambiato
        self.look_at(at, out);
    }

    /// Va in un posto; se è nella cartella già aperta, resta anche la strada fatta per arrivarci.
    fn look_at(&mut self, at: Location, out: &mut Vec<Out>) {
        let mut folders = Vec::new();
        if let Some(open) = at.folder {
            if at.profile == self.nav.profile && self.nav.folders.last().is_some_and(|last| last.id == open.id) {
                folders.clone_from(&self.nav.folders);
                folders.pop();
            }
            folders.push(open);
        }
        self.go(Nav { profile: at.profile, page: at.page, folders }, out);
    }

    fn go(&mut self, mut nav: Nav, out: &mut Vec<Out>) {
        nav.clamp(&self.library);
        if nav.profile != self.library.settings.active_profile {
            self.library.settings.active_profile = nav.profile.clone();
            out.push(Out::SaveSettings);
        }
        self.nav = nav;
        self.wake_for_window(out);
        out.push(Out::Redraw);
    }

    fn wake_for_window(&mut self, out: &mut Vec<Out>) {
        if self.dark {
            self.dark = false;
            out.push(Out::Brightness(self.library.settings.brightness));
        }
    }

    pub fn input(&mut self, input: Input, now: u64) -> Vec<Out> {
        let mut out = Vec::new();
        self.moment = now;
        self.by_hand = true;
        self.touched = None;
        let (slot, pressed) = match input {
            Input::Key { index, pressed } => (index, pressed),
            Input::Button { index, pressed } => (LCD_KEYS + index, pressed),
            Input::KnobPress { index, pressed } => (LCD_KEYS + BUTTONS + index, pressed),
            Input::KnobTurn { index, direction } => {
                if self.dark {
                    self.wake(&mut out);
                } else {
                    self.turn(index, direction, now, &mut out);
                }
                return out;
            }
        };
        if pressed {
            if self.dark {
                self.swallow[slot] = true;
                self.wake(&mut out);
                return out;
            }
            self.bound[slot] = self.bind(slot);
            let (hold, double) = (self.bound[slot].hold.is_some(), self.bound[slot].double.is_some());
            if let Some(gesture) = self.presses[slot].down(now, hold, double) {
                self.gesture(slot, gesture, &mut out);
            }
        } else if !std::mem::take(&mut self.swallow[slot])
            && let Some(gesture) = self.presses[slot].up(now) {
                self.gesture(slot, gesture, &mut out);
            }
        out
    }

    /// Da chiamare spesso: fa scattare pressioni lunghe e tocchi in attesa.
    pub fn tick(&mut self, now: u64) -> Vec<Out> {
        let mut out = Vec::new();
        self.moment = now;
        self.tick_timers(now, &mut out);
        for slot in 0..SLOTS {
            if let Some(gesture) = self.presses[slot].poll(now) {
                self.gesture(slot, gesture, &mut out);
            }
        }
        let since = *self.touched.get_or_insert(now);
        let after = u64::from(self.library.settings.screensaver_minutes) * 60_000;
        if !self.dark && self.library.settings.screensaver != Screensaver::Never && now.saturating_sub(since) >= after {
            self.rest(&mut out);
        }
        out
    }

    /// L'impostazione del timer del tasto in questo posto, e il suono di fine: `None` se il tasto non c'è
    /// più o non è più un timer.
    fn timer_at(&self, place: &str) -> Option<(timer::Spec, String)> {
        let (rest, key) = place.rsplit_once('/')?;
        let (rest, page) = rest.rsplit_once('/')?;
        let (profile, folder) = rest.split_once('/')?;
        let profile = self.library.profile(profile)?;
        let page = page.parse::<usize>().ok()?;
        let keys = match folder {
            "" => &profile.pages.get(page)?.keys,
            id => &profile.folders.get(id)?.pages.get(page)?.keys,
        };
        let action = &keys.get(key.parse::<usize>().ok()?)?.as_ref()?.action;
        let (spec, _) = timer::of(action)?;
        let Action::Timer { sound, .. } = action else { return None };
        Some((spec, sound.clone()))
    }

    /// Fa avanzare i timer: quelli scaduti suonano e il tasto si ridisegna quando cambia quello che mostra.
    fn tick_timers(&mut self, now: u64, out: &mut Vec<Out>) {
        if self.timers.is_empty() && self.timers_shown.is_empty() {
            return;
        }
        let mut shown = HashMap::new();
        for place in self.timers.keys().cloned().collect::<Vec<_>>() {
            // il tasto è stato tolto o cambiato: il suo timer non ha più senso
            let Some((spec, sound)) = self.timer_at(&place) else {
                self.timers.remove(&place);
                continue;
            };
            let Some(run) = self.timers.get_mut(&place) else { continue };
            if run.tick(spec, now) {
                out.push(Out::Log(tr("Timer scaduto", "Timer finished").into()));
                if !sound.is_empty() {
                    out.push(Out::Run(Action::PlaySound { file: sound, volume: 100, output: String::new(), repeat: false, stop_again: false }));
                }
            }
            if run.is_idle() {
                self.timers.remove(&place);
            } else {
                let face = run.face(spec, now);
                shown.insert(place, (face.look, face.time, face.top, face.next));
            }
        }
        if shown != self.timers_shown {
            self.timers_shown = shown;
            out.push(Out::Timers);
        }
    }

    /// Come stanno i timer dei tasti della schermata.
    pub fn timers(&self) -> [Option<timer::Face>; LCD_KEYS] {
        let keys = self.nav.keys(&self.library);
        std::array::from_fn(|slot| {
            let (spec, _) = timer::of(&keys[slot]?.action)?;
            let run = self.timers.get(&self.place_of(slot)).copied().unwrap_or_default();
            Some(run.face(spec, self.moment))
        })
    }

    /// Una pressione su un timer.
    fn press_timer(&mut self, op: timer::Op, spec: timer::Spec, from: &Bound, out: &mut Vec<Out>) {
        let Some(place) = from.place.clone() else {
            out.push(Out::Log(tr("Il timer sta solo sui tasti con il display", "A timer only lives on the keys with a display").into()));
            return;
        };
        let now = self.moment;
        match op {
            timer::Op::Toggle => self.timers.entry(place).or_default().press(spec, now),
            timer::Op::Reset => {
                self.timers.remove(&place);
            }
        }
        out.push(Out::Redraw);
    }

    fn dial(&mut self, index: usize, percent: u8, out: &mut Vec<Out>) {
        if index >= KNOBS {
            return;
        }
        if self.dark {
            self.wake(out);
            return;
        }
        let Some(rotate) = self.nav.knob(&self.library, index).map(|k| k.rotate.clone()) else { return };
        let apps = match rotate {
            Rotate::None | Rotate::Actions { .. } => return,
            Rotate::Brightness => return self.set_brightness(percent, out),
            Rotate::VolumeMaster => None,
            Rotate::VolumeApp { apps } => Some(apps),
        };
        out.push(Out::Audio(Audio { knob: Some(index), apps, change: AudioChange::To(percent), popup: false }));
    }

    fn wake(&mut self, out: &mut Vec<Out>) {
        self.dark = false;
        self.slept = false;
        out.push(Out::Brightness(self.library.settings.brightness));
        out.push(Out::Redraw);
        out.push(Out::Log(tr("«Display riaccesi»", "«Displays on again»").into()));
    }

    fn bind(&self, slot: usize) -> Bound {
        if slot < LCD_KEYS {
            match self.nav.keys(&self.library)[slot] {
                Some(k) => Bound {
                    name: subject(&k.title, tr("tasto", "key"), tr("Tasto", "Key"), slot + 1),
                    tap: k.action.clone(),
                    hold: k.hold.clone(),
                    double: k.double.clone(),
                    place: Some(self.place_of(slot)),
                    ..Default::default()
                },
                None => Bound { name: tf!("«Tasto {}» (libero)", "«Key {}» (free)", slot + 1), ..Default::default() },
            }
        } else if slot < LCD_KEYS + BUTTONS {
            let index = slot - LCD_KEYS;
            match self.nav.button(&self.library, index) {
                Some(b) => Bound {
                    name: subject(&b.title, tr("tondo", "round"), tr("Tondo", "Round"), index + 1),
                    tap: b.press.clone(),
                    hold: b.hold.clone(),
                    double: b.double.clone(),
                    ..Default::default()
                },
                None => Bound { name: subject("", tr("tondo", "round"), tr("Tondo", "Round"), index + 1), ..Default::default() },
            }
        } else {
            let index = slot - LCD_KEYS - BUTTONS;
            match self.nav.knob(&self.library, index) {
                Some(k) => Bound {
                    name: subject(&k.title, tr("manopola", "knob"), tr("Manopola", "Knob"), index + 1),
                    tap: k.press.clone(),
                    hold: k.hold.clone(),
                    double: None,
                    knob: Some(index),
                    apps: match &k.rotate {
                        Rotate::VolumeApp { apps } => Some(apps.clone()),
                        _ => None,
                    },
                    place: None,
                },
                None => Bound { name: subject("", tr("manopola", "knob"), tr("Manopola", "Knob"), index + 1), ..Default::default() },
            }
        }
    }

    fn gesture(&mut self, slot: usize, gesture: Gesture, out: &mut Vec<Out>) {
        let bound = self.bound[slot].clone();
        let (label, action) = match gesture {
            Gesture::Tap => (tr("Tocco", "Tap"), Some(bound.tap.clone())),
            Gesture::Hold => (tr("Pressione lunga", "Long press"), bound.hold.clone()),
            Gesture::Double => (tr("Doppio tocco", "Double tap"), bound.double.clone()),
        };
        out.push(Out::Log(tf!("{label} su {}", "{label} on {}", bound.name)));
        if let Some(action) = action {
            self.execute(action, &bound, out);
        }
    }

    fn turn(&mut self, index: usize, direction: i8, now: u64, out: &mut Vec<Out>) {
        let Some(knob) = self.nav.knob(&self.library, index).cloned() else { return };
        let speed = self.turns[index].multiplier(now, direction);
        let speed = if knob.acceleration { speed } else { 1 };
        let delta = i16::from(direction) * i16::from(speed) * i16::from(knob.step);
        match knob.rotate {
            Rotate::None => {}
            Rotate::Brightness => {
                self.change_brightness(delta, out);
                out.push(Out::Level(self.brightness_level(index)));
            }
            Rotate::VolumeMaster => {
                out.push(Out::Audio(Audio { knob: Some(index), apps: None, change: AudioChange::By(delta), popup: false }))
            }
            Rotate::VolumeApp { apps } => {
                let popup = self.by_hand && knob.popup;
                out.push(Out::Audio(Audio { knob: Some(index), apps: Some(apps), change: AudioChange::By(delta), popup }))
            }
            Rotate::Actions { left, right } => {
                let mut action = if direction < 0 { *left } else { *right };
                // girando veloce si scorre di più; il resto vale uno a scatto
                if let Action::Mouse { op: MouseOp::WheelUp | MouseOp::WheelDown, amount, .. } = &mut action {
                    *amount = amount.saturating_mul(i32::from(speed)).min(100);
                }
                if action != Action::None {
                    self.execute(action, &Bound::default(), out);
                }
            }
        }
    }

    fn change_brightness(&mut self, delta: i16, out: &mut Vec<Out>) {
        let value = (i16::from(self.library.settings.brightness) + delta).clamp(MIN_BRIGHTNESS, 100) as u8;
        self.library.settings.brightness = value;
        out.push(Out::Brightness(value));
        out.push(Out::SaveSettings);
        // le immagini dei tasti non cambiano: rimandarle a ogni scatto bloccherebbe la manopola
        out.push(Out::Refresh);
        out.push(Out::Log(tf!("Luminosità «{value}%»", "Brightness «{value}%»")));
    }

    /// Il nome di un tasto nella schermata di adesso (profilo/cartella/pagina/tasto, senza cartella nelle
    /// pagine del profilo): gli interruttori accesi si ricordano così, finché il programma resta aperto.
    fn place_of(&self, key: usize) -> String {
        let (folder, page) = self.nav.folders.last().map_or(("", self.nav.page), |open| (open.id.as_str(), open.page));
        format!("{}/{folder}/{page}/{key}", self.nav.profile)
    }

    /// Quali tasti della schermata sono interruttori accesi.
    pub fn lit(&self) -> [bool; LCD_KEYS] {
        std::array::from_fn(|key| self.toggled.contains(&self.place_of(key)))
    }

    /// Un passaggio di un flusso che riguarda OpenDocky (pagine, profili, luminosità).
    pub fn step(&mut self, action: Action) -> Vec<Out> {
        let mut out = Vec::new();
        self.execute(action, &Bound::default(), &mut out);
        out
    }

    fn execute(&mut self, action: Action, from: &Bound, out: &mut Vec<Out>) {
        if self.blocked(&action, out) {
            return;
        }
        if let Action::Flow { mut steps } = action {
            // i passaggi partono fuori da qui: si tolgono quelli dei plugin spenti e quelli di Discord
            // diventano la loro scorciatoia
            steps = steps
                .into_iter()
                .filter_map(|step| match step {
                    _ if self.blocked(&step, out) => None,
                    Action::Discord { op } => self.discord_keys(op, out),
                    step => Some(step),
                })
                .collect();
            // «la finestra dell'app» in un flusso è quella che il flusso apre
            for (path, name) in steps.iter().filter_map(opens) {
                self.watch_again(&path, &name);
            }
            let opened = steps.iter().find_map(opens).or_else(|| from.app());
            for step in &mut steps {
                if let (Action::Window { path, name, front: false, .. }, Some(app)) = (step, &opened)
                    && path.is_empty() {
                        (*path, *name) = app.clone();
                    }
            }
            out.push(Out::Flow { steps });
            return;
        }
        if let Action::Toggle { turn_on, turn_off, .. } = action {
            let Some(place) = from.place.clone() else { return };
            let was_on = self.toggled.contains(&place);
            let side = *if was_on { turn_off } else { turn_on };
            // quello che non parte non cambia lo stato dell'interruttore
            if self.blocked(&side, out) || matches!(side, Action::Discord { op } if self.discord_keys(op, out).is_none()) {
                return;
            }
            if was_on {
                self.toggled.remove(&place);
            } else {
                self.toggled.insert(place);
            }
            self.execute(side, from, out);
            out.push(Out::Redraw);
            return;
        }
        if let Some((spec, op)) = timer::of(&action) {
            self.press_timer(op, spec, from, out);
            return;
        }
        match self.nav.apply(&self.library, &action) {
            Effect::Nothing => {}
            Effect::Redraw => out.push(Out::Redraw),
            Effect::ProfileChanged(id) => {
                self.library.settings.active_profile = id;
                out.push(Out::SaveSettings);
                out.push(Out::Redraw);
            }
            Effect::BrightnessBy(change) => self.change_brightness(i16::from(change), out),
            Effect::BrightnessTo(value) => {
                self.change_brightness(i16::from(value) - i16::from(self.library.settings.brightness), out)
            }
            Effect::ScreenOff => {
                self.dark = true;
                self.saver = false;
                // l'immagine si deve vedere: la luminosità resta
                if self.dark_picture().is_none() {
                    out.push(Out::Brightness(0));
                }
                out.push(Out::Redraw);
                out.push(Out::Log(tr("«Display spenti»\tun tocco li riaccende", "«Displays off»\ta tap turns them on").into()));
            }
            Effect::External(action) => match action {
                // la finestra è quella dell'app che il controllo apre; senza, quella in primo piano
                Action::Window { op, path, front: false, .. } if path.is_empty() => match from.app() {
                    Some((path, name)) => out.push(Out::Run(Action::Window { op, path, name, front: false })),
                    None => out.push(Out::Log(
                        tr("Questo controllo non apre un'app: scegli per lui una voce di «Finestra in primo piano»", "This control does not open an app: pick an entry of «Foreground window» for it").into(),
                    )),
                },
                Action::OpenApp { ref path, ref name, .. } => {
                    self.watch_again(path, name);
                    out.push(Out::Run(action))
                }
                Action::Hotkey { .. } | Action::Text { .. } | Action::Password { .. } => out.push(Out::RunElsewhere(action)),
                Action::OpenUrl { .. }
                | Action::Window { .. }
                | Action::Mouse { .. }
                | Action::PlaySound { .. }
                | Action::StopSounds
                | Action::SwitchAudioOutput { .. }
                | Action::Microphone
                | Action::PcStatus { .. }
                | Action::WebRequest { .. }
                | Action::NowPlaying { .. }
                | Action::OpenMixer
                | Action::OpenTaskManager
                | Action::OpenSettings { .. }
                | Action::Spotify { .. }
                | Action::Media { .. } => {
                    out.push(Out::Run(action))
                }
                Action::Claude => out.push(Out::ClaudeSeen),
                Action::Tapo { op, ref plug, .. } => {
                    let settings = &self.library.settings;
                    if settings.tapo_email.is_empty() || settings.tapo_password.is_empty() {
                        out.push(Out::Log(tr("Tapo non è collegato: si fa in «Plugin»", "Tapo is not connected: do it in «Plugins»").into()));
                    } else if !settings.tapo_plugs.iter().any(|known| known.id == *plug) {
                        out.push(Out::Log(tr("Tapo: la presa di questo tasto non è tra quelle trovate", "Tapo: the plug of this key is not among those found").into()));
                    } else {
                        out.push(Out::Tapo { plug: plug.clone(), op });
                    }
                }
                Action::Discord { op } => {
                    if let Some(keys) = self.discord_keys(op, out) {
                        out.push(Out::RunElsewhere(keys));
                    }
                }
                Action::Orbital { show } => match self.library.settings.orbital_url.as_str() {
                    "" => out.push(Out::Log(tr("Orbital non è collegato: si fa in «Plugin»", "Orbital is not connected: do it in «Plugins»").into())),
                    base => out.push(Out::Run(Action::OpenUrl { url: format!("{base}{}", show.page()), new_window: false })),
                },
                Action::Mute => {
                    let change = AudioChange::ToggleMute;
                    // il generale ha già il popup di Windows
                    let wanted = from.knob.and_then(|i| self.nav.knob(&self.library, i)).is_some_and(|k| k.popup);
                    let popup = self.by_hand && from.apps.is_some() && wanted;
                    out.push(Out::Audio(Audio { knob: from.knob, apps: from.apps.clone(), change, popup }))
                }
                other => out.push(Out::Log(tf!("Azione non ancora disponibile: {other:?}", "Action not available yet: {other:?}"))),
            },
        }
    }
}

/// Il profilo di sistema è uno senza app: se quello scelto non c'è più o ne ha presa una, il primo senza.
/// Se tutti ne hanno una, non c'è. `true` se è cambiato.
fn ensure_default(library: &mut Library) -> bool {
    if library.profile(&library.settings.default_profile).is_some_and(|p| p.app.is_none()) {
        return false;
    }
    let id = library.profiles.iter().find(|p| p.app.is_none()).map(|p| p.id.clone()).unwrap_or_default();
    let changed = id != library.settings.default_profile;
    library.settings.default_profile = id;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(c: &mut Controller, index: usize, now: u64) -> Vec<Out> {
        let mut out = c.input(Input::Key { index, pressed: true }, now);
        out.extend(c.input(Input::Key { index, pressed: false }, now + 80));
        out
    }

    #[test]
    fn a_tapo_key_switches_only_a_found_plug_of_a_connected_account() {
        use crate::tapo::{Plug, TapoOp};
        let plug = Plug { id: "AA".into(), name: "Lampada".into(), model: "P115(EU)".into(), ip: "192.168.1.2".into() };
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        c.command(Command::Edit { at, target: Target::Key(1), change: Change::Action { trigger: Gesture::Tap, action: Action::Tapo { op: TapoOp::Off, plug: "AA".into(), name: "Lampada".into(), watts: true } } }, 0);
        assert_eq!(c.tapo_wanted(), vec![("AA".to_string(), true)]);
        let switched = |out: Vec<Out>| out.iter().any(|o| matches!(o, Out::Tapo { .. }));
        assert!(!switched(press(&mut c, 1, 1000)), "senza account");

        c.command(Command::SetTapo { email: " io@esempio.it ".into(), password: Some("cifrata".into()) }, 0);
        assert!(!switched(press(&mut c, 1, 2000)), "presa non trovata");
        c.command(Command::SetTapoPlugs { plugs: vec![plug] }, 0);
        assert!(press(&mut c, 1, 3000).contains(&Out::Tapo { plug: "AA".into(), op: TapoOp::Off }));
        assert_eq!(c.tapo_moved("AA", "192.168.1.9"), vec![Out::SaveSettings]);
        assert!(c.tapo_moved("AA", "192.168.1.9").is_empty());

        // la password di un account non passa a un altro, e senza email si scollega tutto
        c.command(Command::SetTapo { email: "altro@esempio.it".into(), password: None }, 0);
        assert!(c.library.settings.tapo_password.is_empty());
        c.command(Command::SetTapo { email: String::new(), password: None }, 0);
        assert!(c.library.settings.tapo_plugs.is_empty());

        c.command(Command::SetPlugin { plugin: Plugin::Tapo, on: false }, 0);
        assert!(c.tapo_wanted().is_empty());
    }

    #[test]
    fn apre_una_cartella_e_torna() {
        let mut c = Controller::new(crate::example::library());
        assert!(press(&mut c, 0, 0).contains(&Out::Redraw));
        assert_eq!(c.nav.folders.len(), 1);
        press(&mut c, 0, 1000);
        assert!(c.nav.folders.is_empty());
    }

    #[test]
    fn display_spenti_il_primo_tocco_riaccende_soltanto() {
        let mut c = Controller::new(crate::example::library());
        c.nav.page = 1;
        assert!(press(&mut c, 4, 0).contains(&Out::Brightness(0)));
        assert!(c.dark);
        let out = press(&mut c, 5, 1000); // sarebbe "Musica"
        assert!(!c.dark);
        assert!(out.contains(&Out::Brightness(c.library.settings.brightness)));
        assert_eq!(c.nav.profile, "windows", "il tocco di risveglio non esegue l'azione");
        press(&mut c, 5, 2000);
        assert_eq!(c.nav.profile, "musica");
    }

    #[test]
    fn la_luminosita_ha_un_minimo_e_viene_salvata() {
        let mut c = Controller::new(crate::example::library());
        c.nav.page = 1;
        for n in 0..10 {
            press(&mut c, 2, n * 1000);
        }
        assert_eq!(c.library.settings.brightness, MIN_BRIGHTNESS as u8);
        assert!(press(&mut c, 3, 20_000).contains(&Out::SaveSettings));
        assert_eq!(c.library.settings.brightness, 30);
    }

    #[test]
    fn la_pressione_lunga_scatta_col_tempo() {
        let mut c = Controller::new(crate::example::library());
        c.nav.page = 2;
        c.input(Input::Key { index: 0, pressed: true }, 0);
        assert!(c.tick(400).is_empty());
        assert!(c.tick(500).contains(&Out::Redraw));
        assert_eq!(c.nav.page, 0);
    }

    #[test]
    fn cartelle_dalla_finestra_con_annulla() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        let at = Location { profile: id.clone(), page: 0, folder: None };
        let folders = |c: &Controller| c.nav.current_profile(&c.library).unwrap().folders.len();
        let start = folders(&c);

        let create = Command::NewFolder { at: at.clone(), target: Target::Key(1), trigger: Gesture::Tap };
        let out = c.command(create, 0);
        assert!(out.contains(&Out::SaveProfile(id.clone())) && out.contains(&Out::Redraw));
        assert_eq!(folders(&c), start + 1);
        c.command(Command::Undo, 10);
        assert_eq!(folders(&c), start);
        c.command(Command::Redo, 20);

        // scrivendo il nome a pezzi, un solo "annulla" lo riporta
        let rename = |name: &str| Command::RenameFolder { profile: id.clone(), folder: "cartella-1".into(), name: name.into() };
        c.command(rename("Gio"), 100);
        c.command(rename("Giochi"), 400);
        let name = |c: &Controller| c.nav.current_profile(&c.library).unwrap().folders["cartella-1"].name.clone();
        assert_eq!(name(&c), "Giochi");
        c.command(Command::Undo, 500);
        assert_eq!(name(&c), "Cartella 1");

        c.command(Command::Goto { profile: id.clone(), page: 0, folders: vec![FolderAt { id: "cartella-1".into(), page: 0 }] }, 600);
        let remove = Command::RemoveFolder { profile: id.clone(), folder: "cartella-1".into() };
        c.command(remove, 700);
        assert!(c.nav.folders.is_empty());
        assert_eq!(folders(&c), start);
        c.command(Command::Undo, 800);
        assert_eq!(folders(&c), start + 1);
        let key = c.library.profile(&id).unwrap().pages[0].keys[1].as_ref().unwrap();
        assert_eq!(key.action, Action::OpenFolder { folder: "cartella-1".into() });
    }

    #[test]
    fn aggiunge_ed_elimina_pagine_con_annulla() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        let total = c.nav.current_profile(&c.library).unwrap().pages.len();
        let pages = |c: &Controller| c.library.profile(&c.nav.profile).unwrap().pages.len();

        let out = c.command(Command::AddPage { profile: id.clone(), folder: None }, 0);
        assert!(out.contains(&Out::SaveProfile(id.clone())) && out.contains(&Out::Redraw));
        assert_eq!((pages(&c), c.nav.page), (total + 1, total));
        c.command(Command::Undo, 10);
        assert_eq!((pages(&c), c.nav.page), (total, total - 1));
        c.command(Command::Redo, 20);
        assert_eq!((pages(&c), c.nav.page), (total + 1, total));

        // togliendo una pagina prima di quella che si guarda, si resta su quella che si guarda
        c.command(Command::RemovePage { profile: id.clone(), folder: None, page: 0 }, 30);
        assert_eq!((pages(&c), c.nav.page), (total, total - 1));
        c.command(Command::Undo, 40);
        assert_eq!((pages(&c), c.nav.page), (total + 1, 0));

        let out = c.command(Command::RemovePage { profile: id, folder: None, page: 99 }, 50);
        assert!(matches!(out.as_slice(), [Out::Log(_)]));
    }

    #[test]
    fn una_modifica_dopo_la_pagina_nuova_si_annulla_da_sola() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        let total = c.nav.current_profile(&c.library).unwrap().pages.len();
        let at = Location { profile: id.clone(), page: total, folder: None };
        let title = |text: &str| Command::Edit { at: at.clone(), target: Target::Key(0), change: Change::Title(text.into()) };
        c.command(Command::AddPage { profile: id, folder: None }, 0);
        c.command(title("Uno"), 100);
        c.command(Command::Undo, 200);
        assert_eq!(c.nav.current_profile(&c.library).unwrap().pages.len(), total + 1);
        assert!(c.nav.keys(&c.library)[0].is_none());
    }

    #[test]
    fn modifica_dalla_finestra_salva_ridisegna_e_si_annulla() {
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let change = Change::Title("Nuovo".into());
        let out = c.command(Command::Edit { at: at.clone(), target: Target::Key(0), change }, 0);
        assert_eq!(out, vec![Out::SaveProfile(at.profile.clone()), Out::Redraw]);
        assert_eq!(c.nav.keys(&c.library)[0].unwrap().title, "Nuovo");

        // annullando da un'altra pagina torna dove era la modifica
        c.command(Command::Goto { profile: at.profile.clone(), page: 1, folders: vec![] }, 10);
        let out = c.command(Command::Undo, 20);
        assert!(out.contains(&Out::SaveProfile(at.profile.clone())));
        assert_eq!(c.nav.page, 0);
        assert_eq!(c.nav.keys(&c.library)[0].unwrap().title, "Terminale");
        assert!(c.history.can_redo());
    }

    #[test]
    fn spostarsi_dalla_finestra_ricorda_il_profilo() {
        let mut c = Controller::new(crate::example::library());
        let out = c.command(Command::Goto { profile: "musica".into(), page: 99, folders: vec![FolderAt { id: "no".into(), page: 0 }] }, 0);
        assert_eq!(out, vec![Out::SaveSettings, Out::Redraw]);
        assert_eq!(c.library.settings.active_profile, "musica");
        assert!(c.nav.folders.is_empty());
        assert!(c.nav.page < c.nav.current_profile(&c.library).unwrap().pages.len());
    }

    #[test]
    fn luminosita_dalla_finestra_e_curva() {
        assert_eq!((device_brightness(0), device_brightness(100)), (0, 100));
        assert_eq!(device_brightness(80), 61);
        assert!(device_brightness(10) >= 1);
        assert!((1..100).all(|p| device_brightness(p) <= device_brightness(p + 1)));

        let mut c = Controller::new(crate::example::library());
        let out = c.command(Command::Brightness { value: 3 }, 0);
        assert_eq!(out, vec![Out::Brightness(10), Out::SaveSettings, Out::Refresh]);
        c.dark = true;
        assert!(c.command(Command::Brightness { value: 50 }, 10).contains(&Out::Redraw));
        assert!(!c.dark);
    }

    #[test]
    fn le_azioni_sul_computer_vengono_eseguite() {
        let mut c = Controller::new(crate::example::library());
        // tasto tondo centrale: play/pausa
        let slot = Input::Button { index: 1, pressed: true };
        let out = c.input(slot, 0);
        assert!(out.contains(&Out::Run(Action::Media { key: "play_pause".into() })), "{out:?}");
        // a display spenti il primo tocco li riaccende e non esegue niente
        c.dark = true;
        let out = c.input(Input::Button { index: 0, pressed: true }, 1000);
        assert!(!out.iter().any(|o| matches!(o, Out::Run(_))), "{out:?}");
    }

    #[test]
    fn le_manopole_regolano_i_volumi() {
        let mut c = Controller::new(crate::example::library());
        let profile = c.nav.profile.clone();
        let at = Location { profile, page: 0, folder: None };
        let apps: Vec<AppRef> = vec!["Spotify".into(), "chrome".into()];
        let set = |c: &mut Controller, knob, change| {
            c.command(Command::Edit { at: at.clone(), target: Target::Knob(knob), change }, 0);
        };
        set(&mut c, 0, Change::Rotate(Rotate::VolumeMaster));
        set(&mut c, 1, Change::Rotate(Rotate::VolumeApp { apps: apps.clone() }));
        set(&mut c, 1, Change::Action { trigger: Gesture::Tap, action: Action::Mute });

        let out = c.input(Input::KnobTurn { index: 0, direction: 1 }, 1000);
        let step = i16::from(c.nav.knob(&c.library, 0).unwrap().step);
        let by = AudioChange::By(step);
        assert!(out.contains(&Out::Audio(Audio { knob: Some(0), apps: None, change: by, popup: false })), "{out:?}");
        // dalla finestra arriva il valore voluto
        let out = c.command(Command::Dial { knob: 1, percent: 37 }, 2000);
        let to = Audio { knob: Some(1), apps: Some(apps.clone()), change: AudioChange::To(37), popup: false };
        assert_eq!(out, [Out::Audio(to)]);
        // premere la manopola zittisce quello che regola
        let out = c.command(Command::Press { target: Target::Knob(1) }, 3000);
        let mute = Audio { knob: Some(1), apps: Some(apps), change: AudioChange::ToggleMute, popup: false };
        assert!(out.contains(&Out::Audio(mute)), "{out:?}");
        assert!(c.command(Command::Dial { knob: 7, percent: 1 }, 4000).is_empty());

        set(&mut c, 2, Change::Rotate(Rotate::Brightness));
        // la luminosità non scende sotto il minimo
        c.command(Command::Dial { knob: 2, percent: 0 }, 5000);
        assert_eq!(c.library.settings.brightness, 10);
        let (known, ask) = c.dials();
        assert_eq!((known[0].knob, known[0].percent), (Some(2), c.library.settings.brightness));
        assert_eq!(ask.iter().map(|a| a.0).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn scatti_in_punti_di_volume() {
        let audio = |apps: Option<Vec<AppRef>>, delta| Audio { knob: Some(0), apps, change: AudioChange::By(delta), popup: false };
        assert_eq!(audio(None, 1).points(), Some(2));
        assert_eq!(audio(None, -5).points(), Some(-4));
        assert_eq!(audio(None, 8).points(), Some(8));
        assert_eq!(audio(Some(vec!["a".into()]), -5).points(), Some(-5));
    }

    #[test]
    fn dalla_finestra_si_riaccendono_i_display() {
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let change = Change::Action { trigger: Gesture::Tap, action: Action::ScreenOff };
        c.command(Command::Edit { at, target: Target::Key(0), change }, 0);
        let press = || Command::Press { target: Target::Key(0) };
        c.command(press(), 1);
        assert!(c.dark);
        let out = c.command(press(), 2);
        assert!(!c.dark, "il secondo clic riaccende");
        assert!(out.contains(&Out::Brightness(c.library.settings.brightness)), "{out:?}");
        c.command(press(), 3);
        assert!(c.dark, "il terzo spegne di nuovo");
    }

    #[test]
    fn le_azioni_sulle_finestre_partono_con_ogni_gesto() {
        use crate::model::WindowOp;
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let window = |op| Action::Window { op, path: String::new(), name: String::new(), front: true };
        let set = |c: &mut Controller, trigger, action| {
            c.command(Command::Edit { at: at.clone(), target: Target::Key(1), change: Change::Action { trigger, action } }, 0);
        };
        set(&mut c, Gesture::Tap, window(WindowOp::Minimize));
        set(&mut c, Gesture::Hold, window(WindowOp::ToggleMaximize));
        let out = c.command(Command::Press { target: Target::Key(1) }, 10);
        assert!(out.contains(&Out::Run(window(WindowOp::Minimize))), "{out:?}");
        // la pressione lunga: tasto giù, un po' di tempo, poi il controllo periodico
        c.input(Input::Key { index: 1, pressed: true }, 1000);
        let out = c.tick(1000 + 5000);
        assert!(out.contains(&Out::Run(window(WindowOp::ToggleMaximize))), "{out:?}");
    }

    #[test]
    fn la_finestra_e_quella_dell_app_del_tasto() {
        use crate::model::WindowOp;
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let set = |c: &mut Controller, trigger, action| {
            c.command(Command::Edit { at: at.clone(), target: Target::Key(2), change: Change::Action { trigger, action } }, 0);
        };
        let window = |path: &str, name: &str| Action::Window { op: WindowOp::Minimize, path: path.into(), name: name.into(), front: false };
        let open = Action::OpenApp { path: "shell:AppsFolder\\Discord".into(), name: "Discord".into(), show_running: false };
        set(&mut c, Gesture::Tap, open);
        set(&mut c, Gesture::Double, window("", ""));
        let mut out = Vec::new();
        for (pressed, at) in [(true, 1000), (false, 1060), (true, 1120), (false, 1180)] {
            out.extend(c.input(Input::Key { index: 2, pressed }, at));
        }
        out.extend(c.tick(1700));
        assert!(out.contains(&Out::Run(window("shell:AppsFolder\\Discord", "Discord"))), "{out:?}");
        // tolta l'app dal tasto, l'azione non agisce più su una finestra a caso
        set(&mut c, Gesture::Tap, window("", ""));
        let out = c.command(Command::Press { target: Target::Key(2) }, 5000);
        assert!(!out.iter().any(|o| matches!(o, Out::Run(_) | Out::RunElsewhere(_))), "{out:?}");
    }

    #[test]
    fn testo_e_password_partono_con_il_tocco() {
        let mut c = Controller::new(crate::example::library());
        let at = c.looking_at(&c.nav.profile.clone());
        let id = at.profile.clone();
        for action in [Action::Text { text: "ciao".into(), enter: true, paste: false }, Action::Password { secret: "AQID".into(), enter: false }] {
            let change = edit::Change::Action { trigger: Gesture::Tap, action: action.clone() };
            c.command(Command::Edit { at: at.clone(), target: Target::Key(5), change }, 0);
            let out = c.input(Input::Key { index: 5, pressed: true }, 100);
            let out: Vec<Out> = out.into_iter().chain(c.input(Input::Key { index: 5, pressed: false }, 150)).collect();
            // dal dispositivo come dalla finestra: mai dentro OpenDocky
            assert!(out.contains(&Out::RunElsewhere(action.clone())), "{action:?}: {out:?}");
            // niente nei messaggi: la password non finisce mai nel registro
            assert!(!out.iter().any(|o| matches!(o, Out::Log(l) if l.contains("AQID"))), "{out:?}");
        }
        let _ = id;
    }

    #[test]
    fn tornando_all_app_il_profilo_cambia_sempre() {
        let mut c = Controller::new(crate::example::library());
        let spotify = || Some(Some("musica".to_string()));
        c.foreground(spotify());
        assert_eq!(c.nav.profile, "musica");
        // si passa da OpenDocky o dal desktop, si sceglie Windows a mano, si torna a Spotify
        assert!(c.foreground(None).is_empty(), "una lettura che non conta non cambia profilo");
        c.command(Command::Goto { profile: "windows".into(), page: 0, folders: vec![] }, 10);
        c.foreground(spotify());
        assert_eq!(c.nav.profile, "musica");
        c.foreground(Some(None));
        assert_eq!(c.nav.profile, "windows");
        // profilo dell'app guardato dalla finestra, poi l'app, poi un altro programma: si torna indietro
        c.foreground(None);
        c.command(Command::Goto { profile: "musica".into(), page: 0, folders: vec![] }, 20);
        c.foreground(spotify());
        c.foreground(Some(None));
        assert_eq!(c.nav.profile, "windows");
        // scelto a mano mentre si usa un altro programma: resta finché non si passa per la sua app
        c.command(Command::Goto { profile: "musica".into(), page: 0, folders: vec![] }, 30);
        assert!(c.foreground(Some(None)).is_empty());
        assert_eq!(c.nav.profile, "musica");
    }

    #[test]
    fn i_profili_si_riordinano() {
        let mut c = Controller::new(crate::example::library());
        let ids = |c: &Controller| c.library.profiles.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        let before = ids(&c);
        let last = before.last().unwrap().clone();
        let out = c.command(Command::MoveProfile { profile: last.clone(), to: 0 }, 0);
        assert!(out.contains(&Out::SaveSettings), "{out:?}");
        assert_eq!(ids(&c)[0], last);
        assert_eq!(ids(&c)[1..], before[..before.len() - 1]);
        // uno nuovo va in fondo e l'ordine scelto resta
        c.command(Command::NewProfile { name: "Aaa".into() }, 10);
        assert_eq!(ids(&c)[0], last);
        assert_eq!(ids(&c).last().unwrap(), "aaa");
        // anche il secondo, in ordine di creazione e non di nome, e così al ricaricamento
        c.command(Command::NewProfile { name: "Aab".into() }, 15);
        c.command(Command::NewProfile { name: "A".into() }, 16);
        assert_eq!(ids(&c)[ids(&c).len() - 3..], ["aaa", "aab", "a"]);
        assert_eq!(c.library.settings.profile_order, ids(&c));
        c.command(Command::DuplicateProfile { profile: last.clone() }, 17);
        assert_eq!(ids(&c)[..2], [last.clone(), c.nav.profile.clone()], "la copia sta sotto l'originale");
        // oltre la fine ci si ferma in fondo
        c.command(Command::MoveProfile { profile: last.clone(), to: 99 }, 20);
        assert_eq!(ids(&c).last(), Some(&last));
    }

    #[test]
    fn lasciando_l_app_si_torna_al_profilo_di_sistema() {
        let mut library = crate::example::library();
        // due profili senza app: di sistema è quello scelto, non il primo
        let mut other = library.profiles[0].clone();
        other.id = "zeta".into();
        library.profiles.push(other);
        let mut c = Controller::new(library);
        let out = c.command(Command::SetDefaultProfile { profile: "zeta".into() }, 0);
        assert!(out.contains(&Out::SaveSettings), "{out:?}");
        c.foreground(Some(Some("musica".into())));
        c.foreground(Some(None));
        assert_eq!(c.nav.profile, "zeta");
        // eliminandolo se ne sceglie un altro che esiste
        let out = c.command(Command::RemoveProfile { profile: "zeta".into() }, 10);
        assert!(out.contains(&Out::SaveSettings), "{out:?}");
        assert!(c.library.profile(&c.library.settings.default_profile).is_some_and(|p| p.app.is_none()));
    }

    #[test]
    fn il_profilo_di_sistema_non_ha_un_app() {
        let mut c = Controller::new(crate::example::library());
        let system = c.library.settings.default_profile.clone();
        c.command(Command::SetDefaultProfile { profile: "musica".into() }, 0);
        assert_eq!(c.library.settings.default_profile, system, "«musica» si attiva con un'app");
        // dandogli un'app smette di esserlo, anche annullando e rifacendo
        let other = c.command(Command::NewProfile { name: "Altro".into() }, 10);
        assert!(!other.is_empty());
        let out = c.command(Command::SetProfileApp { profile: system.clone(), app: Some("a.exe".into()), name: None }, 20);
        assert!(out.contains(&Out::SaveSettings), "{out:?}");
        let now = c.library.settings.default_profile.clone();
        assert_ne!(now, system);
        assert!(c.library.profile(&now).is_some_and(|p| p.app.is_none()), "{now}");
        // se tutti hanno un'app non ce n'è uno
        let ids: Vec<String> = c.library.profiles.iter().filter(|p| p.app.is_none()).map(|p| p.id.clone()).collect();
        for (i, id) in ids.into_iter().enumerate() {
            c.command(Command::SetProfileApp { profile: id, app: Some(format!("{i}.exe")), name: None }, 30 + i as u64);
        }
        assert_eq!(c.library.settings.default_profile, "");
        c.command(Command::Undo, 100);
        assert!(c.library.profile(&c.library.settings.default_profile).is_some_and(|p| p.app.is_none()));
    }

    #[test]
    fn riducendo_o_chiudendo_l_app_si_torna_al_profilo_di_sistema() {
        let mut c = Controller::new(crate::example::library());
        let system = c.library.settings.default_profile.clone();
        let spotify = || Some(Some("musica".to_string()));
        c.foreground(spotify());
        // davanti c'è OpenDocky e l'app si vede ancora: non cambia niente
        c.foreground(None);
        assert!(c.on_screen(&["musica".into()]).is_empty());
        assert_eq!(c.nav.profile, "musica");
        // ridotta o chiusa
        c.foreground(None);
        c.on_screen(&[]);
        assert_eq!(c.nav.profile, system);
        // scelto poi a mano per modificarlo: resta, anche se l'app non c'è
        c.command(Command::Goto { profile: "musica".into(), page: 0, folders: vec![] }, 10);
        assert!(c.on_screen(&[]).is_empty());
        assert_eq!(c.nav.profile, "musica");

        // all'avvio rimasti sul profilo di un'app che non c'è
        let mut library = crate::example::library();
        library.settings.active_profile = "musica".into();
        let mut c = Controller::new(library);
        c.foreground(None);
        c.on_screen(&[]);
        assert_eq!(c.nav.profile, system);
    }

    #[test]
    fn il_tasto_che_apre_l_app_rimette_il_suo_profilo() {
        let mut c = Controller::new(crate::example::library());
        let spotify = || Some(Some("musica".to_string()));
        c.foreground(spotify());
        c.command(Command::Goto { profile: "windows".into(), page: 0, folders: vec![] }, 10);
        assert!(c.foreground(spotify()).is_empty(), "restando nell'app la scelta a mano rimane");
        let at = c.looking_at("windows");
        let action = Action::OpenApp { path: "spotify.exe".into(), name: "Spotify".into(), show_running: false };
        c.command(Command::Edit { at, target: Target::Key(5), change: edit::Change::Action { trigger: Gesture::Tap, action } }, 20);
        c.command(Command::Press { target: Target::Key(5) }, 30);
        c.foreground(spotify());
        assert_eq!(c.nav.profile, "musica");
    }

    #[test]
    fn senza_app_la_finestra_va_scelta_apposta() {
        use crate::model::WindowOp;
        let mut c = Controller::new(crate::example::library());
        let at = c.looking_at("windows");
        let window = |front| Action::Window { op: WindowOp::Minimize, path: String::new(), name: String::new(), front };
        let press = |c: &mut Controller, front| {
            let change = edit::Change::Action { trigger: Gesture::Tap, action: window(front) };
            c.command(Command::Edit { at: at.clone(), target: Target::Key(5), change }, 0);
            c.command(Command::Press { target: Target::Key(5) }, 10)
        };
        let out = press(&mut c, false);
        assert!(!out.iter().any(|o| matches!(o, Out::Run(_) | Out::RunElsewhere(_))), "{out:?}");
        assert!(out.iter().any(|o| matches!(o, Out::Log(l) if l.contains("primo piano"))), "{out:?}");
        let out = press(&mut c, true);
        assert!(out.contains(&Out::Run(window(true))), "{out:?}");
    }

    #[test]
    fn spostando_una_pagina_si_resta_su_quella() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        let count = c.library.profile(&id).unwrap().pages.len();
        assert!(count >= 3);
        c.command(Command::Goto { profile: id.clone(), page: 0, folders: vec![] }, 0);
        c.command(Command::MovePage { profile: id.clone(), folder: None, from: 0, to: 2 }, 10);
        assert_eq!(c.nav.page, 2, "chi guardava la pagina spostata la segue");
        c.command(Command::MovePage { profile: id.clone(), folder: None, from: 1, to: 0 }, 20);
        assert_eq!(c.nav.page, 2, "una pagina che non c'entra non cambia");
        c.command(Command::Undo, 30);
        c.command(Command::Undo, 40);
        assert_eq!(c.library.profile(&id).unwrap().pages, crate::example::library().profile(&id).unwrap().pages);
        let out = c.command(Command::MovePage { profile: id, folder: None, from: 0, to: 99 }, 50);
        assert!(out.iter().any(|o| matches!(o, Out::Log(l) if l.contains("ignorata"))), "{out:?}");
    }

    #[test]
    fn l_icona_di_un_profilo_si_sceglie_e_si_annulla() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        let look = |c: &Controller| {
            let p = c.library.profile(&id).unwrap();
            (p.icon.clone(), p.image.clone())
        };
        let set = |icon: Option<&str>, image: Option<&str>| Command::SetProfileLook {
            profile: id.clone(),
            icon: icon.map(Into::into),
            image: image.map(Into::into),
        };
        let out = c.command(set(Some("music"), None), 0);
        assert!(out.contains(&Out::SaveProfile(id.clone())));
        assert_eq!(look(&c), (Some("music".into()), None));
        // l'immagine prende il posto dell'icona
        c.command(set(Some("music"), Some("a.png")), 10);
        assert_eq!(look(&c), (None, Some("a.png".into())));
        // un valore non valido non cambia niente
        c.command(set(Some("boh"), None), 20);
        c.command(set(None, Some("../a.png")), 30);
        assert_eq!(look(&c), (None, Some("a.png".into())));
        c.command(Command::Undo, 40);
        assert_eq!(look(&c), (Some("music".into()), None));
        c.command(set(None, None), 50);
        assert_eq!(look(&c), (None, None));
    }

    #[test]
    fn gestione_dei_profili_e_cambio_con_l_app() {
        let mut c = Controller::new(crate::example::library());
        let first = c.nav.profile.clone();
        let out = c.command(Command::NewProfile { name: "Giochi".into() }, 0);
        assert!(out.contains(&Out::SaveProfile("giochi".into())), "{out:?}");
        assert_eq!(c.nav.profile, "giochi");
        assert_eq!(c.library.profiles.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["windows", "musica", "giochi"]);

        // nome e app si annullano
        c.command(Command::RenameProfile { profile: "giochi".into(), name: "Giochi PC".into() }, 10);
        c.command(Command::SetProfileApp { profile: "giochi".into(), app: Some("steam.exe".into()), name: Some("Steam".into()) }, 20);
        let ours = |c: &Controller| c.auto_profiles().into_iter().filter(|(id, _)| id == "giochi").map(|(_, a)| a).collect::<Vec<_>>();
        assert_eq!(ours(&c), [AppRef { name: "Steam".into(), path: "steam.exe".into() }]);
        c.command(Command::Undo, 30);
        assert!(ours(&c).is_empty());
        c.command(Command::Undo, 40);
        assert_eq!(c.library.profile("giochi").unwrap().name, "Giochi");
        c.command(Command::Redo, 50);
        c.command(Command::Redo, 60);

        // l'app in primo piano porta al suo profilo, e lasciandola si torna indietro
        c.command(Command::Goto { profile: first.clone(), page: 0, folders: vec![] }, 70);
        assert!(c.foreground(Some(Some("giochi".into()))).contains(&Out::Redraw));
        assert_eq!(c.nav.profile, "giochi");
        assert!(c.foreground(Some(Some("giochi".into()))).is_empty(), "solo quando cambia");
        c.foreground(Some(None));
        assert_eq!(c.nav.profile, first);
        // una scelta fatta a mano non viene rimessa a forza
        c.foreground(Some(Some("giochi".into())));
        c.command(Command::Goto { profile: "musica".into(), page: 0, folders: vec![] }, 80);
        assert!(c.foreground(Some(Some("giochi".into()))).is_empty());
        assert_eq!(c.nav.profile, "musica");

        // eliminando se ne va il file, i passi e si cambia profilo
        let out = c.command(Command::RemoveProfile { profile: "musica".into() }, 90);
        assert!(out.contains(&Out::DeleteProfile("musica".into())), "{out:?}");
        assert_ne!(c.nav.profile, "musica");
        let last = c.library.profiles.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        c.command(Command::RemoveProfile { profile: last[0].clone() }, 100);
        let out = c.command(Command::RemoveProfile { profile: c.library.profiles[0].id.clone() }, 110);
        assert!(!out.iter().any(|o| matches!(o, Out::DeleteProfile(_))), "l'ultimo resta: {out:?}");
        assert_eq!(c.library.profiles.len(), 1);
    }

    #[test]
    fn dalla_finestra_si_preme_come_sul_dispositivo() {
        let mut c = Controller::new(crate::example::library());
        let out = c.command(Command::Press { target: Target::Button(1) }, 0);
        assert!(out.contains(&Out::Run(Action::Media { key: "play_pause".into() })), "{out:?}");
        // una scorciatoia non deve finire nella finestra da cui è partita
        let keys = Action::Hotkey { keys: vec!["Ctrl".into(), "M".into()] };
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let change = Change::Action { trigger: Gesture::Tap, action: keys.clone() };
        c.command(Command::Edit { at, target: Target::Key(0), change }, 0);
        let out = c.command(Command::Press { target: Target::Key(0) }, 1);
        assert!(out.contains(&Out::RunElsewhere(keys)), "{out:?}");
        // un posto che non esiste non fa niente
        assert!(c.command(Command::Press { target: Target::Key(9) }, 2).is_empty());
    }

    #[test]
    fn col_pc_bloccato_i_display_si_spengono_e_tornano() {
        let mut c = Controller::new(crate::example::library());
        assert!(c.locked(true).contains(&Out::Brightness(0)));
        assert!(c.locked(false).contains(&Out::Brightness(c.library.settings.brightness)));
        // spenti a mano restano spenti anche dopo lo sblocco
        c.dark = true;
        assert!(c.locked(true).is_empty());
        assert!(c.locked(false).is_empty());
        assert!(c.dark);
        c.dark = false;
        c.command(Command::SetSleepWhenLocked { on: false }, 10);
        assert!(c.locked(true).is_empty());
    }

    #[test]
    fn un_cambio_automatico_spento_non_attiva_il_profilo() {
        let mut c = Controller::new(crate::example::library());
        let other = c.library.profiles[1].id.clone();
        c.command(Command::SetProfileApp { profile: other.clone(), app: Some("a.exe".into()), name: None }, 10);
        assert_eq!(c.auto_profiles().len(), 1);
        c.command(Command::SetProfileAuto { profile: other.clone(), on: false }, 20);
        assert!(c.auto_profiles().is_empty());
        assert_eq!(c.library.profile(&other).unwrap().app.as_deref(), Some("a.exe"));
        c.command(Command::SetProfileAuto { profile: other, on: true }, 30);
        assert_eq!(c.auto_profiles().len(), 1);
    }

    #[test]
    fn i_profili_importati_non_prendono_il_posto_di_quelli_che_ci_sono() {
        let mut c = Controller::new(crate::example::library());
        let mut copy = c.library.profiles[1].clone();
        copy.app = Some("a.exe".into());
        let before = c.library.profiles.len();
        c.command(Command::ImportProfiles { profiles: vec![copy.clone(), copy], replace: false, default: String::new() }, 10);
        let added = &c.library.profiles[before..];
        assert_eq!(added.len(), 2);
        assert_ne!(added[0].id, added[1].id);
        assert_ne!(added[0].name, added[1].name);
        // il primo si attiva con l'app, il secondo la trova già presa
        assert!(!added[0].auto_off && added[1].auto_off);
    }

    #[test]
    fn con_un_immagine_i_display_spenti_restano_accesi_ma_non_a_pc_bloccato() {
        let mut c = Controller::new(crate::example::library());
        c.library.profiles[0].pages[0].keys[0] = Some(crate::model::Key { action: Action::ScreenOff, ..Default::default() });
        c.command(Command::SetScreenOffImage { image: Some("emblem".into()) }, 0);
        let off = press(&mut c, 0, 0);
        assert!(c.dark && !off.contains(&Out::Brightness(0)), "{off:?}");
        assert_eq!(c.dark_picture(), Some("emblem"));
        let locked = c.locked(true);
        assert!(locked.contains(&Out::Brightness(0)) && c.dark_picture().is_none(), "{locked:?}");
        let unlocked = c.locked(false);
        assert!(c.dark && unlocked.contains(&Out::Brightness(80)), "{unlocked:?}");
        assert!(press(&mut c, 0, 1000).contains(&Out::Brightness(80)) && !c.dark);
        // spento dal blocco: neri, e allo sblocco si riaccende
        assert!(c.locked(true).contains(&Out::Brightness(0)) && c.dark_picture().is_none());
        c.locked(false);
        assert!(!c.dark);
        c.command(Command::SetScreenOffImage { image: None }, 2000);
        assert!(press(&mut c, 0, 3000).contains(&Out::Brightness(0)));
    }

    #[test]
    fn il_popup_segue_solo_le_app_mosse_dal_dispositivo() {
        let mut c = Controller::new(crate::example::library());
        let apps = vec![AppRef { name: "Spotify".into(), path: "spotify.exe".into() }];
        c.library.profiles[0].knobs[1].rotate = Rotate::VolumeApp { apps };
        let popup = |out: &[Out]| out.iter().find_map(|o| match o {
            Out::Audio(a) => Some(a.popup),
            _ => None,
        });
        let turn = Input::KnobTurn { index: 1, direction: 1 };
        assert_eq!(popup(&c.input(turn, 0)), Some(true));
        // dalla finestra c'è già il suo riquadro
        assert_eq!(popup(&c.command(Command::Dial { knob: 1, percent: 30 }, 100)), Some(false));
        assert_eq!(popup(&c.command(Command::Press { target: Target::Knob(1) }, 200)), Some(false));
        c.library.profiles[0].knobs[1].popup = false;
        assert_eq!(popup(&c.input(turn, 300)), Some(false));
    }

    #[test]
    fn lo_sfondo_unico_si_mette_si_toglie_e_si_annulla() {
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let out = c.command(Command::SetWall { at: at.clone(), wall: Some("emblem".into()) }, 0);
        assert!(out.contains(&Out::SaveProfile(at.profile.clone())) && out.contains(&Out::Redraw));
        assert_eq!(c.nav.wall(&c.library), Some("emblem"));
        let out = c.command(Command::SetWall { at: at.clone(), wall: Some("../fuori.png".into()) }, 10);
        assert!(!out.contains(&Out::Redraw), "{out:?}");
        c.command(Command::Undo, 20);
        assert_eq!(c.nav.wall(&c.library), None);
    }

    #[test]
    fn lo_sfondo_a_tinta_unita_accetta_solo_colori_scritti_bene() {
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let set = |c: &mut Controller, wall: &str| c.command(Command::SetWall { at: at.clone(), wall: Some(wall.into()) }, 0).contains(&Out::Redraw);
        assert!(set(&mut c, "color:#1E5BD8"));
        assert_eq!(c.nav.wall(&c.library), Some("color:#1E5BD8"));
        for bad in ["color:", "color:#12345", "color:1E5BD8", "color:#GG0000", "color:#1E5BD8ff"] {
            assert!(!set(&mut c, bad), "{bad}");
        }
        assert_eq!(c.nav.wall(&c.library), Some("color:#1E5BD8"));
    }

    #[test]
    fn la_guida_si_vede_solo_la_prima_volta() {
        let mut c = Controller::new(crate::example::library());
        assert!(!c.library.settings.tour_seen);
        let out = c.command(Command::SetTourSeen { on: true }, 0);
        assert!(out.contains(&Out::SaveSettings) && c.library.settings.tour_seen);
    }

    #[test]
    fn la_colonna_delle_azioni_si_ricorda() {
        let mut c = Controller::new(crate::example::library());
        assert!(c.library.settings.actions_open);
        let out = c.command(Command::SetActionsOpen { on: false }, 0);
        assert!(out.contains(&Out::SaveSettings) && !c.library.settings.actions_open);
    }

    #[test]
    fn sostituendo_restano_solo_i_profili_del_file() {
        let mut c = Controller::new(crate::example::library());
        c.command(Command::NewProfile { name: "Da togliere".into() }, 0);
        let mut incoming = crate::example::library().profiles;
        // nel file ha un id che qui non avrà
        incoming[1].id = "da-un-altro-pc".into();
        incoming[0].pages[0].keys[0] = Some(crate::model::Key { action: Action::SwitchProfile { profile: "da-un-altro-pc".into() }, ..Default::default() });
        let names: Vec<String> = incoming.iter().map(|p| p.name.clone()).collect();
        let out = c.command(Command::ImportProfiles { profiles: incoming.clone(), replace: true, default: "windows".into() }, 10);
        assert_eq!(c.library.profiles.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), names, "senza «2» in fondo");
        assert_eq!(out.iter().filter(|o| matches!(o, Out::DeleteProfile(_))).count(), 3);
        assert_eq!(c.library.settings.default_profile, c.library.profiles[0].id);
        assert_eq!(c.nav.profile, c.library.profiles[0].id);
        // il «vai al profilo» segue l'id nuovo
        let target = c.library.profiles[1].id.clone();
        assert_eq!(c.library.profiles[0].pages[0].keys[0].as_ref().unwrap().action, Action::SwitchProfile { profile: target });
        c.command(Command::Undo, 20);
        assert_eq!(c.library.profiles.len(), names.len(), "non si annulla");
    }

    #[test]
    fn l_interruttore_alterna_le_due_azioni_e_ricorda_lo_stato() {
        let mut c = Controller::new(crate::example::library());
        let toggle = Action::Toggle {
            turn_on: Box::new(Action::PageNext),
            turn_off: Box::new(Action::ScreenOff),
            title: "Acceso".into(),
            icon: None,
            color: Some("#112233".into()),
        };
        c.library.profiles[0].pages[1].keys[0] = Some(crate::model::Key { action: toggle, ..Default::default() });
        c.nav.page = 1;
        assert_eq!(c.lit(), [false; LCD_KEYS]);
        press(&mut c, 0, 0);
        assert_eq!(c.nav.page, (1 + 1) % c.library.profiles[0].pages.len());
        c.nav.page = 1;
        assert!(c.lit()[0], "acceso, tornando sulla sua pagina");
        assert!(press(&mut c, 0, 1000).contains(&Out::Brightness(0)), "la seconda pressione esegue l'altra");
        assert!(!c.lit()[0]);
    }

    #[test]
    fn il_flusso_si_manda_intero_e_non_si_annida() {
        let mut c = Controller::new(crate::example::library());
        let steps = vec![Action::PageNext, Action::Wait { ms: 500 }, Action::Media { key: "play_pause".into() }];
        c.library.profiles[0].pages[0].keys[0] =
            Some(crate::model::Key { action: Action::Flow { steps: steps.clone() }, ..Default::default() });
        assert!(press(&mut c, 0, 0).contains(&Out::Flow { steps: steps.clone() }));
        // il passaggio che riguarda OpenDocky torna al controller
        let page = c.nav.page;
        assert!(c.step(Action::PageNext).contains(&Out::Redraw));
        assert_ne!(c.nav.page, page);
        let profile = c.library.profiles[0].clone();
        assert!(edit::check_steps(&profile, &steps).is_ok());
        assert!(edit::check_steps(&profile, &[Action::Flow { steps: vec![] }]).is_err());
        assert!(edit::check_steps(&profile, &[Action::Wait { ms: 90_000 }]).is_err());
    }

    #[test]
    fn a_knob_can_run_one_action_per_notch() {
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let wheel = |op| Box::new(Action::Mouse { op, amount: 1, x: 0, y: 0 });
        let rotate = Rotate::Actions { left: wheel(MouseOp::WheelUp), right: wheel(MouseOp::WheelDown) };
        c.command(Command::Edit { at, target: Target::Knob(0), change: Change::Rotate(rotate) }, 0);
        let ran = |out: &[Out]| {
            out.iter().find_map(|o| match o {
                Out::Run(Action::Mouse { op, amount, .. }) => Some((*op, *amount)),
                _ => None,
            })
        };
        let out = c.input(Input::KnobTurn { index: 0, direction: 1 }, 1000);
        assert_eq!(ran(&out), Some((MouseOp::WheelDown, 1)));
        let out = c.command(Command::Turn { knob: 0, direction: -1 }, 5000);
        assert_eq!(ran(&out), Some((MouseOp::WheelUp, 1)));
        // non ha un valore: niente livelli da leggere né da impostare
        assert!(c.command(Command::Dial { knob: 0, percent: 50 }, 6000).is_empty());
        assert!(c.command(Command::Turn { knob: 9, direction: 1 }, 7000).is_empty());
    }

    fn saving(kind: Screensaver) -> Controller {
        let mut c = Controller::new(Library::default());
        c.command(Command::SetScreensaver { screensaver: kind, minutes: 1 }, 0);
        c
    }

    #[test]
    fn live_keys_do_their_own_thing_when_pressed() {
        let mut c = Controller::new(crate::example::library());
        let profile = c.nav.profile.clone();
        let index = c.library.profiles.iter().position(|p| p.id == profile).unwrap();
        for (key, action) in [Action::Claude, Action::Orbital { show: Count::Checks }].into_iter().enumerate() {
            c.library.profiles[index].pages[0].keys[key] = Some(crate::model::Key { action, ..Default::default() });
        }
        assert!(c.shows_claude());
        assert!(press(&mut c, 0, 0).contains(&Out::ClaudeSeen));
        c.command(Command::SetOrbital { url: "https://orbital.esempio.it".into(), key: None }, 0);
        assert!(press(&mut c, 1, 1000).contains(&Out::Run(Action::OpenUrl { url: "https://orbital.esempio.it/actions".into(), new_window: false })));

        // i comandi di Spotify escono così come sono, anche come passaggi di un flusso
        let shuffle = Action::Spotify { op: crate::spotify::Op::Shuffle, link: String::new() };
        c.library.profiles[index].pages[0].keys[2] = Some(crate::model::Key { action: shuffle.clone(), ..Default::default() });
        assert!(c.shows_spotify());
        assert!(press(&mut c, 2, 2000).contains(&Out::Run(shuffle.clone())));
        assert!(edit::check_steps(&c.library.profiles[index], &[shuffle]).is_ok());
    }

    #[test]
    fn the_screensaver_starts_after_the_chosen_minutes_and_the_first_touch_only_closes_it() {
        let mut c = saving(Screensaver::Clock);
        assert!(c.tick(1000).is_empty());
        assert!(c.tick(60_999).is_empty() && !c.dark);
        let started = c.tick(61_000);
        assert!(c.clock_saver() && !started.contains(&Out::Brightness(0)), "l'orologio resta acceso: {started:?}");
        // il primo tocco non fa altro, e il conto riparte
        let touched = c.input(Input::Key { index: 0, pressed: true }, 70_000);
        assert!(!c.dark && !touched.iter().any(|o| matches!(o, Out::Run(_))));
        assert!(c.input(Input::Key { index: 0, pressed: false }, 70_050).is_empty());
        assert!(c.tick(70_100).is_empty() && c.tick(130_099).is_empty());
        assert!(!c.tick(130_100).is_empty() && c.resting().is_some());
        // anche una manopola girata lo chiude e basta
        c.input(Input::KnobTurn { index: 0, direction: 1 }, 131_000);
        assert!(!c.dark);
    }

    #[test]
    fn the_screensaver_is_off_until_chosen_and_each_kind_shows_its_own() {
        let mut never = Controller::new(Library::default());
        never.tick(0);
        assert!(never.tick(u64::MAX).is_empty() && !never.dark);

        let mut image = saving(Screensaver::Image { image: "emblem".into() });
        image.command(Command::TryScreensaver, 0);
        assert_eq!(image.dark_picture(), Some("emblem"));

        let mut dark = saving(Screensaver::Dark);
        assert!(dark.command(Command::TryScreensaver, 0).contains(&Out::Brightness(0)));
        // usare la finestra lo chiude
        let back = dark.command(Command::SetCheckUpdates { on: false }, 0);
        assert!(!dark.dark && back.contains(&Out::Redraw));
    }

    #[test]
    fn locking_the_pc_blanks_the_screensaver_too() {
        let mut c = saving(Screensaver::Clock);
        c.command(Command::TryScreensaver, 0);
        assert!(c.locked(true).contains(&Out::Brightness(0)));
        assert!(c.dark && c.resting().is_none());
        assert!(c.locked(false).contains(&Out::Brightness(c.library.settings.brightness)));
        assert!(!c.dark);
    }

    #[test]
    fn the_orbital_key_stays_with_its_address_and_opens_the_matching_page() {
        let mut c = Controller::new(Library::default());
        c.command(Command::SetOrbital { url: "orbital.esempio.it/".into(), key: Some("cifrata".into()) }, 0);
        assert_eq!((c.library.settings.orbital_url.as_str(), c.library.settings.orbital_key.as_str()), ("https://orbital.esempio.it", "cifrata"));
        c.command(Command::SetOrbital { url: "https://orbital.esempio.it".into(), key: None }, 0);
        assert_eq!(c.library.settings.orbital_key, "cifrata");
        c.command(Command::SetOrbital { url: "http://altrove.it".into(), key: None }, 0);
        assert_eq!(c.library.settings.orbital_url, "https://orbital.esempio.it", "senza https non si salva");
        c.command(Command::SetOrbital { url: "https://altrove.it".into(), key: None }, 0);
        assert!(c.library.settings.orbital_key.is_empty(), "cambiando indirizzo la chiave va rimessa");
        c.command(Command::SetOrbital { url: String::new(), key: None }, 0);
        assert!(c.library.settings.orbital_url.is_empty());
    }

    #[test]
    fn putting_a_key_in_a_folder_is_undone_in_one_step() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        let profile = |c: &Controller| c.library.profiles.iter().find(|p| p.id == id).unwrap().clone();
        let before = profile(&c);
        let free = |f: &crate::model::Folder| f.pages[0].keys.iter().any(Option::is_none);
        let folder = before.folders.iter().find(|(_, f)| free(f)).map(|(id, _)| id.clone()).expect("una cartella con un posto libero");
        let at = Location { profile: id.clone(), page: 0, folder: None };
        let key = before.pages[0].keys.iter().position(|k| k.as_ref().is_some_and(|k| !matches!(k.action, Action::OpenFolder { .. }))).expect("un tasto semplice");
        let out = c.command(Command::PutInFolder { at, key, folder: folder.clone() }, 0);
        assert!(out.contains(&Out::Redraw) && out.contains(&Out::SaveProfile(id.clone())));
        assert!(profile(&c).pages[0].keys[key].is_none());
        assert_eq!(profile(&c).folders[&folder].pages[0].keys.iter().flatten().count(), before.folders[&folder].pages[0].keys.iter().flatten().count() + 1);
        c.command(Command::Undo, 0);
        assert_eq!(profile(&c), before);

        // piena: la pagina nuova e il tasto se ne vanno insieme, con un solo Ctrl+Z
        let i = c.library.profiles.iter().position(|p| p.id == id).unwrap();
        for key in &mut c.library.profiles[i].folders.get_mut(&folder).unwrap().pages[0].keys {
            key.get_or_insert_with(Default::default);
        }
        let before = profile(&c);
        let at = Location { profile: id.clone(), page: 0, folder: None };
        c.command(Command::PutInFolder { at, key, folder: folder.clone() }, 0);
        assert_eq!(profile(&c).folders[&folder].pages.len(), 2);
        assert_eq!(profile(&c).folders[&folder].pages[1].keys[1], before.pages[0].keys[key]);
        c.command(Command::Undo, 0);
        assert_eq!(profile(&c), before);
    }

    #[test]
    fn a_key_taken_out_of_a_folder_goes_back_with_one_undo() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        let profile = |c: &Controller| c.library.profiles.iter().find(|p| p.id == id).unwrap().clone();
        c.command(Command::AddPage { profile: id.clone(), folder: None }, 0);
        let empty = c.nav.page;
        c.command(Command::Goto { profile: id.clone(), page: empty, folders: dev(0) }, 100);
        let before = profile(&c);
        let at = c.looking_at(&id);
        let key = before.folders["dev"].pages[0].keys[2].clone();

        // lasciato su «Esci dalla cartella»: si resta dentro
        let out = c.command(Command::TakeOut { at: at.clone(), key: 2, folder: None, to: Some(empty), slot: None }, 1000);
        assert!(out.contains(&Out::Redraw) && out.contains(&Out::SaveProfile(id.clone())));
        assert_eq!((profile(&c).pages[empty].keys[2].clone(), c.nav.folders.len()), (key.clone(), 1));
        c.command(Command::Undo, 2000);
        assert_eq!((profile(&c), &c.nav.folders), (before.clone(), &dev(0)));

        // uscendo e scegliendo il posto: annullando si vede quella pagina
        c.command(Command::Goto { profile: id.clone(), page: empty, folders: Vec::new() }, 3000);
        c.command(Command::TakeOut { at, key: 2, folder: None, to: Some(empty), slot: Some(5) }, 4000);
        assert_eq!(profile(&c).pages[empty].keys[5], key);
        c.command(Command::Goto { profile: id.clone(), page: 0, folders: Vec::new() }, 5000);
        c.command(Command::Undo, 6000);
        assert_eq!((profile(&c), c.nav.page, c.nav.folders.len()), (before, empty, 0));
    }

    #[test]
    fn moving_a_key_to_a_new_page_is_undone_in_one_step() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        let pages = |c: &Controller| c.library.profiles.iter().find(|p| p.id == id).unwrap().pages.clone();
        let before = pages(&c);
        let at = Location { profile: id.clone(), page: 0, folder: None };
        let out = c.command(Command::MoveKey { at, key: 3, to: None, slot: None }, 0);
        assert!(out.contains(&Out::Redraw) && out.contains(&Out::SaveProfile(id.clone())));
        assert_eq!(pages(&c).len(), before.len() + 1);
        assert!(before[0].keys[3].is_some(), "il tasto di prova deve esserci");
        assert_eq!((c.nav.page, &pages(&c)[before.len()].keys[0]), (0, &before[0].keys[3]));
        c.command(Command::Undo, 0);
        assert_eq!(pages(&c), before);

        // lo scambio tra due pagine si annulla anch'esso in un colpo
        let at = Location { profile: id.clone(), page: 0, folder: None };
        c.command(Command::MoveKey { at, key: 0, to: Some(1), slot: Some(0) }, 5000);
        assert_eq!((&pages(&c)[1].keys[0], &pages(&c)[0].keys[0]), (&before[0].keys[0], &before[1].keys[0]));
        c.command(Command::Undo, 5000);
        assert_eq!(pages(&c), before);
    }

    #[test]
    fn a_switched_off_plugin_does_nothing_until_it_is_back() {
        let mut c = Controller::new(crate::example::library());
        let shuffle = Action::Spotify { op: crate::spotify::Op::Shuffle, link: String::new() };
        let id = c.nav.profile.clone();
        let keys = &mut c.library.profiles.iter_mut().find(|p| p.id == id).unwrap().pages[0].keys;
        let sound = Action::OpenSettings { page: crate::model::SettingsPage::Sound };
        keys[4] = Some(crate::model::Key { action: sound.clone(), ..Default::default() });
        keys[5] = Some(crate::model::Key { action: Action::OpenMixer, ..Default::default() });
        for (key, action) in [shuffle.clone(), Action::Claude, Action::Orbital { show: Count::Checks }].into_iter().enumerate() {
            keys[key] = Some(crate::model::Key { action, ..Default::default() });
        }
        keys[3] = Some(crate::model::Key { action: Action::Toggle { turn_on: Box::new(shuffle.clone()), turn_off: Box::new(Action::Mute), title: String::new(), icon: None, color: None }, ..Default::default() });
        for plugin in [Plugin::Spotify, Plugin::Claude, Plugin::Orbital, Plugin::Windows] {
            let out = c.command(Command::SetPlugin { plugin, on: false }, 0);
            assert!(out.contains(&Out::SaveSettings) && out.contains(&Out::Redraw), "{out:?}");
        }
        assert!(c.command(Command::SetPlugin { plugin: Plugin::Claude, on: false }, 0).is_empty(), "era già spento");
        assert!(!c.shows_spotify() && !c.shows_claude() && c.orbital_wanted().is_empty(), "non si chiede più niente");
        for (key, at) in [(0, 1000), (1, 2000), (2, 3000), (3, 4000), (4, 5000), (5, 6000)] {
            let out = press(&mut c, key, at);
            assert!(!out.iter().any(|o| matches!(o, Out::Run(_) | Out::RunElsewhere(_) | Out::ClaudeSeen)), "{out:?}");
            assert!(out.iter().any(|o| matches!(o, Out::Log(line) if line.contains("è spento"))), "{out:?}");
        }
        assert!(!c.lit()[3], "l'interruttore non cambia se non è partito niente");
        // in un flusso si salta solo il passaggio spento
        let out = c.step(Action::Flow { steps: vec![shuffle.clone(), Action::StopSounds] });
        assert!(out.contains(&Out::Flow { steps: vec![Action::StopSounds] }), "{out:?}");

        c.command(Command::SetPlugin { plugin: Plugin::Spotify, on: true }, 0);
        assert!(c.shows_spotify());
        assert!(press(&mut c, 0, 10_000).contains(&Out::Run(shuffle)));
        c.command(Command::SetPlugin { plugin: Plugin::Windows, on: true }, 0);
        assert!(press(&mut c, 4, 11_000).contains(&Out::Run(sound)));
    }

    #[test]
    fn discord_keys_press_the_shortcut_chosen_in_the_plugin() {
        let mut c = Controller::new(crate::example::library());
        let (mute, deafen, camera) = (Action::Discord { op: DiscordOp::Mute }, Action::Discord { op: DiscordOp::Deafen }, Action::Discord { op: DiscordOp::Camera });
        // muto e audio hanno di partenza le scorciatoie di Discord
        let keys = |names: &[&str]| Action::Hotkey { keys: names.iter().map(|k| (*k).to_string()).collect() };
        assert!(c.step(mute.clone()).contains(&Out::RunElsewhere(keys(&["Ctrl", "Shift", "M"]))));
        assert!(c.step(deafen.clone()).contains(&Out::RunElsewhere(keys(&["Ctrl", "Shift", "D"]))));
        // la webcam non ne ha: senza, dice dove si sceglie
        let out = c.step(camera.clone());
        assert!(!out.iter().any(|o| matches!(o, Out::RunElsewhere(_))), "{out:?}");
        assert!(out.iter().any(|o| matches!(o, Out::Log(line) if line.contains("scorciatoia per la webcam"))), "{out:?}");
        // senza scorciatoia un interruttore non cambia stato
        let toggle = Action::Toggle { turn_on: Box::new(camera.clone()), turn_off: Box::new(camera.clone()), title: String::new(), icon: None, color: None };
        let id = c.nav.profile.clone();
        c.library.profiles.iter_mut().find(|p| p.id == id).unwrap().pages[0].keys[0] = Some(crate::model::Key { action: toggle, ..Default::default() });
        press(&mut c, 0, 0);
        assert!(!c.lit()[0]);

        // quella scelta nel plugin vince su quella di Discord
        let mine = vec!["Ctrl".to_string(), "Alt".to_string(), "Shift".to_string(), "M".to_string()];
        c.command(Command::SetDiscord { op: DiscordOp::Mute, keys: mine.clone() }, 0);
        let hotkey = Action::Hotkey { keys: mine };
        assert!(c.step(mute.clone()).contains(&Out::RunElsewhere(hotkey.clone())));
        c.command(Command::SetDiscord { op: DiscordOp::Camera, keys: vec!["F9".into()] }, 0);
        assert!(c.step(camera.clone()).contains(&Out::RunElsewhere(keys(&["F9"]))));
        // in un flusso ogni passaggio diventa la sua scorciatoia
        let out = c.step(Action::Flow { steps: vec![mute.clone(), deafen] });
        assert!(out.contains(&Out::Flow { steps: vec![hotkey, keys(&["Ctrl", "Shift", "D"])] }), "{out:?}");

        c.command(Command::SetPlugin { plugin: Plugin::Discord, on: false }, 0);
        assert!(!c.step(mute).iter().any(|o| matches!(o, Out::RunElsewhere(_))));
    }

    /// Mette un timer da 2 minuti sul tasto 1 della prima pagina (con la pressione lunga che lo azzera).
    #[test]
    fn only_the_visible_status_keys_are_checked() {
        let mut c = Controller::new(crate::example::library());
        assert!(c.servers_wanted().is_empty() && !c.shows_pc_status());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let status = |url: &str| Action::ServerStatus { url: url.into(), auth: "QmVhcmVy".into() };
        c.command(Command::Edit { at: at.clone(), target: Target::Key(1), change: Change::Action { trigger: Gesture::Tap, action: status("https://a.example") } }, 0);
        c.command(Command::Edit { at: at.clone(), target: Target::Key(2), change: Change::Action { trigger: Gesture::Tap, action: status("https://a.example") } }, 0);
        c.command(Command::Edit { at, target: Target::Key(3), change: Change::Action { trigger: Gesture::Tap, action: Action::PcStatus { metric: crate::pcstats::Metric::Ram } } }, 0);
        assert_eq!(c.servers_wanted(), vec![("https://a.example".to_string(), "QmVhcmVy".to_string())], "una volta sola");
        assert!(c.shows_pc_status());
    }

    #[test]
    fn a_web_request_key_runs_on_tap() {
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let call = Action::WebRequest { method: Default::default(), url: "http://luce.local/on".into(), body: String::new(), auth: String::new() };
        c.command(Command::Edit { at, target: Target::Key(1), change: Change::Action { trigger: Gesture::Tap, action: call.clone() } }, 0);
        let out = tap_at(&mut c, 1, 1_000);
        assert!(out.contains(&Out::Run(call)), "{out:?}");
    }

    #[test]
    fn only_the_apps_asking_for_the_dot_are_looked_at() {
        let mut c = Controller::new(crate::example::library());
        assert!(c.apps_wanted().is_empty(), "di norma non si guarda niente");
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let app = |show_running| Action::OpenApp { path: "spotify.exe".into(), name: "Spotify".into(), show_running };
        c.command(Command::Edit { at: at.clone(), target: Target::Key(1), change: Change::Action { trigger: Gesture::Tap, action: app(true) } }, 0);
        c.command(Command::Edit { at, target: Target::Key(2), change: Change::Action { trigger: Gesture::Tap, action: app(true) } }, 0);
        assert_eq!(c.apps_wanted(), vec!["spotify.exe".to_string()], "una volta sola");
    }

    fn with_timer(sound: &str) -> Controller {
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let action = Action::Timer { op: timer::Op::Toggle, mode: timer::Mode::Countdown, minutes: 2, pause: 5, sound: sound.into() };
        c.command(Command::Edit { at, target: Target::Key(1), change: Change::Action { trigger: Gesture::Tap, action } }, 0);
        c
    }

    /// Un tocco che agisce esattamente all'istante `at`.
    fn tap_at(c: &mut Controller, index: usize, at: u64) -> Vec<Out> {
        press(c, index, at - 80)
    }

    fn hold(c: &mut Controller, index: usize, now: u64) -> Vec<Out> {
        let mut out = c.input(Input::Key { index, pressed: true }, now);
        out.extend(c.tick(now + 600));
        out.extend(c.input(Input::Key { index, pressed: false }, now + 650));
        out
    }

    fn shown(c: &Controller) -> String {
        c.timers()[1].clone().expect("il tasto è un timer").time
    }

    #[test]
    fn a_timer_key_starts_pauses_and_resets_with_its_long_press() {
        let mut c = with_timer("");
        assert_eq!(shown(&c), "02:00");
        tap_at(&mut c, 1, 1_000);
        c.tick(31_000);
        assert_eq!(shown(&c), "01:30");
        tap_at(&mut c, 1, 31_000);
        c.tick(90_000);
        assert_eq!(shown(&c), "01:30", "in pausa il tempo non scorre");
        tap_at(&mut c, 1, 90_000);
        c.tick(120_000);
        assert_eq!(shown(&c), "01:00");
        hold(&mut c, 1, 121_000);
        assert_eq!(shown(&c), "02:00", "la pressione lunga azzera");
        c.tick(122_000);
        assert!(c.timers_shown.is_empty() && c.timers.is_empty());
    }

    #[test]
    fn a_timer_rings_once_even_when_its_page_is_not_on_screen() {
        let sound = "C:\\suoni\\fine.mp3";
        let mut c = with_timer(sound);
        tap_at(&mut c, 1, 1_000);
        c.nav.page = 1;
        assert!(c.timers().iter().all(Option::is_none), "in un'altra pagina non c'è il suo tasto");
        let played = |out: &[Out]| out.iter().filter(|o| matches!(o, Out::Run(Action::PlaySound { file, .. }) if file == sound)).count();
        assert_eq!(played(&c.tick(120_999)), 0);
        let out = c.tick(121_000);
        assert_eq!(played(&out), 1, "{out:?}");
        assert!(out.contains(&Out::Timers));
        assert_eq!(played(&c.tick(122_000)), 0, "suona una volta sola");
        c.nav.page = 0;
        assert_eq!(shown(&c), "Fine");
        tap_at(&mut c, 1, 125_000);
        assert_eq!(shown(&c), "02:00", "un tocco ferma il conto alla rovescia scaduto");
    }

    #[test]
    fn a_timer_asks_for_a_redraw_only_when_what_it_shows_changes() {
        let mut c = with_timer("");
        tap_at(&mut c, 1, 1_000);
        let redraws = |c: &mut Controller, times: &[u64]| times.iter().filter(|t| c.tick(**t).contains(&Out::Timers)).count();
        // quaranta giri in un secondo cambiano il tasto una volta sola: la prima
        assert_eq!(redraws(&mut c, &(1..=39).map(|i| 1_000 + i * 25).collect::<Vec<_>>()), 1);
        assert_eq!(redraws(&mut c, &[2_100, 2_500, 2_900]), 1);
    }

    #[test]
    fn a_timer_whose_key_is_removed_stops_without_ringing() {
        let mut c = with_timer("C:\\suoni\\fine.mp3");
        press(&mut c, 1, 0);
        let id = c.nav.profile.clone();
        c.library.profiles.iter_mut().find(|p| p.id == id).unwrap().pages[0].keys[1] = None;
        let out = c.tick(200_000);
        assert!(!out.iter().any(|o| matches!(o, Out::Run(_))), "{out:?}");
        assert!(c.timers.is_empty());
    }

    #[test]
    fn the_first_timer_on_a_key_brings_its_reset_and_leaves_with_it() {
        let mut c = with_timer("");
        let key = |c: &Controller| c.nav.keys(&c.library)[1].cloned().unwrap();
        assert!(matches!(key(&c).hold, Some(Action::Timer { op: timer::Op::Reset, .. })));
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        c.command(Command::Edit { at: at.clone(), target: Target::Key(1), change: Change::Action { trigger: Gesture::Tap, action: Action::Mute } }, 0);
        assert!(key(&c).hold.is_none(), "senza il timer la sua pressione lunga non serve");
        // una pressione lunga scelta a mano resta
        c.command(Command::Edit { at: at.clone(), target: Target::Key(1), change: Change::Action { trigger: Gesture::Hold, action: Action::ScreenOff } }, 0);
        let timer = Action::Timer { op: timer::Op::Toggle, mode: timer::Mode::Pomodoro, minutes: 25, pause: 5, sound: String::new() };
        c.command(Command::Edit { at, target: Target::Key(1), change: Change::Action { trigger: Gesture::Tap, action: timer } }, 0);
        assert_eq!(key(&c).hold, Some(Action::ScreenOff));
    }

    #[test]
    fn a_timer_cannot_go_inside_another_action() {
        let mut c = Controller::new(crate::example::library());
        let at = Location { profile: c.nav.profile.clone(), page: 0, folder: None };
        let timer = Action::Timer { op: timer::Op::Toggle, mode: timer::Mode::Countdown, minutes: 2, pause: 5, sound: String::new() };
        let toggle = Action::Toggle { turn_on: Box::new(timer.clone()), turn_off: Box::new(Action::None), title: String::new(), icon: None, color: None };
        let out = c.command(Command::Edit { at: at.clone(), target: Target::Key(1), change: Change::Action { trigger: Gesture::Tap, action: toggle } }, 0);
        assert!(out.iter().any(|o| matches!(o, Out::Log(line) if line.contains("non può stare dentro"))), "{out:?}");
        let zero = Action::Timer { op: timer::Op::Toggle, mode: timer::Mode::Countdown, minutes: 0, pause: 5, sound: String::new() };
        let out = c.command(Command::Edit { at, target: Target::Key(1), change: Change::Action { trigger: Gesture::Tap, action: zero } }, 0);
        assert!(out.iter().any(|o| matches!(o, Out::Log(line) if line.contains("non valido"))), "{out:?}");
    }

    /// La cartella «dev» del profilo di esempio, aperta alla pagina `page`.
    fn dev(page: usize) -> Vec<FolderAt> {
        vec![FolderAt { id: "dev".into(), page }]
    }

    #[test]
    fn folder_pages_are_added_moved_and_removed_with_undo() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        let folder = Some("dev".to_string());
        let start = c.library.profile(&id).unwrap().clone();
        let count = |c: &Controller| c.library.profile(&id).unwrap().folders["dev"].pages.len();
        c.command(Command::Goto { profile: id.clone(), page: 1, folders: dev(0) }, 0);

        c.command(Command::AddPage { profile: id.clone(), folder: folder.clone() }, 10);
        assert_eq!((count(&c), c.nav.page, &c.nav.folders), (2, 1, &dev(1)), "ci va, restando nella cartella");
        assert_eq!(c.library.profile(&id).unwrap().pages, start.pages);
        c.command(Command::Undo, 20);
        assert_eq!((count(&c), &c.nav.folders), (1, &dev(0)));
        c.command(Command::Redo, 30);
        assert_eq!((count(&c), &c.nav.folders), (2, &dev(1)));

        // chi guarda la pagina spostata la segue
        c.command(Command::MovePage { profile: id.clone(), folder: folder.clone(), from: 1, to: 0 }, 40);
        assert_eq!((c.nav.page, &c.nav.folders), (1, &dev(0)));
        assert_eq!(c.library.profile(&id).unwrap().folders["dev"].pages[1], start.folders["dev"].pages[0]);
        // tolta una pagina prima, si resta su quella che si guarda; annullando si vede quella tornata
        c.command(Command::Goto { profile: id.clone(), page: 1, folders: dev(1) }, 50);
        c.command(Command::RemovePage { profile: id.clone(), folder, page: 0 }, 60);
        assert_eq!((count(&c), c.nav.page, &c.nav.folders), (1, 1, &dev(0)));
        assert_eq!(c.library.profile(&id), Some(&start));
        c.command(Command::Undo, 70);
        assert_eq!((count(&c), &c.nav.folders), (2, &dev(0)));

        // spostando una pagina del profilo non si esce dalla cartella
        c.command(Command::MovePage { profile: id.clone(), folder: None, from: 1, to: 0 }, 80);
        assert_eq!((c.nav.page, &c.nav.folders), (0, &dev(0)));
    }

    #[test]
    fn undo_brings_back_to_the_folder_page_that_changed() {
        let mut c = Controller::new(crate::example::library());
        let id = c.nav.profile.clone();
        // una cartella dentro la seconda pagina di un'altra
        c.command(Command::Goto { profile: id.clone(), page: 0, folders: dev(0) }, 0);
        c.command(Command::AddPage { profile: id.clone(), folder: Some("dev".into()) }, 10);
        let at = c.looking_at(&id);
        assert_eq!(at.folder, Some(FolderAt { id: "dev".into(), page: 1 }));
        c.command(Command::NewFolder { at: at.clone(), target: Target::Key(2), trigger: Gesture::Tap }, 20);
        press(&mut c, 2, 1000);
        let deep = [dev(1), vec![FolderAt { id: "cartella-1".into(), page: 0 }]].concat();
        assert_eq!(c.nav.folders, deep);

        // la strada per arrivarci resta, annullando nella cartella aperta
        let inside = c.looking_at(&id);
        c.command(Command::Edit { at: inside, target: Target::Key(4), change: Change::Title("X".into()) }, 2000);
        c.command(Command::Undo, 3000);
        assert_eq!(c.nav.folders, deep);
        // «Indietro» torna alla pagina da cui si era entrati
        press(&mut c, 0, 4000);
        assert_eq!(c.nav.folders, dev(1));
        c.command(Command::Goto { profile: id.clone(), page: 0, folders: dev(0) }, 5000);
        c.command(Command::Undo, 6000);
        assert_eq!(c.nav.folders, dev(1), "si vede dove è cambiato");
        assert!(c.nav.keys(&c.library)[2].is_none());
    }

    #[test]
    fn timers_on_two_pages_of_a_folder_are_independent() {
        let mut c = with_timer("");
        let id = c.nav.profile.clone();
        let timer = c.nav.keys(&c.library)[1].cloned();
        let profile = c.library.profiles.iter_mut().find(|p| p.id == id).unwrap();
        let page = crate::model::FolderPage { keys: std::array::from_fn(|i| if i == 1 { timer.clone() } else { None }), wall: None };
        profile.folders.get_mut("dev").unwrap().pages = vec![page.clone(), page];
        let running = |c: &Controller| c.timers()[1].clone();
        let still = {
            c.command(Command::Goto { profile: id.clone(), page: 0, folders: dev(0) }, 0);
            running(&c)
        };
        press(&mut c, 1, 1000);
        c.tick(5000);
        assert_ne!(running(&c), still, "quello premuto va");
        c.command(Command::Goto { profile: id.clone(), page: 0, folders: dev(1) }, 6000);
        assert_eq!(running(&c), still, "quello dell'altra pagina è fermo");
        // continua anche mentre si guarda altrove, e un cambio di pagina non lo ferma
        c.tick(7000);
        c.command(Command::Goto { profile: id, page: 0, folders: dev(0) }, 8000);
        assert_ne!(running(&c), still);
    }
}
