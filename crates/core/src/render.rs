//! Disegno di un tasto: compone un SVG e lo trasforma in un'immagine quadrata RGB.
//! La rotazione per il display la applica il driver al momento dell'invio.

use crate::lang::tr;
use crate::tf;
use std::{
    borrow::Cow,
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

use base64::Engine;
use image::RgbImage;
use resvg::{tiny_skia, usvg};

use crate::{
    icons, import,
    model::{wall_color, Action, ImageFit, Key, TitlePosition, WALL_EMBLEM},
};
use crate::claude::Sessions;
use crate::orbital::{self, Count, Problem};
use crate::tapo;
use crate::timer;
use crate::spotify;

/// Il disegno è su una griglia 64×64, poi scalata alla dimensione richiesta.
const GRID: f32 = 64.0;
const MAX_TITLE: usize = 10;
/// Sfondo di un tasto con icona e senza un colore scelto.
const DEFAULT_COLOR: &str = "#1E2230";

/// La cartellina nel quadratino in basso a destra: a tratto, si legge anche così piccola.
const BADGE_FOLDER: &str = r##"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"##;

/// Il brano in ascolto, per il tasto che lo mostra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// La copertina com'è arrivata da Windows (JPEG o PNG).
    pub cover: Option<Arc<Vec<u8>>>,
}

/// Il momento da scrivere sui tasti con l'orologio, preso dal computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub hour: u8,
    pub minute: u8,
    /// 0 = domenica.
    pub weekday: u8,
    pub day: u8,
    /// 1-12.
    pub month: u8,
}

impl Moment {
    /// L'ora («09:05») e la data («ven 11 dic»).
    fn text(&self) -> (String, String) {
        let days: [&str; 7] = if crate::lang::english() { ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] } else { ["dom", "lun", "mar", "mer", "gio", "ven", "sab"] };
        let months: [&str; 12] = if crate::lang::english() { ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"] } else { ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"] };
        let day = days[usize::from(self.weekday) % 7];
        let month = months[usize::from(self.month.clamp(1, 12)) - 1];
        (format!("{:02}:{:02}", self.hour, self.minute), format!("{day} {} {month}", self.day))
    }
}

/// Elementi sopra il contenuto del tasto.
#[derive(Debug, Clone, Default)]
pub struct Overlay {
    /// Simbolo cartella in basso a destra.
    pub folder_badge: bool,
    /// Per l'indicatore di pagina: quella mostrata (da 1) e quante sono.
    pub page: Option<(usize, usize)>,
    /// L'interruttore del tasto è acceso.
    pub on: bool,
    /// L'azione del tasto è di un plugin spento.
    pub off: bool,
    /// Sfondo unico e posto del tasto (0-5): se ne disegna la porzione.
    pub wall: Option<(String, usize)>,
    /// Per un timer: come sta andando.
    pub timer: Option<crate::timer::Face>,
}

/// I 6 display stanno su una tela più grande di loro: tra l'uno e l'altro c'è dello spazio, e
/// l'immagine deve continuare come se passasse dietro. Misure in lati di un display.
const WALL_GAP: (f32, f32) = (0.2645, 0.21);
const EMBLEM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 427 268"><rect width="427" height="268" fill="#030304"/><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FF4D3D"/><stop offset="1" stop-color="#FF9F38"/></linearGradient></defs><g fill="none" stroke="url(#g)" stroke-linecap="round"><circle cx="213" cy="134" r="104" stroke-width="22" stroke-dasharray="470 184" transform="rotate(128 213 134)"/><circle cx="213" cy="134" r="62" stroke-width="18" stroke-dasharray="250 140" transform="rotate(310 213 134)"/></g><circle cx="213" cy="134" r="20" fill="#E9EBF1"/><rect x="206" y="12" width="14" height="44" rx="7" fill="#FF9F38"/></svg>"##;
/// Il puntino verde in alto a destra: l'app del tasto è aperta.
const RUNNING_DOT: &str = r##"<circle cx="54" cy="10" r="6.2" fill="#000" fill-opacity="0.55"/><circle cx="54" cy="10" r="4.6" fill="#3DDC84"/>"##;
const MUTED_COLOR: &str = "#A3262A";
/// Sopra un tasto di un plugin spento: scurito, con scritto perché non fa niente.
const OFF_VEIL: &str = r##"<rect width="64" height="64" fill="#000" fill-opacity="0.66"/><rect x="11" y="24" width="42" height="16" rx="8" fill="#000" fill-opacity="0.8"/><text x="32" y="35.5" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="600" font-size="9.5" fill="#c9cfdd">Spento</text>"##;
/// Contorno scuro di scritte e icone, per leggerle sopra qualsiasi sfondo.
const HALO: &str = r##" paint-order="stroke" stroke="#000" stroke-opacity="0.65" stroke-width="2.6" stroke-linejoin="round""##;

/// Lo sfondo intero alla misura di display di lato `size`.
type Walls = Mutex<HashMap<(String, u32), Arc<image::RgbaImage>>>;

/// Quanti sfondi interi si tengono pronti: quello in vista serve in tre misure.
const WALLS_KEPT: usize = 12;
/// Quanta memoria possono occupare le immagini pronte: una dell'app ne prende al più 256 KB.
const PICTURES_KEPT: usize = 24 * 1024 * 1024;
/// Lato delle immagini piccole, come quella accanto al nome di un profilo.
const THUMBNAIL: u32 = 72;

/// Un'immagine dell'utente pronta da mettere nel disegno.
pub(crate) struct Picture {
    content: Content,
    /// Riquadro pieno: non ha bisogno di margine.
    pub(crate) tile: bool,
    /// Per la finestra, preparate solo se le chiede: intera e piccola.
    whole: OnceLock<String>,
    small: OnceLock<String>,
    /// Già ridotta alle misure usate nei disegni: larghezza, altezza e se riempie.
    placed: Mutex<HashMap<(u32, u32, bool), Arc<Placed>>>,
}

enum Content {
    /// I punti, per ridurli alla misura giusta.
    Raster(image::RgbaImage),
    /// Un SVG si disegna nitido da sé: basta il suo indirizzo `data:`.
    Svg(String),
}

/// Un'immagine ridotta: quanto è grande in punti e il suo indirizzo `data:`.
struct Placed {
    size: (u32, u32),
    uri: String,
}

impl Picture {
    fn new(content: Content, tile: bool) -> Self {
        Self { content, tile, whole: OnceLock::new(), small: OnceLock::new(), placed: Mutex::default() }
    }

    /// Quanta memoria occupa, più o meno.
    fn weight(&self) -> usize {
        match &self.content {
            Content::Raster(raster) => raster.as_raw().len(),
            Content::Svg(uri) => uri.len(),
        }
    }

    /// L'immagine intera come indirizzo `data:`.
    pub(crate) fn uri(&self) -> &str {
        match &self.content {
            Content::Svg(uri) => uri,
            Content::Raster(raster) => self.whole.get_or_init(|| png_uri(raster).unwrap_or_default()),
        }
    }

    /// Come `uri`, ma piccola: per le icone della finestra.
    pub(crate) fn thumbnail(&self) -> &str {
        match &self.content {
            Content::Raster(raster) if raster.width().max(raster.height()) > THUMBNAIL => self.small.get_or_init(|| {
                let ratio = THUMBNAIL as f32 / raster.width().max(raster.height()) as f32;
                let side = |side: u32| (side as f32 * ratio).round().max(1.0) as u32;
                png_uri(&resized(raster, side(raster.width()), side(raster.height()))).unwrap_or_default()
            }),
            _ => self.uri(),
        }
    }
}

fn png_uri(picture: &image::RgbaImage) -> Option<String> {
    let mut png = Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png.get_ref())))
}

pub struct Renderer {
    pub(crate) options: usvg::Options<'static>,
    images_dir: PathBuf,
    /// Colore di ogni immagine, calcolato una volta: il nome del file dipende dal contenuto.
    colors: Mutex<HashMap<String, [u8; 3]>>,
    /// L'uscita audio in uso: id e icona del suo genere.
    output: Mutex<Option<(String, String)>>,
    walls: Walls,
    /// Le immagini dell'utente già lette: il nome del file dipende dal contenuto.
    pictures: Mutex<HashMap<String, Arc<Picture>>>,
    /// Il microfono è silenziato.
    muted: Mutex<bool>,
    /// Le app dei tasti che sono aperte, come sono salvate nei tasti.
    open_apps: Mutex<std::collections::HashSet<String>>,
    /// L'ultima lettura dello stato del computer.
    stats: Mutex<Option<crate::pcstats::Stats>>,
    /// L'ultima risposta di ogni indirizzo controllato.
    servers: Mutex<std::collections::HashMap<String, crate::web::Reply>>,
    /// L'esito di una richiesta appena fatta, e quando.
    flashes: Mutex<std::collections::HashMap<String, (crate::web::Reply, std::time::Instant)>>,
    /// Ora e data per i tasti con l'orologio.
    time: Mutex<Option<(String, String)>>,
    /// Il brano per i tasti «In ascolto».
    playing: Mutex<Option<NowPlaying>>,
    /// Cosa si è saputo delle prese Tapo, per MAC.
    plugs: Mutex<HashMap<String, tapo::Reading>>,
    /// I conteggi per i tasti di Orbital; `None`: non ancora chiesti.
    orbital: Mutex<Option<orbital::Status>>,
    /// Le sessioni di Claude; `None`: Claude Code non è collegato.
    claude: Mutex<Option<Sessions>>,
    /// Casuale e ripeti di Spotify; `None`: Spotify non c'è.
    spotify: Mutex<Option<spotify::State>>,
}

impl Renderer {
    pub fn new(images_dir: impl Into<PathBuf>) -> Self {
        let mut options = usvg::Options::default();
        let db = Arc::make_mut(&mut options.fontdb);
        db.load_system_fonts();
        // Anteprime da WSL: usa i font di Windows, come sul PC vero.
        if cfg!(target_os = "linux") && std::path::Path::new("/mnt/c/Windows/Fonts").is_dir() {
            for file in ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf"] {
                let _ = db.load_font_file(format!("/mnt/c/Windows/Fonts/{file}"));
            }
        }
        db.set_sans_serif_family("Segoe UI");
        Self { options, images_dir: images_dir.into(), colors: Mutex::default(), output: Mutex::default(), walls: Mutex::default(), pictures: Mutex::default(), muted: Mutex::default(), open_apps: Mutex::default(), stats: Mutex::default(), servers: Mutex::default(), flashes: Mutex::default(), time: Mutex::default(), playing: Mutex::default(), orbital: Mutex::default(), claude: Mutex::default(), spotify: Mutex::default(), plugs: Mutex::default() }
    }

    /// Immagine `size`×`size` del tasto; `None` è un tasto libero (nero).
    /// Segna l'uscita audio in uso (id e icona). `true` se è cambiata e i tasti vanno ridisegnati.
    pub fn set_output(&self, output: Option<(String, String)>) -> bool {
        let mut current = self.output.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *current != output;
        *current = output;
        changed
    }

    /// Segna se il microfono è silenziato (`None`: non si sa). `true` se cambia.
    pub fn set_microphone(&self, muted: Option<bool>) -> bool {
        let muted = muted == Some(true);
        let mut current = self.muted.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *current != muted;
        *current = muted;
        changed
    }

    /// Segna quali app sono aperte. `true` se è cambiato qualcosa.
    pub fn set_open_apps(&self, open: impl IntoIterator<Item = String>) -> bool {
        let open: std::collections::HashSet<String> = open.into_iter().collect();
        let mut current = self.open_apps.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *current != open;
        *current = open;
        changed
    }

    /// Segna lo stato del computer. `true` se cambia quello che i tasti mostrano.
    pub fn set_stats(&self, stats: Option<crate::pcstats::Stats>) -> bool {
        let stats = stats.map(crate::pcstats::Stats::coarse);
        let mut current = self.stats.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *current != stats;
        *current = stats;
        changed
    }

    /// Segna cosa ha risposto un indirizzo controllato. `true` se cambia quello che si vede.
    pub fn set_server(&self, url: &str, reply: crate::web::Reply) -> bool {
        let mut servers = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        servers.insert(url.to_string(), reply.clone()).as_ref() != Some(&reply)
    }

    /// Mostra per un attimo l'esito di una richiesta fatta da un tasto.
    pub fn set_flash(&self, url: &str, reply: crate::web::Reply) {
        self.flashes.lock().unwrap_or_else(|e| e.into_inner()).insert(url.to_string(), (reply, std::time::Instant::now()));
    }

    /// Toglie gli esiti scaduti. `true` se ce n'era qualcuno: i tasti vanno ridisegnati.
    pub fn expire_flashes(&self) -> bool {
        let wait = std::time::Duration::from_millis(crate::web::FLASH_MS);
        let mut flashes = self.flashes.lock().unwrap_or_else(|e| e.into_inner());
        let before = flashes.len();
        flashes.retain(|_, (_, at)| at.elapsed() < wait);
        flashes.len() != before
    }

    fn flash(&self, url: &str) -> Option<crate::web::Reply> {
        let wait = std::time::Duration::from_millis(crate::web::FLASH_MS);
        self.flashes.lock().unwrap_or_else(|e| e.into_inner()).get(url).filter(|(_, at)| at.elapsed() < wait).map(|(reply, _)| reply.clone())
    }

    fn is_open(&self, key: &Key) -> bool {
        matches!(&key.action, Action::OpenApp { path, show_running: true, .. } if self.open_apps.lock().unwrap_or_else(|e| e.into_inner()).contains(path))
    }

    fn silenced(&self, key: Option<&Key>) -> bool {
        key.is_some_and(|k| k.action == Action::Microphone) && *self.muted.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Segna che ore sono. `true` se sui tasti con l'orologio cambia qualcosa.
    pub fn set_time(&self, moment: Option<Moment>) -> bool {
        let text = moment.map(|m| m.text());
        let mut current = self.time.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *current != text;
        *current = text;
        changed
    }

    /// Segna cosa si sta ascoltando. `true` se cambia.
    pub fn set_now_playing(&self, found: Option<NowPlaying>) -> bool {
        let mut current = self.playing.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *current != found;
        *current = found;
        changed
    }

    /// Segna cosa ha risposto Orbital. `true` se cambia.
    pub fn set_orbital(&self, status: Option<orbital::Status>) -> bool {
        let mut current = self.orbital.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *current != status;
        *current = status;
        changed
    }

    /// Segna com'è una presa Tapo. `true` se cambia.
    pub fn set_tapo(&self, plug: &str, reading: tapo::Reading) -> bool {
        let mut current = self.plugs.lock().unwrap_or_else(|e| e.into_inner());
        current.insert(plug.to_string(), reading.clone()) != Some(reading)
    }

    /// Cambiato l'account: quello che si sapeva delle prese non vale più.
    pub fn forget_tapo(&self) {
        self.plugs.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Segna le sessioni di Claude. `true` se cambia.
    pub fn set_claude(&self, sessions: Option<Sessions>) -> bool {
        let mut current = self.claude.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *current != sessions;
        *current = sessions;
        changed
    }

    /// Segna cosa dice Spotify. `true` se cambia.
    pub fn set_spotify(&self, state: Option<spotify::State>) -> bool {
        let mut current = self.spotify.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *current != state;
        *current = state;
        changed
    }

    /// Il tasto come si vede: se col tocco cambia uscita audio, porta l'icona di quella in uso
    /// (un'immagine propria resta).
    fn face<'a>(&self, key: Option<&'a Key>, on: bool) -> Option<Cow<'a, Key>> {
        let key = key?;
        if let (true, Action::Toggle { title, icon, color, .. }) = (on, &key.action) {
            return Some(Cow::Owned(Key {
                title: if title.is_empty() { key.title.clone() } else { title.clone() },
                // un'icona scelta per l'acceso prende il posto dell'immagine
                image: if icon.is_some() { None } else { key.image.clone() },
                icon: icon.clone().or_else(|| key.icon.clone()),
                color: color.clone().or_else(|| key.color.clone()),
                ..key.clone()
            }));
        }
        if self.silenced(Some(key)) {
            // lo stato si deve vedere sempre, anche sopra un'immagine propria
            return Some(Cow::Owned(Key {
                title: tr("Muto", "Muted").into(),
                image: None,
                icon: Some("micoff".into()),
                color: Some(MUTED_COLOR.into()),
                ..key.clone()
            }));
        }
        let current = self.output.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match (&key.action, current) {
            (Action::SwitchAudioOutput { icons, .. }, Some((id, kind))) if key.image.is_none() => {
                Some(Cow::Owned(Key { icon: Some(icons.get(&id).cloned().unwrap_or(kind)), ..key.clone() }))
            }
            _ => Some(Cow::Borrowed(key)),
        }
    }

    pub fn key(&self, key: Option<&Key>, overlay: &Overlay, size: u32) -> RgbImage {
        let face = self.face(key, overlay.on);
        let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("dimensione non nulla");
        let tile = overlay.wall.as_ref().and_then(|(wall, slot)| self.wall_tile(wall, *slot, size));
        // lo sfondo va sotto a tutto; se la sua immagine non c'è più il tasto si disegna come sempre
        let mut overlay = overlay.clone();
        // il microfono muto tinge il tasto come un interruttore acceso
        overlay.on |= self.silenced(key);
        match &tile {
            Some(tile) => pixmap.data_mut().copy_from_slice(tile.as_raw()),
            None => overlay.wall = None,
        }
        let svg = self.svg(face.as_deref(), &overlay, size as f32 / GRID);
        self.paint(&mut pixmap, &svg);
        opaque(&pixmap)
    }

    /// La parte del tasto `slot` dell'orologio a tutto dispositivo (il salvaschermo): sopra ore, due
    /// punti e minuti, sotto giorno della settimana, numero e mese.
    pub fn clock_tile(&self, slot: usize, size: u32) -> RgbImage {
        let (time, date) = self.time.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
        let (hour, minute) = time.split_once(':').unwrap_or(("--", "--"));
        let mut words = date.split_whitespace();
        let (weekday, day, month) = (words.next().unwrap_or(""), words.next().unwrap_or(""), words.next().unwrap_or(""));
        let text = |y: u32, font: u32, color: &str, value: &str| {
            format!(r##"<text x="32" y="{y}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="600" font-size="{font}" fill="{color}">{}</text>"##, escape(value))
        };
        let content = match slot {
            0 => text(45, 36, "#fff", hour),
            1 => r##"<circle cx="32" cy="24" r="4" fill="#fff"/><circle cx="32" cy="42" r="4" fill="#fff"/>"##.to_string(),
            2 => text(45, 36, "#fff", minute),
            3 => text(39, 20, "#8b93a7", weekday),
            4 => text(43, 30, "#fff", day),
            _ => text(39, 20, "#8b93a7", month),
        };
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">{content}</svg>"##);
        let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("dimensione non nulla");
        pixmap.fill(tiny_skia::Color::BLACK);
        self.paint(&mut pixmap, &svg);
        opaque(&pixmap)
    }

    fn paint(&self, pixmap: &mut tiny_skia::Pixmap, svg: &str) {
        match usvg::Tree::from_str(svg, &self.options) {
            Ok(tree) => {
                let scale = pixmap.width() as f32 / GRID;
                resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
            }
            Err(e) => eprintln!("disegno del tasto non riuscito: {e}"),
        }
    }

    /// `pixels`: quanti punti vale un'unità del disegno.
    fn svg(&self, key: Option<&Key>, overlay: &Overlay, pixels: f32) -> String {
        let walled = overlay.wall.is_some();
        let halo = if walled { HALO } else { "" };
        let mut s = String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">"##);
        if !walled {
            s.push_str(r##"<rect width="64" height="64" fill="#000"/>"##);
        }
        let Some(key) = key else {
            s.push_str("</svg>");
            return s;
        };

        if let Action::NowPlaying { cover_only } = key.action {
            let playing = self.playing.lock().unwrap_or_else(|e| e.into_inner()).clone();
            // senza niente in ascolto un tasto con un'immagine sua resta com'è
            if playing.is_some() || key.image.is_none() {
                s.push_str(&now_playing(playing.as_ref(), cover_only, walled, pixels));
                if overlay.folder_badge {
                    s.push_str(&folder_badge());
                }
                s.push_str("</svg>");
                return s;
            }
        }

        if let Action::Spotify { op, .. } = key.action
            && op.shows_state()
            && !overlay.off
        {
            let state = *self.spotify.lock().unwrap_or_else(|e| e.into_inner());
            s.push_str(&spotify_face(op, state, walled));
            if overlay.folder_badge {
                s.push_str(&folder_badge());
            }
            s.push_str("</svg>");
            return s;
        }

        if key.action == Action::Claude && !overlay.off {
            let sessions = *self.claude.lock().unwrap_or_else(|e| e.into_inner());
            s.push_str(&claude_face(sessions, walled));
            if overlay.folder_badge {
                s.push_str(&folder_badge());
            }
            s.push_str("</svg>");
            return s;
        }

        if let Action::Tapo { plug, name, watts, .. } = &key.action
            && !overlay.off
        {
            let reading = self.plugs.lock().unwrap_or_else(|e| e.into_inner()).get(plug).cloned();
            let title = if key.title.is_empty() { name } else { &key.title };
            s.push_str(&tapo_face(reading.as_ref(), plug, title, key.icon.as_deref().unwrap_or("plug"), *watts, walled));
            if overlay.folder_badge {
                s.push_str(&folder_badge());
            }
            s.push_str("</svg>");
            return s;
        }

        if let Action::Orbital { show } = key.action
            && !overlay.off
        {
            let status = self.orbital.lock().unwrap_or_else(|e| e.into_inner()).clone();
            s.push_str(&orbital_face(status.as_ref(), show, walled));
            if overlay.folder_badge {
                s.push_str(&folder_badge());
            }
            s.push_str("</svg>");
            return s;
        }

        if let Action::Timer { .. } = key.action {
            let face = overlay.timer.clone().or_else(|| timer::of(&key.action).map(|(spec, _)| timer::Run::default().face(spec, 0)));
            if let Some(face) = face {
                s.push_str(&timer_face(&face, &shorten(&key.title), key.color.as_deref().unwrap_or(DEFAULT_COLOR), walled));
                if overlay.folder_badge {
                    s.push_str(&folder_badge());
                }
                s.push_str("</svg>");
                return s;
            }
        }

        // l'esito di una richiesta appena fatta prende il posto del tasto per un paio di secondi
        if let Action::WebRequest { url, .. } = &key.action
            && let Some(reply) = self.flash(url)
        {
            s.push_str(&web_face(&crate::web::flash_face(&reply), &shorten(&key.title), key.color.as_deref().unwrap_or(DEFAULT_COLOR), walled, false));
            s.push_str("</svg>");
            return s;
        }
        if let Action::ServerStatus { url, .. } = &key.action {
            let reply = self.servers.lock().unwrap_or_else(|e| e.into_inner()).get(url).cloned();
            let name = if key.title.is_empty() && !crate::web::blank(url) { crate::web::host(url) } else { key.title.clone() };
            let face = if crate::web::blank(url) { crate::web::blank_face() } else { crate::web::server_face(reply.as_ref()) };
            s.push_str(&web_face(&face, &shorten(&name), key.color.as_deref().unwrap_or(DEFAULT_COLOR), walled, true));
            if overlay.folder_badge {
                s.push_str(&folder_badge());
            }
            s.push_str("</svg>");
            return s;
        }
        if let Action::PcStatus { metric } = key.action {
            let stats = *self.stats.lock().unwrap_or_else(|e| e.into_inner());
            s.push_str(&pc_face(&crate::pcstats::face(metric, stats), &shorten(&key.title), key.color.as_deref().unwrap_or(DEFAULT_COLOR), walled));
            if overlay.folder_badge {
                s.push_str(&folder_badge());
            }
            s.push_str("</svg>");
            return s;
        }

        // con l'orologio, al posto del titolo che manca c'è la data
        let clock = matches!(key.action, Action::Clock)
            .then(|| self.time.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| ("--:--".into(), String::new())));
        let title = shorten(&key.title);
        let title = match &clock {
            Some((_, date)) if title.is_empty() => date.clone(),
            // le due frecce da sole non dicono di quanto si salta
            _ if title.is_empty() => match key.action {
                Action::Spotify { op: spotify::Op::Back, .. } => format!("-{} s", spotify::SEEK_SECONDS),
                Action::Spotify { op: spotify::Op::Forward, .. } => format!("+{} s", spotify::SEEK_SECONDS),
                _ => title,
            },
            _ => title,
        };
        let position = if title.is_empty() { TitlePosition::Hidden } else { key.title_position };
        // l'indicatore di pagina e l'orologio scrivono al posto dell'icona
        let number = clock.map(|(time, _)| time).or_else(|| overlay.page.map(|(page, pages)| format!("{page}/{pages}")));

        if let Some(picture) = key.image.as_deref().and_then(|name| self.picture(name)) {
            // il colore, se scelto, si vede intorno e dietro le parti trasparenti: pieno, senza
            // sfumatura, così può essere esattamente quello del logo
            if let Some(color) = key.color.as_deref().filter(|_| !walled) {
                s.push_str(&solid(parse_color(color)));
            }
            s.push_str(&place(&picture, key, position, pixels));
        } else {
            if !walled {
                s.push_str(&background(key.color.as_deref().unwrap_or(DEFAULT_COLOR)));
            } else if let Some(color) = key.color.as_deref().filter(|_| overlay.on) {
                // un interruttore acceso si deve riconoscere anche sopra lo sfondo
                s.push_str(&format!(r##"<rect width="64" height="64" fill="{}" fill-opacity="0.6"/>"##, hex(parse_color(color))));
            }
            if let Some(markup) = key.icon.as_deref().and_then(icons::markup).filter(|_| number.is_none()) {
                let (size, y) = match position {
                    TitlePosition::Hidden => (34.0, 15.0),
                    TitlePosition::Bottom => (28.0, 12.0),
                    TitlePosition::Top => (28.0, 23.0),
                };
                if walled {
                    s.push_str(&icon_halo(markup, (GRID - size) / 2.0, y, size));
                }
                s.push_str(&icon(markup, (GRID - size) / 2.0, y, size, 1.8));
            }
        }

        if let Some(number) = number {
            let middle = match position {
                TitlePosition::Hidden => 32,
                TitlePosition::Bottom => 25,
                TitlePosition::Top => 40,
            };
            let size = match number.len() {
                0..=3 => 24,
                _ if number.contains(':') => 21,
                _ => 18,
            };
            if key.image.is_some() {
                s.push_str(&format!(r##"<rect x="4" y="{}" width="56" height="28" rx="8" fill="#000" fill-opacity="0.62"/>"##, middle - 14));
            }
            s.push_str(&format!(
                r##"<text x="32" y="{}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="600" font-size="{size}" fill="#fff"{halo}>{number}</text>"##,
                middle + size / 3
            ));
        }

        if position != TitlePosition::Hidden {
            let y = if position == TitlePosition::Top { 14 } else { 55 };
            // con il simbolo cartella il titolo in basso si sposta a sinistra e si stringe
            let beside_badge = overlay.folder_badge && position == TitlePosition::Bottom;
            let x = if beside_badge { 23 } else { 32 };
            let length = title.chars().count();
            let font = match (beside_badge, length) {
                (true, 9..) => 8.0,
                (true, _) => 9.0,
                (false, 11..) => 8.5,
                _ => 9.5,
            };
            s.push_str(&format!(
                r##"<text x="{x}" y="{y}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="600" font-size="{font}" fill="#fff"{halo}>{}</text>"##,
                escape(&title)
            ));
        }

        if overlay.folder_badge {
            s.push_str(&folder_badge());
        }
        if self.is_open(key) && !overlay.off {
            s.push_str(RUNNING_DOT);
        }
        if overlay.off {
            s.push_str(OFF_VEIL);
        }
        s.push_str("</svg>");
        s
    }

    /// La porzione di sfondo del tasto `slot`, opaca; `None` se l'immagine non si legge.
    fn wall_tile(&self, wall: &str, slot: usize, size: u32) -> Option<image::RgbaImage> {
        let canvas = self.wall(wall, size)?;
        let at = |index: usize, gap: f32| (index as f32 * (1.0 + gap) * size as f32).round() as u32;
        let (x, y) = (at(slot % 3, WALL_GAP.0), at(slot / 3, WALL_GAP.1));
        let mut tile = image::imageops::crop_imm(&*canvas, x, y, size, size).to_image();
        // il fondo è nero: dove l'immagine è trasparente resta quello
        for p in tile.pixels_mut() {
            let alpha = u16::from(p[3]);
            for i in 0..3 {
                p[i] = (u16::from(p[i]) * alpha / 255) as u8;
            }
            p[3] = 255;
        }
        (tile.dimensions() == (size, size)).then_some(tile)
    }

    fn wall(&self, wall: &str, size: u32) -> Option<Arc<image::RgbaImage>> {
        // una tinta unita si fa in un attimo: tenerle tutte riempirebbe la memoria mentre si trascina il
        // selettore del colore
        if let Some([r, g, b]) = wall_color(wall) {
            let (width, height) = wall_size(size);
            return Some(Arc::new(image::RgbaImage::from_pixel(width, height, image::Rgba([r, g, b, 255]))));
        }
        let key = (wall.to_string(), size);
        if let Some(canvas) = self.walls.lock().ok()?.get(&key) {
            return Some(canvas.clone());
        }
        let (width, height) = wall_size(size);
        let canvas = if wall == WALL_EMBLEM {
            let tree = usvg::Tree::from_str(EMBLEM, &self.options).ok()?;
            let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
            let scale = (width as f32 / tree.size().width()).max(height as f32 / tree.size().height());
            resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
            image::RgbaImage::from_raw(width, height, pixmap.take())?
        } else {
            let picture = image::load_from_memory(&import::read(&self.images_dir, wall)?).ok()?;
            picture.resize_to_fill(width, height, image::imageops::FilterType::Triangle).into_rgba8()
        };
        let canvas = Arc::new(canvas);
        let mut walls = self.walls.lock().ok()?;
        if walls.len() >= WALLS_KEPT {
            walls.clear();
        }
        walls.insert(key, canvas.clone());
        Some(canvas)
    }

    /// Il colore di un tasto libero con lo sfondo unico, per le miniature.
    pub(crate) fn wall_swatch(&self, wall: &str, slot: usize) -> Option<String> {
        let tile = self.wall_tile(wall, slot, 16)?;
        Some(hex(main_color(&tile).unwrap_or([0, 0, 0])))
    }

    /// Il colore che riassume un tasto, per le miniature delle pagine (`#RRGGBB`).
    pub(crate) fn swatch(&self, key: Option<&Key>) -> String {
        let Some(key) = key else { return hex([0, 0, 0]) };
        let chosen = key.color.as_deref();
        let image = key.image.as_deref().filter(|_| chosen.is_none() || key.image_fit == ImageFit::Fill);
        match image.and_then(|name| self.image_color(name)) {
            Some(color) => hex(color),
            None => hex(parse_color(chosen.unwrap_or(DEFAULT_COLOR))),
        }
    }

    fn image_color(&self, name: &str) -> Option<[u8; 3]> {
        if let Some(color) = self.colors.lock().ok()?.get(name) {
            return Some(*color);
        }
        let bytes = import::read(&self.images_dir, name)?;
        let color = main_color(&image::load_from_memory(&bytes).ok()?.thumbnail(32, 32).into_rgba8())?;
        self.colors.lock().ok()?.insert(name.to_string(), color);
        Some(color)
    }

    /// I file sono cambiati a mano: le immagini si rileggono.
    pub fn forget_pictures(&self) {
        self.pictures.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.colors.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.walls.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Immagine dell'utente, senza bordi vuoti. Si legge una volta: leggerla e prepararla a ogni disegno
    /// era quasi tutto il tempo di un tasto.
    pub(crate) fn picture(&self, name: &str) -> Option<Arc<Picture>> {
        if let Some(picture) = self.pictures.lock().ok()?.get(name) {
            return Some(picture.clone());
        }
        // una che manca non si segna: potrebbe arrivare
        let picture = Arc::new(self.read_picture(name)?);
        let mut pictures = self.pictures.lock().ok()?;
        if pictures.values().map(|p| p.weight()).sum::<usize>() + picture.weight() > PICTURES_KEPT {
            pictures.clear();
        }
        pictures.insert(name.to_string(), picture.clone());
        Some(picture)
    }

    fn read_picture(&self, name: &str) -> Option<Picture> {
        let bytes = import::read(&self.images_dir, name)?;
        match Path::new(name).extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "png" | "jpg" | "jpeg" => {
                let trimmed = import::trim(image::load_from_memory(&bytes).ok()?.into_rgba8())?;
                let tile = import::is_tile(&trimmed);
                Some(Picture::new(Content::Raster(trimmed), tile))
            }
            "svg" => {
                let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
                Some(Picture::new(Content::Svg(format!("data:image/svg+xml;base64,{data}")), false))
            },
            _ => None,
        }
    }
}

/// L'immagine nel tasto, secondo l'adattamento scelto.
fn place(picture: &Picture, key: &Key, position: TitlePosition, pixels: f32) -> String {
    if key.image_fit == ImageFit::Fill {
        let mut s = image_tag(picture, (0.0, 0.0, GRID, GRID), pixels, true);
        if position != TitlePosition::Hidden {
            // fascia scura per leggere il titolo sopra la foto
            let y = if position == TitlePosition::Top { 0 } else { 46 };
            s.push_str(&format!(r##"<rect y="{y}" width="64" height="18" fill="#000" fill-opacity="0.6"/>"##));
        }
        return s;
    }
    // intera: lo spazio che il titolo lascia libero, con un margine per i loghi sagomati
    let (top, height) = match position {
        TitlePosition::Hidden => (0.0, GRID),
        TitlePosition::Bottom => (0.0, 46.0),
        TitlePosition::Top => (18.0, 46.0),
    };
    let margin = match (position, picture.tile) {
        (TitlePosition::Hidden, true) => 0.0,
        (TitlePosition::Hidden, false) => 4.0,
        _ => 3.0,
    };
    let scale = f32::from(key.image_size.unwrap_or(100).min(100)) / 100.0;
    let (w, h) = ((GRID - 2.0 * margin) * scale, (height - 2.0 * margin) * scale);
    let (x, y) = ((GRID - w) / 2.0, top + (height - h) / 2.0);
    image_tag(picture, (x, y, w, h), pixels, false)
}

/// L'immagine in `rect` (x, y, larghezza, altezza in unità del disegno): `cover` lo riempie e
/// ritaglia, altrimenti ci sta intera. I punti vengono ridotti qui, con un buon filtro, alla misura
/// esatta che occuperanno: lasciato a sé il disegno ne salta quasi tutti e un logo viene sgranato.
pub(crate) fn image_tag(picture: &Picture, rect: (f32, f32, f32, f32), pixels: f32, cover: bool) -> String {
    let (x, y, w, h) = rect;
    let raster = match &picture.content {
        Content::Raster(raster) => raster,
        Content::Svg(uri) => {
            let fit = if cover { "slice" } else { "meet" };
            return format!(r##"<image href="{uri}" x="{x}" y="{y}" width="{w}" height="{h}" preserveAspectRatio="xMidYMid {fit}"/>"##);
        }
    };
    // il riquadro in punti interi
    let (left, top) = ((x * pixels).round(), (y * pixels).round());
    let width = (((x + w) * pixels).round() - left).max(1.0);
    let height = (((y + h) * pixels).round() - top).max(1.0);
    let key = (width as u32, height as u32, cover);
    let mut placed = picture.placed.lock().unwrap_or_else(|e| e.into_inner());
    let known = placed.get(&key).cloned();
    let Some(small) = known.or_else(|| reduced(raster, width, height, cover).map(Arc::new)) else { return String::new() };
    // trascinando il cursore della grandezza le misure sono tante: contano le ultime
    if placed.len() >= 8 && !placed.contains_key(&key) {
        placed.clear();
    }
    placed.insert(key, small.clone());
    drop(placed);
    let left = left + ((width - small.size.0 as f32) / 2.0).floor();
    let top = top + ((height - small.size.1 as f32) / 2.0).floor();
    format!(
        r##"<image href="{}" x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none"/>"##,
        small.uri,
        left / pixels,
        top / pixels,
        small.size.0 as f32 / pixels,
        small.size.1 as f32 / pixels,
    )
}

/// Ridotta per un riquadro di `width`×`height` punti: `cover` lo riempie e ritaglia.
fn reduced(raster: &image::RgbaImage, width: f32, height: f32, cover: bool) -> Option<Placed> {
    let (across, down) = (width / raster.width() as f32, height / raster.height() as f32);
    let ratio = if cover { across.max(down) } else { across.min(down) };
    let size = |side: u32| (side as f32 * ratio).round().max(1.0) as u32;
    let mut small = resized(raster, size(raster.width()), size(raster.height()));
    if cover {
        let (w, h) = ((width as u32).min(small.width()), (height as u32).min(small.height()));
        small = image::imageops::crop_imm(&small, (small.width() - w) / 2, (small.height() - h) / 2, w, h).to_image();
    }
    Some(Placed { size: small.dimensions(), uri: png_uri(&small)? })
}

/// Le misure in punti dello sfondo intero, con display di lato `size`.
fn wall_size(size: u32) -> (u32, u32) {
    (((3.0 + 2.0 * WALL_GAP.0) * size as f32).ceil() as u32, ((2.0 + WALL_GAP.1) * size as f32).ceil() as u32)
}

/// Ridimensiona tenendo conto della trasparenza: i punti invisibili non devono sporcare i bordi.
fn resized(picture: &image::RgbaImage, width: u32, height: u32) -> image::RgbaImage {
    let mut weighted = picture.clone();
    for p in weighted.pixels_mut() {
        let alpha = u16::from(p[3]);
        for i in 0..3 {
            p[i] = (u16::from(p[i]) * alpha / 255) as u8;
        }
    }
    let mut out = image::imageops::resize(&weighted, width, height, image::imageops::FilterType::Lanczos3);
    for p in out.pixels_mut().filter(|p| p[3] > 0) {
        let alpha = u16::from(p[3]);
        for i in 0..3 {
            p[i] = (u16::from(p[i]) * 255 / alpha).min(255) as u8;
        }
    }
    out
}

fn folder_badge() -> String {
    let frame = r##"<rect x="45" y="45" width="17" height="17" rx="4.5" fill="#08090C" fill-opacity="0.72" stroke="#fff" stroke-opacity="0.22"/>"##;
    format!("{frame}{}", icon(BADGE_FOLDER, 48.0, 48.0, 11.0, 2.4))
}

/// La copertina ritagliata quadrata e ridotta ai punti del tasto (`side`): il motore del disegno da
/// sé la ridurrebbe male. `None` se non si legge.
fn cover_image(bytes: &[u8], side: u32) -> Option<String> {
    let small = image::load_from_memory(bytes).ok()?.resize_to_fill(side, side, image::imageops::FilterType::Lanczos3);
    let mut png = std::io::Cursor::new(Vec::new());
    small.write_to(&mut png, image::ImageFormat::Png).ok()?;
    let data = base64::engine::general_purpose::STANDARD.encode(png.get_ref());
    Some(format!(r##"<image href="data:image/png;base64,{data}" width="64" height="64"/>"##))
}

/// Il tasto «In ascolto», dentro il disegno di un tasto. La copertina riempie il tasto; senza
/// `cover_only` in basso, su una sfumatura, ci sono titolo e artista. `walled`: sotto c'è lo sfondo unico.
fn now_playing(found: Option<&NowPlaying>, cover_only: bool, walled: bool, pixels: f32) -> String {
    let line = |y: u32, size: f32, color: &str, weight: u32, halo: &str, value: &str| {
        format!(r##"<text x="32" y="{y}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="{weight}" font-size="{size}" fill="{color}"{halo}>{}</text>"##, escape(value))
    };
    let music = |x: f32, y: f32, size: f32| icons::markup("music").map(|markup| icon(markup, x, y, size, 1.8)).unwrap_or_default();
    let mut s = String::new();
    let Some(found) = found else {
        if !walled {
            s.push_str(&background("#1E2230"));
        }
        s.push_str(&format!(r##"<g opacity="0.55">{}</g>"##, music(18.0, 12.0, 28.0)));
        s.push_str(&line(55, 9.5, "#8b93a7", 600, if walled { HALO } else { "" }, tr("Silenzio", "Silence")));
        return s;
    };

    // il centro libero: con il testo in basso è un poco più in alto
    let middle = if cover_only { 32 } else { 24 };
    match found.cover.as_deref().and_then(|bytes| cover_image(bytes, (64.0 * pixels).round().max(1.0) as u32)) {
        Some(image) => s.push_str(&image),
        // qualche lettore non dà la copertina
        None => {
            s.push_str(r##"<rect width="64" height="64" fill="#2B3140"/>"##);
            let note = if cover_only { 35.0 } else { 28.0 };
            s.push_str(&music(32.0 - note / 2.0, middle as f32 - note / 2.0, note));
        }
    }
    if !found.playing {
        let (height, top) = (20, middle - 10);
        s.push_str(r##"<rect width="64" height="64" fill="#000" fill-opacity="0.55"/>"##);
        for left in [24, 34] {
            s.push_str(&format!(r##"<rect x="{left}" y="{top}" width="6" height="{height}" rx="1.5" fill="#fff"/>"##));
        }
    } else if cover_only {
        // tre barrette: sta suonando
        s.push_str(r##"<rect x="4" y="44" width="20" height="16" rx="4" fill="#000" fill-opacity="0.6"/>"##);
        for (left, top) in [(8.0, 50), (12.5, 47), (17.0, 52)] {
            s.push_str(&format!(r##"<rect x="{left}" y="{top}" width="3" height="{}" fill="#1ed760"/>"##, 57 - top));
        }
    }
    if !cover_only {
        // la sfumatura e il bordo scuro delle lettere: si legge anche su una copertina chiara
        s.push_str(r##"<linearGradient id="shade" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity="0"/><stop offset="0.45" stop-color="#000" stop-opacity="0.65"/><stop offset="1" stop-color="#000" stop-opacity="0.85"/></linearGradient><rect y="28" width="64" height="36" fill="url(#shade)"/>"##);
        // senza artista il titolo scende un poco, per stare al centro dello spazio
        let title = if found.title.is_empty() { &found.artist } else { &found.title };
        let alone = found.artist.is_empty() || found.title.is_empty();
        s.push_str(&line(if alone { 54 } else { 48 }, 9.5, "#fff", 600, HALO, &shorten(title)));
        if !alone {
            s.push_str(&line(59, 8.0, "#d5d9e3", 400, HALO, &shorten_to(&found.artist, 13)));
        }
    }
    s
}

/// Casuale o ripeti: verde se attivo, grigio se spento.
fn spotify_face(op: spotify::Op, state: Option<spotify::State>, walled: bool) -> String {
    let halo = if walled { HALO } else { "" };
    let text = |y: u32, size: f32, color: &str, weight: u32, value: &str| {
        format!(r##"<text x="32" y="{y}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="{weight}" font-size="{size}" fill="{color}"{halo}>{}</text>"##, escape(value))
    };
    let shuffle = op == spotify::Op::Shuffle;
    let name = if shuffle { tr("Casuale", "Shuffle") } else { tr("Ripeti", "Repeat") };
    let (on, detail) = match state {
        None => (false, tr("apri Spotify", "open Spotify")),
        Some(state) if shuffle => match state.shuffle {
            spotify::Shuffle::Off => (false, tr("spenta", "off")),
            spotify::Shuffle::On => (true, tr("attiva", "on")),
            spotify::Shuffle::Smart => (true, tr("intelligente", "smart")),
        },
        Some(state) => match state.repeat {
            spotify::Repeat::Off => (false, tr("spento", "off")),
            spotify::Repeat::All => (true, tr("tutto", "all")),
            spotify::Repeat::One => (true, tr("questo brano", "this track")),
        },
    };
    let picture = icons::markup(if shuffle { "shuffle" } else { "rotate" }).map(|markup| icon(markup, 18.0, 7.0, 28.0, 1.8)).unwrap_or_default();
    // la casuale intelligente si distingue a colpo d'occhio: viola, con la scintilla
    let smart = shuffle && state.is_some_and(|s| s.shuffle == spotify::Shuffle::Smart);
    let spark = smart.then(|| icons::markup("spark")).flatten().map(|markup| format!(r##"<g color="#c4a7ff">{}</g>"##, icon(markup, 46.0, 3.0, 15.0, 1.8))).unwrap_or_default();
    let back = if walled { String::new() } else { background(if smart { "#2b1d4f" } else if on { "#10301d" } else { "#1E2230" }) };
    let (picture, title, small) = if smart {
        (format!(r##"<g color="#c4a7ff">{picture}</g>{spark}"##), "#fff", "#c4a7ff")
    } else if on {
        (format!(r##"<g color="#1ED760">{picture}</g>"##), "#fff", "#8fe0ae")
    } else {
        (format!(r##"<g opacity="0.5">{picture}</g>"##), "#c9cfdd", "#8b93a7")
    };
    format!("{back}{picture}{}{}", text(47, 10.0, title, 600, name), text(58, 8.0, small, 400, detail))
}

/// Il tasto di un timer: il tempo grande al centro, sotto la barra di quanto ne è passato. Scaduto
/// diventa ambra e lampeggia; in pausa il tempo e la barra sono ambra.
fn timer_face(face: &timer::Face, title: &str, color: &str, walled: bool) -> String {
    use timer::Look;
    let halo = if walled { HALO } else { "" };
    let text = |y: f32, size: f32, color: &str, weight: u32, value: &str| {
        format!(r##"<text x="32" y="{y}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="{weight}" font-size="{size}" fill="{color}"{halo}>{}</text>"##, escape(value))
    };
    let (back, ink, bar) = match face.look {
        Look::Idle => (color, "#ffffff", ""),
        Look::Running => (color, "#ffffff", "#378ADD"),
        Look::Paused => (color, "#FAC775", "#EF9F27"),
        Look::Ringing { lit: true } => ("#7A4B06", "#FAC775", ""),
        Look::Ringing { lit: false } => (color, "#FAC775", ""),
    };
    let size = match face.time.chars().count() {
        0..=4 => 22.0,
        5 => 21.0,
        _ => 15.0,
    };
    let mut s = if walled { String::new() } else { background(back) };
    if walled && matches!(face.look, Look::Ringing { lit: true }) {
        s.push_str(r##"<rect width="64" height="64" fill="#7A4B06" fill-opacity="0.6"/>"##);
    }
    if face.top.is_empty() {
        s.push_str(&format!(r##"<g opacity="0.55">{}</g>"##, icons::markup("clock").map(|markup| icon(markup, 25.0, 4.0, 14.0, 1.8)).unwrap_or_default()));
    } else {
        s.push_str(&text(16.0, 9.5, "#c9cfdd", 600, &face.top));
    }
    s.push_str(&text(37.0, size, ink, 700, &face.time));
    if !bar.is_empty() {
        let width = 44.0 * face.progress;
        s.push_str(r##"<rect x="10" y="43" width="44" height="3.5" rx="1.75" fill="#000" fill-opacity="0.45"/>"##);
        s.push_str(&format!(r##"<rect x="10" y="43" width="{width}" height="3.5" rx="1.75" fill="{bar}"/>"##));
    }
    let below = if face.next.is_empty() { title } else { &face.next };
    if !below.is_empty() {
        s.push_str(&text(57.0, 9.5, "#c9cfdd", 600, below));
    }
    s
}

/// Un tasto di stato web: verde se risponde, rosso se no; grigio finché non si sa.
fn web_face(face: &crate::web::Face, title: &str, color: &str, walled: bool, status: bool) -> String {
    let halo = if walled { HALO } else { "" };
    let text = |y: f32, size: f32, ink: &str, weight: u32, value: &str| {
        format!(r##"<text x="32" y="{y}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="{weight}" font-size="{size}" fill="{ink}"{halo}>{}</text>"##, escape(value))
    };
    let (back, ink) = match face.up {
        None => (color, "#ffffff"),
        Some(true) => ("#14532D", "#9FE8B5"),
        Some(false) => ("#6B1414", "#FFB3B3"),
    };
    let mut s = if walled { String::new() } else { background(back) };
    if walled && face.up.is_some() {
        s.push_str(&format!(r##"<rect width="64" height="64" fill="{back}" fill-opacity="0.6"/>"##));
    }
    s.push_str(&text(16.0, 8.5, ink, 700, &face.top));
    let size = match face.big.chars().count() {
        0..=4 => 22.0,
        5..=6 => 18.0,
        _ => 13.0,
    };
    s.push_str(&text(39.0, size, "#ffffff", 700, &face.big));
    if !title.is_empty() && (status || face.up.is_some()) {
        s.push_str(&text(57.0, 9.0, "#c9cfdd", 600, title));
    }
    s
}

/// Il tasto con lo stato del computer: il valore grande, una barra se è una percentuale, e il nome.
fn pc_face(face: &crate::pcstats::Face, title: &str, color: &str, walled: bool) -> String {
    use crate::pcstats::Load;
    let halo = if walled { HALO } else { "" };
    let text = |y: f32, size: f32, ink: &str, weight: u32, value: &str| {
        format!(r##"<text x="32" y="{y}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="{weight}" font-size="{size}" fill="{ink}"{halo}>{}</text>"##, escape(value))
    };
    let (back, ink, bar) = match face.load {
        Load::Calm => (color, "#ffffff", "#378ADD"),
        Load::Busy => ("#5C3D06", "#FAC775", "#EF9F27"),
        Load::Hot => ("#6B1414", "#FFB3B3", "#E24B4A"),
    };
    let mut s = if walled { String::new() } else { background(back) };
    if walled && face.load != Load::Calm {
        s.push_str(&format!(r##"<rect width="64" height="64" fill="{back}" fill-opacity="0.6"/>"##));
    }
    let label = if title.is_empty() { face.label.as_str() } else { title };
    if face.second.is_empty() {
        s.push_str(&text(35.0, if face.big.chars().count() > 3 { 21.0 } else { 24.0 }, ink, 700, &face.big));
    } else {
        s.push_str(&text(27.0, 11.5, ink, 700, &face.big));
        s.push_str(&text(42.0, 11.5, "#c9cfdd", 600, &face.second));
    }
    if let Some(fill) = face.fill {
        let width = 44.0 * f32::from(fill) / 100.0;
        s.push_str(r##"<rect x="10" y="41" width="44" height="3.5" rx="1.75" fill="#000" fill-opacity="0.45"/>"##);
        s.push_str(&format!(r##"<rect x="10" y="41" width="{width}" height="3.5" rx="1.75" fill="{bar}"/>"##));
    }
    s.push_str(&text(57.0, 9.5, "#c9cfdd", 600, label));
    s
}

/// Il tasto di Claude: prima chi aspetta te, poi chi lavora.
fn claude_face(sessions: Option<Sessions>, walled: bool) -> String {
    let halo = if walled { HALO } else { "" };
    let text = |x: u32, y: u32, anchor: &str, size: f32, color: &str, weight: u32, value: &str| {
        format!(r##"<text x="{x}" y="{y}" text-anchor="{anchor}" font-family="Segoe UI, sans-serif" font-weight="{weight}" font-size="{size}" fill="{color}"{halo}>{}</text>"##, escape(value))
    };
    let picture = |x: f32, y: f32, size: f32| icons::markup("spark").map(|markup| icon(markup, x, y, size, 1.8)).unwrap_or_default();
    let back = |color: &str| if walled { String::new() } else { background(color) };
    let quiet = |top: &str, bottom: &str| {
        format!(r##"{}<g opacity="0.55">{}</g>{}{}"##, back("#1E2230"), picture(20.0, 9.0, 24.0), text(32, 46, "middle", 9.5, "#c9cfdd", 600, top), text(32, 57, "middle", 8.0, "#8b93a7", 400, bottom))
    };
    let Some(Sessions { working, waiting }) = sessions else { return quiet(tr("Collega", "Connect"), "Claude") };
    if working == 0 && waiting == 0 {
        return quiet("Claude", tr("fermo", "idle"));
    }
    let (number, label, fill) = match waiting {
        0 => (working, tr("al lavoro", "working"), "#152447"),
        1 => (waiting, tr("ti aspetta", "waiting"), "#3d2a0c"),
        _ => (waiting, tr("ti aspettano", "waiting"), "#3d2a0c"),
    };
    // con tutte e due, chi lavora sta in piccolo nell'angolo
    let others = match (waiting, working) {
        (0, _) | (_, 0) => String::new(),
        (_, 1) => text(60, 13, "end", 8.0, "#aab2c5", 600, tr("1 attiva", "1 busy")),
        (_, n) => text(60, 13, "end", 8.0, "#aab2c5", 600, &tf!("{n} attive", "{n} busy")),
    };
    let value = if number > 99 { "99+".to_string() } else { number.to_string() };
    format!("{}{}{others}{}{}", back(fill), picture(4.0, 4.0, 15.0), text(32, 41, "middle", if number > 99 { 20.0 } else { 27.0 }, "#fff", 700, &value), text(32, 56, "middle", 9.0, "#c9cfdd", 600, label))
}

/// Il tasto di una presa Tapo: l'icona, il nome e se è accesa (col consumo, se richiesto). Accesa è
/// verde; senza risposta non mostra uno stato vecchio.
fn tapo_face(reading: Option<&tapo::Reading>, plug: &str, name: &str, symbol: &str, watts: bool, walled: bool) -> String {
    let halo = if walled { HALO } else { "" };
    let text = |y: u32, size: f32, color: &str, weight: u32, value: &str| {
        format!(r##"<text x="32" y="{y}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="{weight}" font-size="{size}" fill="{color}"{halo}>{}</text>"##, escape(value))
    };
    let picture = |symbol: &str, opacity: f32| {
        let markup = icons::markup(symbol).or_else(|| icons::markup("plug"));
        // i disegni a colori delle prese sono più pieni di dettagli: un po' più grandi
        let size = if crate::devices::NAMES.contains(&symbol) { 29.0 } else { 24.0 };
        markup.map(|markup| format!(r##"<g opacity="{opacity}">{}</g>"##, icon(markup, 32.0 - size / 2.0, 19.0 - size / 2.0, size, 1.8))).unwrap_or_default()
    };
    let back = |color: &str| if walled { String::new() } else { background(color) };
    let title = shorten(name);
    let (fill, symbol, opacity, top, bottom, bright) = match reading {
        _ if plug.is_empty() => ("#1E2230", symbol, 0.55, "Tapo".to_string(), tr("scegli presa", "choose a plug").to_string(), false),
        Some(Ok(state)) => {
            let shown = match state.milliwatts.filter(|_| watts && state.on) {
                Some(milliwatts) => tapo::power_text(milliwatts),
                None if state.on => tr("Accesa", "On").to_string(),
                None => tr("Spenta", "Off").to_string(),
            };
            if state.on { ("#1D6B45", symbol, 1.0, title, shown, true) } else { ("#1E2230", symbol, 0.55, title, shown, false) }
        }
        Some(Err(tapo::Problem::NotConnected)) => ("#1E2230", symbol, 0.55, tr("Collega", "Connect").to_string(), "Tapo".to_string(), false),
        Some(Err(tapo::Problem::Refused { .. })) => ("#1E2230", "lock", 0.55, tr("Accesso", "Login").to_string(), tr("rifiutato", "refused").to_string(), false),
        Some(Err(tapo::Problem::Unreachable(_))) => ("#1E2230", symbol, 0.35, title, tr("non risponde", "no answer").to_string(), false),
        None => ("#1E2230", symbol, 0.55, title, "…".to_string(), false),
    };
    let (first, second) = if bright { ("#fff", "#bdf0d4") } else { ("#c9cfdd", "#8b93a7") };
    format!("{}{}{}{}", back(fill), picture(symbol, opacity), text(45, 9.5, first, 600, &top), text(57, 8.5, second, 400, &bottom))
}

/// Il tasto di Orbital: l'icona di cosa conta, il numero e due parole. Senza niente da segnalare, una
/// spunta; senza risposta, niente numeri vecchi.
fn orbital_face(status: Option<&orbital::Status>, what: Count, walled: bool) -> String {
    let halo = if walled { HALO } else { "" };
    let text = |y: u32, size: f32, color: &str, weight: u32, value: &str| {
        format!(r##"<text x="32" y="{y}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="{weight}" font-size="{size}" fill="{color}"{halo}>{}</text>"##, escape(value))
    };
    let picture = |name: &str, x: f32, y: f32, size: f32| icons::markup(name).map(|markup| icon(markup, x, y, size, 1.8)).unwrap_or_default();
    let back = |color: &str| if walled { String::new() } else { background(color) };
    let symbol = match what {
        Count::PullRequests => "branch",
        Count::Checks => "shield",
        Count::Dependabot => "refresh",
        Count::Tasks => "list",
    };
    // senza un numero da mostrare: l'icona al centro, in grigio, e sotto cosa succede
    let quiet = |top: &str, bottom: &str, name: &str| {
        format!(r##"{}<g opacity="0.55">{}</g>{}{}"##, back("#1E2230"), picture(name, 20.0, 9.0, 24.0), text(46, 9.5, "#c9cfdd", 600, top), text(57, 8.0, "#8b93a7", 400, bottom))
    };
    let counts = match status {
        None => return quiet("…", "Orbital", symbol),
        Some(Err(Problem::NotConnected)) => return quiet(tr("Collega", "Connect"), "Orbital", "orbit"),
        Some(Err(Problem::KeyRefused)) => return quiet(tr("Chiave", "Key"), tr("rifiutata", "refused"), "lock"),
        Some(Err(Problem::Unreachable(_))) => return quiet("Orbital", tr("non risponde", "no answer"), "orbit"),
        Some(Ok(counts)) => counts,
    };
    let Some(number) = counts.get(what) else { return quiet("…", "Orbital", symbol) };
    if number == 0 {
        let label = match what {
            Count::PullRequests => tr("Nessuna PR", "No PRs"),
            Count::Checks => tr("Tutto a posto", "All good"),
            Count::Dependabot => tr("Aggiornato", "Up to date"),
            Count::Tasks => tr("Nessun task", "No tasks"),
        };
        let check = r##"<path d="M20 27l8 8 16-17" fill="none" stroke="#35d07f" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>"##;
        return format!("{}{check}{}", back("#10241a"), text(55, 9.5, "#9fd9b8", 600, label));
    }
    let label = match (what, number) {
        (Count::PullRequests, 1) => tr("PR aperta", "open PR"),
        (Count::PullRequests, _) => tr("PR aperte", "open PRs"),
        (Count::Checks, 1) => tr("CI fallita", "CI failed"),
        (Count::Checks, _) => tr("CI fallite", "CI failed"),
        (Count::Dependabot, _) => "Dependabot",
        (Count::Tasks, _) => tr("Task", "Tasks"),
    };
    let value = if number > 99 { "99+".to_string() } else { number.to_string() };
    let fill = if what == Count::Checks { "#3a1519" } else { "#14171D" };
    format!("{}{}{}{}", back(fill), picture(symbol, 4.0, 4.0, 15.0), text(41, if number > 99 { 20.0 } else { 27.0 }, "#fff", 700, &value), text(56, 9.0, "#aab2c5", 600, label))
}

fn solid(color: [u8; 3]) -> String {
    format!(r##"<rect width="64" height="64" fill="{}"/>"##, hex(if is_black(color) { [0, 0, 0] } else { color }))
}

/// Sfondo sfumato a partire da un colore; il nero resta nero puro, senza luce in alto.
/// Lo sfondo è sempre opaco: l'alfa si può ignorare.
fn opaque(pixmap: &tiny_skia::Pixmap) -> RgbImage {
    RgbImage::from_fn(pixmap.width(), pixmap.height(), |x, y| {
        let p = pixmap.pixel(x, y).expect("dentro l'immagine");
        image::Rgb([p.red(), p.green(), p.blue()])
    })
}

fn background(color: &str) -> String {
    let base = parse_color(color);
    solid(if is_black(base) { [0, 0, 0] } else { base })
}

fn icon(markup: &str, x: f32, y: f32, size: f32, stroke: f32) -> String {
    format!(
        r##"<g transform="translate({x} {y}) scale({})" color="#fff" fill="none" stroke="#fff" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{markup}</g>"##,
        size / 24.0
    )
}

/// L'ombra scura intorno all'icona, per leggerla sopra lo sfondo unico: vale sia per i disegni a
/// tratto (il contorno è quello del gruppo) sia per le forme piene, che lo ricevono qui.
fn icon_halo(markup: &str, x: f32, y: f32, size: f32) -> String {
    let dark = icon(markup, x, y, size, 3.6)
        .replace("#fff", "#000")
        .replace(r##"stroke="none""##, r##"stroke="#000" stroke-width="38""##);
    format!(r##"<g opacity="0.6">{dark}</g>"##)
}

fn shorten(title: &str) -> String {
    shorten_to(title, MAX_TITLE)
}

fn shorten_to(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(max - 1).collect::<String>().trim_end())
    }
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            other => other.to_string(),
        })
        .collect()
}

/// Media dei pixel visibili, dove quelli colorati pesano molto più di bianco, grigio e nero:
/// di un logo resta il suo colore. Troppo scuro diventa grigio, per non sembrare un tasto libero.
fn main_color(picture: &image::RgbaImage) -> Option<[u8; 3]> {
    let (mut sum, mut total) = ([0u64; 3], 0u64);
    for pixel in picture.pixels() {
        let [r, g, b, a] = pixel.0;
        let chroma = u64::from(r.max(g).max(b) - r.min(g).min(b));
        let weight = u64::from(a) * (8 + chroma * chroma / 64);
        for (s, c) in sum.iter_mut().zip([r, g, b]) {
            *s += u64::from(c) * weight;
        }
        total += weight;
    }
    if total == 0 {
        return None;
    }
    let color = sum.map(|s| (s / total) as u8);
    Some(if color.iter().all(|c| *c < 0x38) { [0x4A, 0x4F, 0x5C] } else { color })
}

/// Nero o quasi (la tavolozza della finestra salva `#030304`).
fn is_black(color: [u8; 3]) -> bool {
    color.iter().all(|c| *c < 0x10)
}

fn parse_color(text: &str) -> [u8; 3] {
    let hex = text.trim().trim_start_matches('#');
    match u32::from_str_radix(hex, 16) {
        Ok(v) if hex.len() == 6 => [(v >> 16) as u8, (v >> 8) as u8, v as u8],
        _ => [0x1E, 0x22, 0x30],
    }
}

pub(crate) fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_picture_is_read_once_and_forgotten_on_request() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-memoria-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbaImage::from_pixel(200, 100, image::Rgba([200, 30, 30, 255])).save(dir.join("a.png")).unwrap();
        let r = Renderer::new(&dir);
        let key = Key { image: Some("a.png".into()), image_fit: ImageFit::Fill, title_position: TitlePosition::Hidden, ..Default::default() };
        let draw = || r.key(Some(&key), &Overlay::default(), 64);
        let first = draw();
        assert!(first.get_pixel(32, 32)[0] > 150);
        std::fs::remove_file(dir.join("a.png")).unwrap();
        assert_eq!(draw(), first, "la seconda volta non serve il file");
        r.forget_pictures();
        assert!(draw().get_pixel(32, 32)[0] < 100, "dimenticata, senza file non c'è più");
        // una che manca non resta segnata come mancante
        image::RgbaImage::from_pixel(200, 100, image::Rgba([200, 30, 30, 255])).save(dir.join("a.png")).unwrap();
        assert_eq!(draw(), first);
        // quella piccola tiene le proporzioni
        let small = r.picture("a.png").unwrap().thumbnail().split_once(',').map(|(_, data)| base64::engine::general_purpose::STANDARD.decode(data).unwrap()).unwrap();
        assert_eq!(image::load_from_memory(&small).unwrap().into_rgba8().dimensions(), (72, 36));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Trascinando il selettore del colore passano centinaia di tinte, e ogni sfondo intero pesa più di
    /// mezzo mega.
    #[test]
    fn walls_never_fill_the_memory() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-sfondi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let r = Renderer::new(&dir);
        for shade in 0..50 {
            let wall = format!("color:#0000{shade:02X}");
            assert_eq!(r.key(None, &Overlay { wall: Some((wall, 0)), ..Default::default() }, 64).get_pixel(5, 5).0, [0, 0, shade]);
        }
        assert_eq!(r.walls.lock().unwrap().len(), 0);
        image::RgbaImage::new(30, 20).save(dir.join("a.png")).unwrap();
        for size in 16..60 {
            r.key(None, &Overlay { wall: Some(("a.png".into(), 0)), ..Default::default() }, size);
        }
        assert!((1..=WALLS_KEPT).contains(&r.walls.lock().unwrap().len()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_logo_grande_rimpicciolito_non_viene_sgranato() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-grana-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // righe bianche e nere di un punto: ridotte bene diventano grigie
        let stripes = image::RgbaImage::from_fn(256, 256, |x, _| {
            let v = if x % 2 == 0 { 0 } else { 255 };
            image::Rgba([v, v, v, 255])
        });
        stripes.save(dir.join("righe.png")).unwrap();
        let r = Renderer::new(&dir);
        for (fit, size) in [(ImageFit::Contain, 64), (ImageFit::Fill, 64), (ImageFit::Contain, 60)] {
            let key = Key { image: Some("righe.png".into()), image_fit: fit, title_position: TitlePosition::Hidden, ..Default::default() };
            let drawn = r.key(Some(&key), &Overlay::default(), size);
            for x in size / 4..3 * size / 4 {
                let v = drawn.get_pixel(x, size / 2)[0];
                assert!((90..170).contains(&v), "{fit:?} {size}: {v} in {x}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn il_tasto_del_microfono_mostra_quando_e_muto() {
        let r = Renderer::new(std::env::temp_dir());
        let key = Key { action: Action::Microphone, icon: Some("mic".into()), color: Some("#1E7A4E".into()), ..Default::default() };
        let draw = || r.key(Some(&key), &Overlay::default(), 64);
        let open = draw();
        assert!(!r.set_microphone(None) && !r.set_microphone(Some(false)));
        assert!(r.set_microphone(Some(true)) && !r.set_microphone(Some(true)), "ridisegna solo se cambia");
        let muted = draw();
        assert!(muted != open);
        assert!(muted.get_pixel(3, 3)[0] > muted.get_pixel(3, 3)[1], "rosso");
        assert!(r.set_microphone(Some(false)));
        assert!(draw() == open);
    }

    #[test]
    fn il_tasto_dello_stato_del_pc_cambia_con_il_carico() {
        use crate::pcstats::{Metric, Stats};
        let r = Renderer::new(std::env::temp_dir());
        let key = Key { action: Action::PcStatus { metric: Metric::Cpu }, color: Some("#14171D".into()), ..Default::default() };
        let draw = || r.key(Some(&key), &Overlay::default(), 64);
        let waiting = draw();
        assert!(r.set_stats(Some(Stats { cpu: 20, ..Default::default() })) && !r.set_stats(Some(Stats { cpu: 20, ..Default::default() })), "ridisegna solo se cambia");
        let calm = draw();
        r.set_stats(Some(Stats { cpu: 75, ..Default::default() }));
        let busy = draw();
        r.set_stats(Some(Stats { cpu: 95, ..Default::default() }));
        let hot = draw();
        assert!(waiting != calm && calm != busy && busy != hot);
        assert!(busy.get_pixel(3, 3)[0] > busy.get_pixel(3, 3)[2], "giallo");
        assert!(hot.get_pixel(3, 3)[0] > 80 && hot.get_pixel(3, 3)[1] < 40, "rosso");
    }

    #[test]
    fn i_tasti_web_mostrano_l_esito() {
        use crate::web::Reply;
        let r = Renderer::new(std::env::temp_dir());
        let status = Key { action: Action::ServerStatus { url: "https://example.com".into(), auth: String::new() }, color: Some("#14171D".into()), ..Default::default() };
        let draw = |key: &Key| r.key(Some(key), &Overlay::default(), 64);
        let blank = Key { action: Action::ServerStatus { url: "https://".into(), auth: String::new() }, color: Some("#14171D".into()), ..Default::default() };
        assert!(draw(&blank) != draw(&status), "senza indirizzo il tasto lo dice");
        let unknown = draw(&status);
        assert!(r.set_server("https://example.com", Reply::answered(200, 40)) && !r.set_server("https://example.com", Reply::answered(200, 40)));
        let up = draw(&status);
        assert!(up.get_pixel(3, 3)[1] > up.get_pixel(3, 3)[0], "verde");
        r.set_server("https://example.com", Reply::failed("timeout"));
        let down = draw(&status);
        assert!(down.get_pixel(3, 3)[0] > down.get_pixel(3, 3)[1], "rosso");
        assert!(unknown != up && up != down);

        let call = Key { action: Action::WebRequest { method: Default::default(), url: "http://luce.local/on".into(), body: String::new(), auth: String::new() }, color: Some("#14171D".into()), ..Default::default() };
        let before = draw(&call);
        r.set_flash("http://luce.local/on", Reply::answered(200, 12));
        assert!(draw(&call) != before, "l'esito si vede");
        assert!(!r.expire_flashes(), "non è ancora scaduto");
        std::thread::sleep(std::time::Duration::from_millis(crate::web::FLASH_MS + 50));
        assert!(r.expire_flashes() && draw(&call) == before, "dopo due secondi il tasto torna com'era");
    }

    #[test]
    fn il_puntino_dell_app_aperta_si_vede_solo_se_il_tasto_lo_chiede() {
        let r = Renderer::new(std::env::temp_dir());
        let app = |show_running| Key { action: Action::OpenApp { path: "spotify.exe".into(), name: "Spotify".into(), show_running }, color: Some("#222222".into()), ..Default::default() };
        let (asked, silent) = (app(true), app(false));
        let draw = |key: &Key| r.key(Some(key), &Overlay::default(), 64);
        let closed = draw(&asked);
        assert!(r.set_open_apps(["spotify.exe".to_string()]) && !r.set_open_apps(["spotify.exe".to_string()]), "ridisegna solo se cambia");
        let open = draw(&asked);
        assert!(open != closed && open.get_pixel(54, 10)[1] > 150, "puntino verde");
        assert!(draw(&silent) == closed, "senza la richiesta niente puntino");
        assert!(r.set_open_apps(Vec::<String>::new()));
        assert!(draw(&asked) == closed);
    }

    #[test]
    fn lo_sfondo_unico_continua_da_un_tasto_all_altro() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-sfondo-{}", std::process::id()));
        // metà sinistra rossa, metà destra blu
        let half = image::RgbImage::from_fn(300, 190, |x, _| image::Rgb(if x < 150 { [200, 0, 0] } else { [0, 0, 200] }));
        let mut png = Cursor::new(Vec::new());
        half.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let name = crate::import::wall(&dir, png.get_ref()).unwrap();
        let r = Renderer::new(&dir);
        let at = |slot, wall: &str| r.key(None, &Overlay { wall: Some((wall.into(), slot)), ..Default::default() }, 64);
        assert_eq!(at(0, &name).get_pixel(32, 32).0, [200, 0, 0]);
        assert_eq!(at(2, &name).get_pixel(32, 32).0, [0, 0, 200]);
        assert!(at(1, WALL_EMBLEM) != at(4, WALL_EMBLEM));
        // l'immagine che non c'è più lascia il tasto libero nero
        assert_eq!(at(0, "manca.png").get_pixel(32, 32).0, [0, 0, 0]);
        // un tasto sopra lo sfondo non copre con il suo colore
        let key = Key { color: Some("#00ff00".into()), ..Default::default() };
        let over = r.key(Some(&key), &Overlay { wall: Some((name.clone(), 0)), ..Default::default() }, 64);
        assert_eq!(over.get_pixel(32, 32).0, [200, 0, 0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lo_sfondo_a_tinta_unita_riempie_tutti_i_tasti() {
        let r = Renderer::new(std::env::temp_dir());
        for slot in 0..6 {
            let tile = r.key(None, &Overlay { wall: Some(("color:#1E5BD8".into(), slot)), ..Default::default() }, 64);
            assert_eq!(tile.get_pixel(1, 1).0, [0x1E, 0x5B, 0xD8], "tasto {slot}");
            assert_eq!(tile.get_pixel(62, 62).0, [0x1E, 0x5B, 0xD8], "tasto {slot}");
        }
        // un colore scritto male non è uno sfondo: il tasto resta come sempre
        assert_eq!(r.key(None, &Overlay { wall: Some(("color:rosso".into(), 0)), ..Default::default() }, 64).get_pixel(32, 32).0, [0, 0, 0]);
        assert_eq!(r.wall_swatch("color:#C62828", 3).as_deref(), Some("#C62828"));
    }

    #[test]
    fn l_orologio_scrive_ora_e_data() {
        let r = Renderer::new(std::env::temp_dir());
        let mut key = Key { action: Action::Clock, icon: Some("clock".into()), ..Default::default() };
        let at = |minute| Some(Moment { hour: 9, minute, weekday: 5, day: 11, month: 12 });
        assert!(r.set_time(at(5)));
        assert!(!r.set_time(at(5)), "lo stesso minuto non ridisegna");
        let svg = r.svg(Some(&key), &Overlay::default(), 1.0);
        assert!(svg.contains(">09:05<") && svg.contains(">ven 11 dic<"), "{svg}");
        let before = r.key(Some(&key), &Overlay::default(), 64);
        assert!(r.set_time(at(6)));
        assert!(before != r.key(Some(&key), &Overlay::default(), 64));
        // un titolo scelto prende il posto della data
        key.title = "Roma".into();
        let svg = r.svg(Some(&key), &Overlay::default(), 1.0);
        assert!(svg.contains(">Roma<") && !svg.contains("ven 11"), "{svg}");
    }

    #[test]
    fn il_tasto_dell_uscita_audio_mostra_quella_in_uso() {
        let renderer = Renderer::new(std::env::temp_dir());
        let overlay = Overlay::default();
        let switch = |icons: &[(&str, &str)]| Key {
            action: Action::SwitchAudioOutput {
                outputs: vec![],
                icons: icons.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            },
            ..Default::default()
        };
        let shows = |key: &Key, icon: &str| {
            let same = Key { icon: Some(icon.into()), ..Default::default() };
            renderer.key(Some(key), &overlay, 64) == Renderer::new(std::env::temp_dir()).key(Some(&same), &overlay, 64)
        };
        assert!(renderer.set_output(Some(("a".into(), "headphones".into()))));
        assert!(!renderer.set_output(Some(("a".into(), "headphones".into()))), "ridisegna solo se cambia");
        assert!(shows(&switch(&[]), "headphones"));
        assert!(shows(&switch(&[("a", "monitor")]), "monitor"), "l'icona scelta per quell'uscita");
        assert!(renderer.set_output(Some(("b".into(), "speaker".into()))));
        assert!(shows(&switch(&[("a", "monitor")]), "speaker"));
        // un tasto che fa altro non cambia
        let other = Key { icon: Some("music".into()), ..Default::default() };
        assert!(shows(&other, "music"));
    }

    #[test]
    fn dietro_un_logo_il_colore_e_pieno_ed_esatto() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-pieno-{}", std::process::id()));
        // un disco: agli angoli resta trasparente anche dopo il ritaglio dei bordi
        let logo = image::RgbaImage::from_fn(32, 32, |x, y| {
            let (dx, dy) = (x as i32 - 16, y as i32 - 16);
            image::Rgba([255, 255, 255, if dx * dx + dy * dy < 196 { 255 } else { 0 }])
        });
        let mut png = Cursor::new(Vec::new());
        logo.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let name = import::import(&dir, png.get_ref()).unwrap();
        assert!(import::read(&dir, &name).is_some());
        assert!(import::read(&dir, "../fuori.png").is_none());

        let key = Key { image: Some(name), color: Some("#5865F2".into()), ..Default::default() };
        let img = Renderer::new(&dir).key(Some(&key), &Overlay::default(), 64);
        let _ = std::fs::remove_dir_all(&dir);
        for (x, y) in [(0, 0), (32, 0), (0, 63), (63, 63)] {
            assert_eq!(img.get_pixel(x, y).0, [0x58, 0x65, 0xF2], "pixel {x},{y}");
        }
    }

    #[test]
    fn lo_sfondo_nero_resta_nero_puro() {
        let r = Renderer::new("images");
        let key = Key { icon: Some("folder".into()), color: Some("#030304".into()), ..Default::default() };
        let img = r.key(Some(&key), &Overlay::default(), 64);
        for (x, y) in [(0, 0), (3, 3), (32, 2), (63, 63)] {
            assert_eq!(img.get_pixel(x, y).0, [0, 0, 0], "pixel {x},{y}");
        }
    }

    #[test]
    fn tasto_libero_nero_e_tasto_pieno_colorato() {
        let r = Renderer::new("images");
        let empty = r.key(None, &Overlay::default(), 64);
        assert!(empty.pixels().all(|p| p.0 == [0, 0, 0]));
        let key = Key { title: "Prova".into(), icon: Some("folder".into()), color: Some("#5865F2".into()), ..Default::default() };
        let img = r.key(Some(&key), &Overlay { folder_badge: true, ..Default::default() }, 64);
        assert_eq!(img.dimensions(), (64, 64));
        assert!(img.get_pixel(3, 3)[2] > 150, "sfondo blu atteso");
    }

    #[test]
    fn titoli_lunghi_e_caratteri_speciali() {
        assert_eq!(shorten("Calcolatrice"), "Calcolatr…");
        assert_eq!(shorten("  Dev  "), "Dev");
        assert_eq!(escape("A&B<C>"), "A&amp;B&lt;C&gt;");
    }

    #[test]
    fn non_legge_file_fuori_dalla_cartella_immagini() {
        let r = Renderer::new("images");
        assert!(r.picture("../Cargo.toml").is_none());
        assert!(r.picture("/etc/passwd").is_none());
    }

    #[test]
    fn un_immagine_larga_si_vede_intera_e_non_finisce_sotto_il_titolo() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-adatta-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        // logo rosso 200×100 con un largo bordo trasparente intorno
        let mut logo = image::RgbaImage::new(400, 400);
        for (x, y, p) in logo.enumerate_pixels_mut() {
            if (100..300).contains(&x) && (150..250).contains(&y) {
                *p = image::Rgba([255, 0, 0, 255]);
            }
        }
        logo.save(dir.join("logo.png")).unwrap();
        let r = Renderer::new(&dir);
        let mut key = Key { image: Some("logo.png".into()), ..Default::default() };
        let red = |img: &RgbImage, x, y| img.get_pixel(x, y).0 == [255, 0, 0];

        // intera: il bordo vuoto sparisce, il riquadro va da lato a lato, bande libere sopra e sotto
        let img = r.key(Some(&key), &Overlay::default(), 64);
        assert!(red(&img, 1, 32) && red(&img, 62, 32));
        assert!(!red(&img, 32, 8) && !red(&img, 32, 56));

        // un logo sagomato (un cerchio) tiene invece un margine
        let circle = image::RgbaImage::from_fn(100, 100, |x, y| {
            let inside = (x as f32 - 49.5).hypot(y as f32 - 49.5) <= 50.0;
            image::Rgba([255, 0, 0, if inside { 255 } else { 0 }])
        });
        circle.save(dir.join("cerchio.png")).unwrap();
        let round = Key { image: Some("cerchio.png".into()), ..Default::default() };
        let img = r.key(Some(&round), &Overlay::default(), 64);
        assert!(red(&img, 32, 6) && !red(&img, 32, 1) && !red(&img, 1, 32));

        // col titolo in basso sta tutta sopra
        key.title = "x".into();
        let img = r.key(Some(&key), &Overlay::default(), 64);
        assert!((46..64).all(|y| (0..64).all(|x| !red(&img, x, y))));

        // più piccola
        key.title.clear();
        key.image_size = Some(50);
        let img = r.key(Some(&key), &Overlay::default(), 64);
        assert!(red(&img, 32, 32) && !red(&img, 10, 32));

        // riempi: arriva ai bordi
        key.image_fit = ImageFit::Fill;
        let img = r.key(Some(&key), &Overlay::default(), 64);
        assert!(red(&img, 0, 0) && red(&img, 63, 63));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tutte_le_icone_sono_svg_valido() {
        let r = Renderer::new("images");
        for name in icons::NAMES {
            let key = Key { icon: Some((*name).into()), ..Default::default() };
            let svg = r.svg(Some(&key), &Overlay::default(), 1.0);
            usvg::Tree::from_str(&svg, &r.options).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn l_indicatore_di_pagina_cambia_con_la_pagina() {
        let r = Renderer::new("images");
        let key = Key { action: Action::PageIndicator, ..Default::default() };
        let at = |page| r.key(Some(&key), &Overlay { page: Some((page, 3)), ..Default::default() }, 64);
        assert!(at(1) != at(2));
        assert!(at(1) != r.key(Some(&key), &Overlay::default(), 64));
    }

    /// Una copertina finta: metà rossa e metà blu.
    fn cover() -> Arc<Vec<u8>> {
        let picture = image::RgbImage::from_fn(300, 300, |x, _| image::Rgb(if x < 150 { [220, 30, 30] } else { [30, 30, 220] }));
        let mut png = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
        Arc::new(png.into_inner())
    }

    #[test]
    fn the_now_playing_key_has_two_looks_and_follows_the_player() {
        let renderer = Renderer::new("images");
        let draw = |cover_only: bool| {
            let key = Key { action: Action::NowPlaying { cover_only }, ..Default::default() };
            renderer.key(Some(&key), &Overlay::default(), 64)
        };
        let silent = draw(false);
        assert_eq!(silent, draw(true), "senza niente in ascolto i due aspetti coincidono");

        let found = NowPlaying { title: "Mare <di> notte".into(), artist: "Le & Comete".into(), playing: true, cover: Some(cover()) };
        assert!(renderer.set_now_playing(Some(found.clone())));
        assert!(!renderer.set_now_playing(Some(found.clone())), "lo stesso brano non fa ridisegnare");
        let (full, only) = (draw(false), draw(true));
        // la copertina arriva agli angoli in entrambi; col testo, in basso è scurita
        for tile in [&full, &only] {
            assert!(tile.get_pixel(3, 3)[0] > 180 && tile.get_pixel(60, 3)[2] > 180);
        }
        assert!(full.get_pixel(3, 62)[0] < 80);

        renderer.set_now_playing(Some(NowPlaying { playing: false, cover: None, ..found }));
        assert_ne!(draw(false), full);
        assert_ne!(draw(true), only);
    }

    #[test]
    fn the_orbital_key_shows_numbers_only_when_they_are_fresh() {
        let renderer = Renderer::new("images");
        let draw = |show: Count| {
            let key = Key { action: Action::Orbital { show }, ..Default::default() };
            renderer.key(Some(&key), &Overlay::default(), 64)
        };
        let waiting = draw(Count::Checks);
        assert!(renderer.set_orbital(Some(Ok([(Count::Checks, 2), (Count::Tasks, 0)].into_iter().collect()))));
        let (broken, clear) = (draw(Count::Checks), draw(Count::Tasks));
        // rosso se qualcosa è rotto, verde se non c'è niente
        assert!(broken.get_pixel(60, 2)[0] > 40 && broken.get_pixel(60, 2)[1] < 40);
        assert!(clear.get_pixel(60, 2)[1] > clear.get_pixel(60, 2)[0]);
        assert_ne!(broken, waiting);
        renderer.set_orbital(Some(Err(Problem::Unreachable("x".into()))));
        assert_eq!(draw(Count::Checks).get_pixel(60, 2), waiting.get_pixel(60, 2), "senza risposta niente rosso vecchio");
    }

    #[test]
    fn the_claude_key_puts_whoever_is_waiting_first() {
        let renderer = Renderer::new("images");
        let draw = || renderer.key(Some(&Key { action: Action::Claude, ..Default::default() }), &Overlay::default(), 64);
        let unlinked = draw();
        renderer.set_claude(Some(Sessions::default()));
        let idle = draw();
        renderer.set_claude(Some(Sessions { working: 2, waiting: 0 }));
        let working = draw();
        renderer.set_claude(Some(Sessions { working: 2, waiting: 1 }));
        let waiting = draw();
        assert_ne!(unlinked, idle);
        // blu se lavora, ambra se aspetta
        assert!(working.get_pixel(2, 30)[2] > working.get_pixel(2, 30)[0]);
        assert!(waiting.get_pixel(2, 30)[0] > waiting.get_pixel(2, 30)[2]);
    }

    #[test]
    fn the_spotify_keys_turn_green_when_active() {
        let renderer = Renderer::new("images");
        let draw = |op| renderer.key(Some(&Key { action: Action::Spotify { op, link: String::new() }, ..Default::default() }), &Overlay::default(), 64);
        let unknown = draw(spotify::Op::Shuffle);
        renderer.set_spotify(Some(spotify::State { shuffle: spotify::Shuffle::Smart, repeat: spotify::Repeat::Off }));
        let smart = draw(spotify::Op::Shuffle);
        assert!(smart.get_pixel(2, 30)[2] > smart.get_pixel(2, 30)[1]);
        renderer.set_spotify(Some(spotify::State { shuffle: spotify::Shuffle::On, repeat: spotify::Repeat::Off }));
        let (shuffle, repeat) = (draw(spotify::Op::Shuffle), draw(spotify::Op::Repeat));
        assert!(shuffle.get_pixel(2, 30)[1] > shuffle.get_pixel(2, 30)[2]);
        assert!(repeat.get_pixel(2, 30)[2] > repeat.get_pixel(2, 30)[1]);
        assert_ne!(shuffle, unknown);
    }

    #[test]
    fn a_timer_key_looks_different_idle_running_paused_and_ringing() {
        use crate::timer::{Mode, Op, Run};
        let renderer = Renderer::new("images");
        let action = Action::Timer { op: Op::Toggle, mode: Mode::Pomodoro, minutes: 25, pause: 5, sound: String::new() };
        let key = Key { action: action.clone(), title: "Studio".into(), ..Default::default() };
        let (spec, _) = crate::timer::of(&action).unwrap();
        let mut run = Run::default();
        let draw = |run: &Run, now: u64| renderer.key(Some(&key), &Overlay { timer: Some(run.face(spec, now)), ..Default::default() }, 64);
        let idle = draw(&run, 0);
        // senza dati dal controllore il tasto si disegna come fermo
        assert_eq!(renderer.key(Some(&key), &Overlay::default(), 64), idle);
        run.press(spec, 0);
        let (early, late) = (draw(&run, 1_000), draw(&run, 20 * 60_000));
        assert_ne!(idle, early);
        assert_ne!(early, late, "la barra avanza");
        // la barra di avanzamento è blu
        assert!(late.get_pixel(12, 44)[2] > late.get_pixel(12, 44)[0]);
        run.press(spec, 20 * 60_000);
        assert_ne!(late, draw(&run, 20 * 60_000), "in pausa cambia colore");
        let mut ringing = Run::default();
        ringing.press(spec, 0);
        ringing.tick(spec, 25 * 60_000);
        let (lit, dark) = (draw(&ringing, 25 * 60_000), draw(&ringing, 25 * 60_000 + 1_000));
        assert_ne!(lit, dark, "lampeggia");
        // da accesa è ambra: più rosso che blu
        assert!(lit.get_pixel(2, 30)[0] > lit.get_pixel(2, 30)[2]);
    }

    #[test]
    fn a_key_of_a_switched_off_plugin_looks_off() {
        let r = Renderer::new(std::env::temp_dir());
        let key = Key { action: Action::Claude, title: "Claude".into(), ..Default::default() };
        let at = |off| r.key(Some(&key), &Overlay { off, ..Default::default() }, 64);
        assert_ne!(at(false), at(true));
    }
}
