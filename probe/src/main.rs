//! OpenDocky · programma di prova per l'Ajazz AKP03E.
//!
//! Si collega al dispositivo con mirajazz e risponde, guidando l'utente, a quattro domande:
//! 1. il dispositivo viene trovato e che versione di protocollo serve?
//! 2. in che formato vanno le immagini dei tasti (modo, dimensione, orientamento)?
//! 3. che codice manda ogni tasto e ogni manopola?
//! 4. come si comportano pressione lunga, rotazione veloce, luminosità e standby?
//!
//! Salva tre file accanto all'eseguibile: `prova.log`, `risultati.json`, `mappa-akp03e.json`.

mod draw;

use std::{
    fmt::Display,
    fs::File,
    io::{self, Write},
    sync::{Arc, Mutex as StdMutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use mirajazz::{
    device::{list_devices, Device, DeviceQuery},
    error::MirajazzError,
    state::DeviceStateReader,
    types::{DeviceInput, HidDevice, ImageFormat, ImageMirroring, ImageMode, ImageRotation},
};
use serde_json::{json, Map, Value};
use tokio::sync::mpsc;

// ───────────────────────── Costanti ─────────────────────────

const USAGE_PAGE: u16 = 65440;
const VID: u16 = 0x0300;
/// AKP03E rev. 2 e, come ripiego, la prima revisione.
const QUERIES: [DeviceQuery; 2] = [
    DeviceQuery::new(USAGE_PAGE, 1, VID, 0x3002),
    DeviceQuery::new(USAGE_PAGE, 1, VID, 0x1002),
];
/// 6 tasti LCD + 3 tasti tondi, e 3 manopole (come nell'esempio di mirajazz).
const KEYS: usize = 9;
const ENCODERS: usize = 3;
/// Ogni quanti secondi mandare il keep-alive.
const KEEP_ALIVE_SECS: u64 = 10;
/// Codice del tasto con display in alto a sinistra (confermato sul dispositivo).
const TOP_LEFT_KEY: u8 = 0x01;
/// Formato delle immagini confermato sul dispositivo il 7 dicembre 2026.
const CONFIRMED_FORMAT: ImageFormat = ImageFormat {
    mode: ImageMode::JPEG,
    size: (60, 60),
    rotation: ImageRotation::Rot90,
    mirror: ImageMirroring::None,
};

// ───────────────────────── Log e input ─────────────────────────

static START: OnceLock<Instant> = OnceLock::new();
static LOG: OnceLock<StdMutex<File>> = OnceLock::new();

fn log_line(s: &str) {
    if let (Some(file), Some(start)) = (LOG.get(), START.get()) {
        if let Ok(mut f) = file.lock() {
            let _ = writeln!(f, "[{:8.2}] {}", start.elapsed().as_secs_f32(), s);
        }
    }
}

macro_rules! say {
    ($($arg:tt)*) => {{
        let s = format!($($arg)*);
        println!("{}", s);
        log_line(&s);
    }};
}

fn err<E: Display>(e: E) -> String {
    e.to_string()
}

/// Le righe digitate arrivano da un thread a parte: così la lettura del dispositivo non si
/// blocca e "Invio" può servire anche per saltare un passo.
static LINES: OnceLock<tokio::sync::Mutex<mpsc::UnboundedReceiver<String>>> = OnceLock::new();

/// Maniglia leggera sull'input (la coda delle righe è globale).
#[derive(Clone, Copy)]
struct Input;

impl Input {
    fn start() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        std::thread::spawn(move || {
            let stdin = io::stdin();
            let mut line = String::new();
            loop {
                line.clear();
                if stdin.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                if tx.send(line.trim().to_string()).is_err() {
                    break;
                }
            }
        });
        let _ = LINES.set(tokio::sync::Mutex::new(rx));
        Self
    }

    /// Scarta le righe rimaste in coda.
    fn drain(&self) {
        if let Some(Ok(mut rx)) = LINES.get().map(|m| m.try_lock()) {
            while rx.try_recv().is_ok() {}
        }
    }

    /// C'è una riga in attesa (per esempio un Invio per saltare)? La consuma.
    fn skip_requested(&self) -> bool {
        match LINES.get().map(|m| m.try_lock()) {
            Some(Ok(mut rx)) => rx.try_recv().is_ok(),
            _ => false,
        }
    }

    async fn ask(&self, question: &str) -> String {
        self.drain();
        print!("{question} ");
        let _ = io::stdout().flush();
        let answer = match LINES.get() {
            Some(m) => m.lock().await.recv().await.unwrap_or_default(),
            None => String::new(),
        };
        log_line(&format!("{question} -> «{answer}»"));
        answer
    }

    async fn yes(&self, question: &str) -> bool {
        loop {
            let a = self.ask(&format!("{question} [s/n]")).await.to_lowercase();
            if a.starts_with('s') || a == "y" {
                return true;
            }
            if a.starts_with('n') {
                return false;
            }
            println!("  Rispondi con s oppure n.");
        }
    }

    async fn pause(&self, text: &str) {
        self.ask(&format!("{text} (premi Invio)")).await;
    }
}

// ───────────────────────── Eventi grezzi ─────────────────────────

/// Un pacchetto di ingresso del dispositivo: inizia con "ACK" (65 67 75),
/// il codice del controllo è al byte 9 e lo stato (premuto/rilasciato) al byte 10.
#[derive(Clone)]
struct Ev {
    code: u8,
    state: u8,
    hex: String,
}

#[derive(Clone)]
struct Timed {
    ms: u128,
    ev: Ev,
}

fn parse(data: &[u8]) -> Option<Ev> {
    if data.len() < 11 || !data.starts_with(&[65, 67, 75]) {
        return None;
    }
    Some(Ev {
        code: data[9],
        state: data[10],
        hex: data.iter().take(16).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "),
    })
}

fn noop(_: u8, _: u8) -> Result<DeviceInput, MirajazzError> {
    Ok(DeviceInput::NoData)
}

fn ev_json(t: &Timed) -> Value {
    json!({ "ms": t.ms, "codice": t.ev.code, "stato": t.ev.state, "hex": t.ev.hex })
}

fn ev_text(events: &[Timed]) -> String {
    if events.is_empty() {
        return "nessun evento".into();
    }
    events
        .iter()
        .map(|t| format!("codice 0x{:02X} stato {}", t.ev.code, t.ev.state))
        .collect::<Vec<_>>()
        .join(", ")
}

enum Wait {
    Event(Ev),
    Skip,
    Timeout,
}

// ───────────────────────── Contesto ─────────────────────────

struct Ctx {
    input: Input,
    dev: HidDevice,
    device: Arc<Device>,
    /// Serializza l'invio delle immagini e il keep-alive: un comando non deve finire in mezzo
    /// ai pacchetti di un'immagine.
    io: Arc<tokio::sync::Mutex<()>>,
    /// Segnale periodico che il firmware recente vuole per non tornare al logo.
    ka: Option<tokio::task::JoinHandle<()>>,
    reader: Arc<DeviceStateReader>,
    proto: usize,
    report: Map<String, Value>,
    fmt: Option<ImageFormat>,
    lcd: Vec<u8>,
    outcome: Vec<(String, Option<bool>)>,
}

impl Ctx {
    fn note(&mut self, name: &str, ok: Option<bool>) {
        self.outcome.push((name.to_string(), ok));
    }

    /// Avvia (o riavvia) il keep-alive in background: un comando ogni 10 secondi.
    /// Il plugin AKP03 di OpenDeck lo manda ogni 15 secondi.
    fn start_keep_alive(&mut self) {
        self.stop_keep_alive();
        let device = self.device.clone();
        let io = self.io.clone();
        self.ka = Some(tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(KEEP_ALIVE_SECS)).await;
                let _guard = io.lock().await;
                if let Err(e) = device.keep_alive().await {
                    log_line(&format!("keep-alive fallito: {e}"));
                }
            }
        }));
    }

    fn stop_keep_alive(&mut self) {
        if let Some(handle) = self.ka.take() {
            handle.abort();
        }
    }

    /// Sostituisce il collegamento (dopo una riconnessione) e riavvia il keep-alive.
    fn replace_device(&mut self, device: Device, reader: Arc<DeviceStateReader>) {
        self.device = Arc::new(device);
        self.reader = reader;
        self.start_keep_alive();
    }

    /// Aspetta il primo evento (oppure Invio per saltare, oppure il tempo limite).
    async fn wait_event(&mut self, limit: Duration) -> Wait {
        let start = Instant::now();
        loop {
            if self.input.skip_requested() {
                return Wait::Skip;
            }
            if start.elapsed() > limit {
                return Wait::Timeout;
            }
            if let Ok(Some(data)) = self
                .reader
                .raw_read_data_with_timeout(512, Duration::from_millis(150))
                .await
            {
                match parse(&data) {
                    Some(ev) => return Wait::Event(ev),
                    None => log_line(&format!(
                        "pacchetto non riconosciuto: {}",
                        data.iter().take(16).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
                    )),
                }
            }
        }
    }

    /// Raccoglie tutti gli eventi che arrivano nei prossimi `window`.
    async fn collect(&mut self, window: Duration) -> Vec<Timed> {
        let start = Instant::now();
        let mut out = Vec::new();
        while start.elapsed() < window {
            if let Ok(Some(data)) = self
                .reader
                .raw_read_data_with_timeout(512, Duration::from_millis(100))
                .await
            {
                if let Some(ev) = parse(&data) {
                    out.push(Timed { ms: start.elapsed().as_millis(), ev });
                }
            }
        }
        out
    }

    /// Svuota gli eventi rimasti in coda dal passo precedente: legge finché il dispositivo tace
    /// per 400 ms (al massimo 4 secondi). Dopo una rotazione veloce restano in coda decine di
    /// pacchetti, che altrimenti finirebbero nel passo successivo.
    async fn flush_events(&mut self) {
        let start = Instant::now();
        let mut dropped = 0;
        while start.elapsed() < Duration::from_secs(4) {
            match self.reader.raw_read_data_with_timeout(512, Duration::from_millis(400)).await {
                Ok(Some(_)) => dropped += 1,
                _ => break,
            }
        }
        if dropped > 0 {
            log_line(&format!("scartati {dropped} pacchetti rimasti in coda"));
        }
    }

    /// Passo guidato: stampa l'istruzione, aspetta il primo evento e raccoglie quelli che seguono.
    async fn step(&mut self, text: &str, first_limit: Duration, window: Duration) -> Vec<Timed> {
        self.step_for(text, first_limit, window, None).await
    }

    /// Come `step`, ma se `only` è indicato conta soltanto il controllo con quel codice e
    /// ignora gli eventi degli altri.
    async fn step_for(
        &mut self,
        text: &str,
        first_limit: Duration,
        window: Duration,
        only: Option<u8>,
    ) -> Vec<Timed> {
        say!("\n→ {text}   (Invio per saltare)");
        self.flush_events().await;
        self.input.drain();
        let wanted = |code: u8| only.map_or(true, |c| c == code);
        let start = Instant::now();
        loop {
            let left = first_limit.saturating_sub(start.elapsed());
            match self.wait_event(left).await {
                Wait::Event(first) if !wanted(first.code) => {
                    log_line(&format!("ignorato codice 0x{:02X}: atteso un altro controllo", first.code));
                }
                Wait::Event(first) => {
                    let mut v = vec![Timed { ms: 0, ev: first }];
                    v.extend(self.collect(window).await.into_iter().filter(|t| wanted(t.ev.code)));
                    say!("   ricevuto: {}", ev_text(&v));
                    return v;
                }
                Wait::Skip => {
                    say!("   saltato");
                    return vec![];
                }
                Wait::Timeout => {
                    say!("   nessun evento entro {} s", first_limit.as_secs());
                    return vec![];
                }
            }
        }
    }
}

// ───────────────────────── Dispositivo ─────────────────────────

async fn find_device() -> Result<HidDevice, String> {
    let found = list_devices(&QUERIES).await.map_err(err)?;
    found.into_iter().next().ok_or_else(|| {
        "Nessun AKP03E trovato (0300:3002 o 0300:1002). Controlla il cavo e chiudi il software \
         Ajazz e OpenDeck anche dall'icona vicino all'orologio: tengono occupato il dispositivo."
            .to_string()
    })
}

async fn connect(dev: &HidDevice, proto: usize) -> Result<(Device, Arc<DeviceStateReader>), String> {
    let device = Device::connect(dev, proto, KEYS, ENCODERS).await.map_err(err)?;
    let reader = device.get_reader(noop);
    Ok((device, reader))
}

async fn send_test_images(ctx: &Ctx, fmt: ImageFormat) -> Result<(), String> {
    let _guard = ctx.io.lock().await;
    let device = &ctx.device;
    device.clear_all_button_images().await.map_err(err)?;
    tokio::time::sleep(Duration::from_millis(250)).await;
    for key in 0..device.key_count() as u8 {
        device
            .set_button_image(key, fmt, draw::test_image(key as usize, fmt.size.0))
            .await
            .map_err(err)?;
    }
    device.flush().await.map_err(err)?;
    tokio::time::sleep(Duration::from_millis(400)).await;
    log_line(&format!("immagini inviate: {}", fmt_name(&fmt)));
    Ok(())
}

fn fmt_name(f: &ImageFormat) -> String {
    format!(
        "{:?} {}x{} rotazione {:?} specchio {:?}",
        f.mode, f.size.0, f.size.1, f.rotation, f.mirror
    )
}

fn fmt_json(f: &ImageFormat) -> Value {
    json!({
        "modo": format!("{:?}", f.mode),
        "larghezza": f.size.0,
        "altezza": f.size.1,
        "rotazione": format!("{:?}", f.rotation),
        "specchio": format!("{:?}", f.mirror),
    })
}

// ───────────────────────── Fasi ─────────────────────────

/// Fase 1: trova il dispositivo e si collega (protocollo 3, poi 2).
async fn phase_connect(input: Input) -> Result<Ctx, String> {
    say!("\n══ FASE 1 · Connessione ══");
    let dev = find_device().await?;
    say!("Trovato: {:04X}:{:04X}  seriale {:?}", dev.vendor_id, dev.product_id, dev.serial_number);

    let mut last_err = String::new();
    for proto in [3usize, 2] {
        match connect(&dev, proto).await {
            Ok((device, reader)) => {
                say!(
                    "Collegato con protocollo {proto}. Seriale del dispositivo: {}. Firmware: {:?}",
                    device.serial_number,
                    device.firmware_version
                );
                let mut report = Map::new();
                report.insert(
                    "connessione".into(),
                    json!({
                        "vid": format!("{:04X}", dev.vendor_id),
                        "pid": format!("{:04X}", dev.product_id),
                        "seriale_hid": dev.serial_number,
                        "seriale_dispositivo": device.serial_number,
                        "firmware": device.firmware_version,
                        "protocollo_usato": proto,
                        "tasti": KEYS,
                        "manopole": ENCODERS,
                    }),
                );
                let mut ctx = Ctx {
                    input,
                    dev,
                    device: Arc::new(device),
                    io: Arc::new(tokio::sync::Mutex::new(())),
                    ka: None,
                    reader,
                    proto,
                    report,
                    fmt: None,
                    lcd: vec![],
                    outcome: vec![],
                };
                ctx.note(&format!("Connessione (protocollo {proto})"), Some(true));
                ctx.start_keep_alive();
                return Ok(ctx);
            }
            Err(e) => {
                say!("Protocollo {proto}: connessione non riuscita ({e})");
                last_err = e;
            }
        }
    }
    Err(format!("Non riesco a collegarmi: {last_err}"))
}

/// Fase 2: capisce formato e orientamento delle immagini.
async fn phase_display(ctx: &mut Ctx) -> Result<(), String> {
    say!("\n══ FASE 2 · Display ══");
    ctx.device.set_brightness(80).await.map_err(err)?;

    for attempt in 0..2 {
        if attempt == 1 {
            say!("\nNessuna immagine visibile con il protocollo {}: riprovo con il protocollo 2.", ctx.proto);
            let (device, reader) = connect(&ctx.dev, 2).await?;
            ctx.replace_device(device, reader);
            ctx.proto = 2;
            ctx.device.set_brightness(80).await.map_err(err)?;
        }

        let sizes = [60usize, 85, 72, 100, 64, 80, 90];
        let modes = [ImageMode::JPEG, ImageMode::BMP];
        let mut found: Option<ImageFormat> = None;

        'search: for mode in modes {
            for size in sizes {
                let f = ImageFormat {
                    mode,
                    size: (size, size),
                    rotation: ImageRotation::Rot0,
                    mirror: ImageMirroring::None,
                };
                say!("\nInvio le immagini di prova: {:?} {size}×{size}…", mode);
                if let Err(e) = send_test_images(ctx, f).await {
                    say!("  errore nell'invio: {e}");
                    continue;
                }
                if ctx
                    .input
                    .yes("Vedi dei NUMERI sui display (anche storti, ruotati o specchiati)?")
                    .await
                {
                    found = Some(f);
                    break 'search;
                }
            }
        }

        let Some(mut fmt) = found else { continue };

        say!("\nQuali numeri vedi sui display? Scrivili in ordine, prima la riga sopra e poi quella sotto,");
        let typed = ctx.input.ask("separati da spazi (es. 0 1 2 3 4 5):").await;
        ctx.lcd = typed.split_whitespace().filter_map(|t| t.parse::<u8>().ok()).collect();
        say!("Indici dei tasti con display: {:?}", ctx.lcd);

        say!("\nOra l'orientamento. Con quello giusto: bordo ROSSO in alto, GIALLO a sinistra,");
        say!("numeri leggibili e freccia bianca verso l'alto.");
        say!("Se i display restano vuoti o mostrano solo il simbolo, rispondi r: reinvio la stessa prova.");
        let mut oriented = false;
        // Prima le sole rotazioni (le più probabili), poi le combinazioni con lo specchio.
        let candidates = [
            (ImageRotation::Rot0, ImageMirroring::None),
            (ImageRotation::Rot90, ImageMirroring::None),
            (ImageRotation::Rot180, ImageMirroring::None),
            (ImageRotation::Rot270, ImageMirroring::None),
            (ImageRotation::Rot0, ImageMirroring::X),
            (ImageRotation::Rot90, ImageMirroring::X),
            (ImageRotation::Rot180, ImageMirroring::X),
            (ImageRotation::Rot270, ImageMirroring::X),
        ];
        'orient: for (rotation, mirror) in candidates {
            fmt.rotation = rotation;
            fmt.mirror = mirror;
            say!("\nProva: rotazione {:?}, specchio {:?}", rotation, mirror);
            send_test_images(ctx, fmt).await?;
            loop {
                let a = ctx
                    .input
                    .ask("ROSSO in alto, GIALLO a sinistra, numeri dritti e freccia in su? [s/n/r]")
                    .await
                    .to_lowercase();
                if a.starts_with('s') {
                    oriented = true;
                    break 'orient;
                } else if a.starts_with('r') {
                    say!("Reinvio la stessa prova…");
                    send_test_images(ctx, fmt).await?;
                } else if a.starts_with('n') {
                    break;
                }
            }
        }

        say!("\nFormato scelto: {}", fmt_name(&fmt));
        ctx.fmt = Some(fmt);
        ctx.report.insert(
            "display".into(),
            json!({
                "protocollo": ctx.proto,
                "formato": fmt_json(&fmt),
                "orientamento_confermato": oriented,
                "indici_tasti_con_display": ctx.lcd,
            }),
        );
        ctx.note("Immagini sui display", Some(true));
        ctx.note("Orientamento trovato", Some(oriented));
        return Ok(());
    }

    ctx.note("Immagini sui display", Some(false));
    ctx.report.insert("display".into(), json!({ "esito": "nessuna immagine visibile" }));
    Err("Nessuna combinazione di formato ha mostrato immagini. Il programma si ferma qui.".into())
}

/// Fase 3: mappa dei controlli, 18 passi guidati.
async fn phase_map(ctx: &mut Ctx) -> Result<Vec<(String, Vec<Timed>)>, String> {
    say!("\n══ FASE 3 · Mappa dei controlli ══");
    say!("Ti chiedo di premere o girare un controllo alla volta. Hai 25 secondi per ogni passo;");
    say!("se un controllo non esiste o non risponde, premi Invio per saltarlo.");
    ctx.input.pause("\nPronto?").await;

    const STEPS: [(&str, &str); 18] = [
        ("lcd_alto_sinistra", "Premi il tasto con DISPLAY in ALTO a SINISTRA"),
        ("lcd_alto_centro", "Premi il tasto con DISPLAY in ALTO al CENTRO"),
        ("lcd_alto_destra", "Premi il tasto con DISPLAY in ALTO a DESTRA"),
        ("lcd_basso_sinistra", "Premi il tasto con DISPLAY in BASSO a SINISTRA"),
        ("lcd_basso_centro", "Premi il tasto con DISPLAY in BASSO al CENTRO"),
        ("lcd_basso_destra", "Premi il tasto con DISPLAY in BASSO a DESTRA"),
        ("tondo_sinistra", "Premi il tasto TONDO di SINISTRA (senza display)"),
        ("tondo_centro", "Premi il tasto TONDO CENTRALE"),
        ("tondo_destra", "Premi il tasto TONDO di DESTRA"),
        ("grande_orario", "MANOPOLA GRANDE: gira di UNO scatto in senso ORARIO"),
        ("grande_antiorario", "MANOPOLA GRANDE: gira di UNO scatto in senso ANTIORARIO"),
        ("grande_pressione", "MANOPOLA GRANDE: premila e rilasciala"),
        ("piccola_sinistra_orario", "MANOPOLA PICCOLA di SINISTRA: UNO scatto ORARIO"),
        ("piccola_sinistra_antiorario", "MANOPOLA PICCOLA di SINISTRA: UNO scatto ANTIORARIO"),
        ("piccola_sinistra_pressione", "MANOPOLA PICCOLA di SINISTRA: premila e rilasciala"),
        ("piccola_destra_orario", "MANOPOLA PICCOLA di DESTRA: UNO scatto ORARIO"),
        ("piccola_destra_antiorario", "MANOPOLA PICCOLA di DESTRA: UNO scatto ANTIORARIO"),
        ("piccola_destra_pressione", "MANOPOLA PICCOLA di DESTRA: premila e rilasciala"),
    ];

    let mut results = Vec::new();
    for (i, (id, text)) in STEPS.iter().enumerate() {
        let label = format!("[{}/{}] {}", i + 1, STEPS.len(), text);
        let events = ctx.step(&label, Duration::from_secs(25), Duration::from_millis(700)).await;
        results.push((id.to_string(), events));
    }

    let answered = results.iter().filter(|(_, e)| !e.is_empty()).count();
    say!("\nControlli rilevati: {answered} su {}", STEPS.len());
    ctx.note(&format!("Mappa dei controlli ({answered}/18 rilevati)"), Some(answered == STEPS.len()));
    Ok(results)
}

/// Fase 4: pressione lunga, rotazione veloce, doppio tocco.
async fn phase_behaviour(ctx: &mut Ctx) -> Result<(), String> {
    say!("\n══ FASE 4 · Comportamenti ══");
    let mut out = Map::new();

    // Pressione lunga
    let ev = ctx
        .step_for(
            "PRESSIONE LUNGA: tieni premuto il tasto con display IN ALTO A SINISTRA per 2 secondi, poi rilascia",
            Duration::from_secs(30),
            Duration::from_secs(4),
            Some(TOP_LEFT_KEY),
        )
        .await;
    let states: Vec<u8> = ev.iter().map(|t| t.ev.state).collect();
    let separate = states.contains(&1) && states.contains(&0);
    let held_ms = match (ev.first(), ev.last()) {
        (Some(a), Some(b)) => b.ms.saturating_sub(a.ms),
        _ => 0,
    };
    say!(
        "   pressione e rilascio come eventi separati: {} · tempo tra primo e ultimo evento: {held_ms} ms",
        if separate { "sì" } else { "no" }
    );
    out.insert(
        "pressione_lunga".into(),
        json!({
            "eventi": ev.iter().map(ev_json).collect::<Vec<_>>(),
            "pressione_e_rilascio_separati": separate,
            "ms_tra_primo_e_ultimo": held_ms,
        }),
    );
    ctx.note(
        "Pressione lunga (premuto e rilasciato distinti)",
        if ev.is_empty() { None } else { Some(separate && held_ms >= 1000) },
    );

    // Rotazione veloce
    let ev = ctx
        .step(
            "ROTAZIONE VELOCE: gira la manopola GRANDE più veloce che puoi per circa 2 secondi",
            Duration::from_secs(30),
            Duration::from_secs(3),
        )
        .await;
    let mut counts: Vec<((u8, u8), usize)> = Vec::new();
    for t in &ev {
        let key = (t.ev.code, t.ev.state);
        match counts.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => counts.push((key, 1)),
        }
    }
    say!(
        "   {} pacchetti in 3 secondi. Per codice e stato: {}",
        ev.len(),
        counts
            .iter()
            .map(|((c, s), n)| format!("0x{c:02X}/{s} ×{n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    for t in ev.iter().take(6) {
        say!("   esempio: {}", t.ev.hex);
    }
    out.insert(
        "rotazione_veloce".into(),
        json!({
            "pacchetti": ev.len(),
            "per_codice_e_stato": counts.iter().map(|((c, s), n)| json!({"codice": c, "stato": s, "quanti": n})).collect::<Vec<_>>(),
            "primi_pacchetti": ev.iter().take(12).map(ev_json).collect::<Vec<_>>(),
        }),
    );
    ctx.note("Rotazione veloce", if ev.is_empty() { None } else { Some(true) });

    // Doppio tocco
    out.insert("doppio_tocco".into(), double_tap(ctx).await);

    ctx.report.insert("comportamenti".into(), Value::Object(out));
    Ok(())
}

/// Due pressioni veloci sul tasto in alto a sinistra: si vedono come due eventi distinti?
async fn double_tap(ctx: &mut Ctx) -> Value {
    let ev = ctx
        .step_for(
            "DOPPIO TOCCO: premi DUE VOLTE velocemente il tasto con display IN ALTO A SINISTRA",
            Duration::from_secs(30),
            Duration::from_secs(2),
            Some(TOP_LEFT_KEY),
        )
        .await;
    let downs: Vec<u128> = ev.iter().filter(|t| t.ev.state == 1).map(|t| t.ms).collect();
    let gap = if downs.len() >= 2 { Some(downs[1].saturating_sub(downs[0])) } else { None };
    say!("   pressioni rilevate: {} · intervallo tra le prime due: {:?} ms", downs.len(), gap);
    ctx.note("Doppio tocco (due pressioni distinte)", if ev.is_empty() { None } else { Some(downs.len() >= 2) });
    json!({ "eventi": ev.iter().map(ev_json).collect::<Vec<_>>(), "pressioni": downs.len(), "intervallo_ms": gap })
}

/// Fase 5: luminosità.
async fn phase_brightness(ctx: &mut Ctx) -> Result<(), String> {
    say!("\n══ FASE 5 · Luminosità ══");
    for percent in [100u8, 50, 10, 80] {
        ctx.device.set_brightness(percent).await.map_err(err)?;
        say!("Luminosità impostata al {percent}%");
        tokio::time::sleep(Duration::from_millis(1800)).await;
    }
    let ok = ctx.input.yes("Hai visto la luminosità cambiare (forte, media, bassa, di nuovo media)?").await;
    ctx.report.insert("luminosita".into(), json!({ "cambia_visibilmente": ok }));
    ctx.note("Luminosità", Some(ok));
    Ok(())
}

/// Fase 6 (facoltativa): standby, keep-alive e cavo scollegato.
async fn phase_standby(ctx: &mut Ctx) -> Result<(), String> {
    say!("\n══ FASE 6 · Standby, keep-alive e cavo (facoltativa, circa 5 minuti) ══");
    if !ctx.input.yes("Vuoi fare questa prova?").await {
        ctx.note("Standby e cavo", None);
        return Ok(());
    }
    let mut out = Map::new();
    let fmt = ctx.fmt.ok_or("formato immagini sconosciuto")?;

    // Standby
    say!("\nMetto il dispositivo in standby: i display si spengono.");
    ctx.device.sleep().await.map_err(err)?;
    say!("Premi un tasto qualsiasi per riaccenderlo (hai 20 secondi)…");
    let woke = matches!(ctx.wait_event(Duration::from_secs(20)).await, Wait::Event(_));
    say!("Evento ricevuto dal dispositivo in standby: {}", if woke { "sì" } else { "no" });
    send_test_images(ctx, fmt).await?;
    ctx.device.set_brightness(80).await.map_err(err)?;
    let back = ctx.input.yes("I display sono tornati accesi con le immagini?").await;
    out.insert("standby".into(), json!({ "evento_dal_dispositivo_in_standby": woke, "display_tornati": back }));
    ctx.note("Risveglio dallo standby", Some(back));

    // Tempo di inattività: senza keep-alive, dopo quanto i display tornano al simbolo?
    say!("\nProva del keep-alive. Fermo il segnale periodico e aspetto: guarda i display e premi");
    say!("Invio appena li vedi tornare al simbolo (massimo 120 secondi; se non cambia nulla, aspetta).");
    ctx.stop_keep_alive();
    ctx.input.drain();
    let t0 = Instant::now();
    let mut idle_secs: Option<f32> = None;
    while t0.elapsed() < Duration::from_secs(120) {
        if ctx.input.skip_requested() {
            idle_secs = Some(t0.elapsed().as_secs_f32());
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    match idle_secs {
        Some(secs) => say!("Display tornati al simbolo dopo circa {secs:.0} secondi senza keep-alive."),
        None => say!("Nessun cambiamento visto in 120 secondi senza keep-alive."),
    }
    send_test_images(ctx, fmt).await?;
    ctx.start_keep_alive();
    say!("\nOra con il keep-alive attivo: aspetto 60 secondi senza toccare nulla.");
    for _ in 0..6 {
        tokio::time::sleep(Duration::from_secs(10)).await;
        print!(".");
        let _ = io::stdout().flush();
    }
    println!();
    let alive = ctx.input.yes("I display sono ancora accesi con le immagini?").await;
    out.insert(
        "keep_alive".into(),
        json!({
            "secondi_senza_keep_alive_prima_del_simbolo": idle_secs,
            "intervallo_keep_alive_secondi": KEEP_ALIVE_SECS,
            "display_accesi_dopo_60_s_con_keep_alive": alive,
        }),
    );
    ctx.note(
        &format!(
            "Keep-alive (senza: {}; con: {})",
            idle_secs.map(|s| format!("simbolo dopo {s:.0} s")).unwrap_or_else(|| "nessun cambio in 120 s".into()),
            if alive { "display accesi" } else { "display spenti" }
        ),
        Some(alive),
    );

    // Cavo
    say!("\nScollega il cavo USB del dispositivo e ricollegalo (hai 60 secondi per ciascun passo).");
    let t0 = Instant::now();
    let mut gone = false;
    while t0.elapsed() < Duration::from_secs(60) {
        if list_devices(&QUERIES).await.map(|l| l.is_empty()).unwrap_or(false) {
            gone = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    let mut back_after = None;
    if gone {
        say!("Dispositivo scollegato. Ora ricollegalo…");
        let t1 = Instant::now();
        while t1.elapsed() < Duration::from_secs(60) {
            if list_devices(&QUERIES).await.map(|l| !l.is_empty()).unwrap_or(false) {
                back_after = Some(t1.elapsed().as_secs_f32());
                break;
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    } else {
        say!("Non ho visto il dispositivo scollegarsi.");
    }
    let mut reconnected = false;
    if back_after.is_some() {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if let Ok(dev) = find_device().await {
            if let Ok((device, reader)) = connect(&dev, ctx.proto).await {
                ctx.dev = dev;
                ctx.replace_device(device, reader);
                reconnected = send_test_images(ctx, fmt).await.is_ok();
            }
        }
    }
    say!("Ricollegamento e invio delle immagini: {}", if reconnected { "riuscito" } else { "non riuscito" });
    out.insert(
        "cavo".into(),
        json!({ "scollegamento_visto": gone, "secondi_per_ricomparire": back_after, "ricollegato_e_immagini_ok": reconnected }),
    );
    ctx.note("Cavo scollegato e ricollegato", Some(reconnected));

    ctx.report.insert("standby_e_cavo".into(), Value::Object(out));
    Ok(())
}

/// Verifica mirata (`--verifica`): ripete solo ciò che nella prima prova non era affidabile.
async fn run_verify(input: Input) -> Result<(), String> {
    say!("OpenDocky · verifica di doppio tocco e luminosità, versione {}", env!("CARGO_PKG_VERSION"));
    let mut ctx = phase_connect(input).await?;
    ctx.device.set_brightness(80).await.map_err(err)?;
    ctx.fmt = Some(CONFIRMED_FORMAT);
    send_test_images(&ctx, CONFIRMED_FORMAT).await?;

    let result: Result<(), String> = async {
        say!("\n══ Doppio tocco ══");
        let tap = double_tap(&mut ctx).await;
        ctx.report.insert("doppio_tocco".into(), tap);

        say!("\n══ Luminosità ══");
        say!("Guarda i display: ad ogni passo premi Invio e poi dimmi se è cambiata.");
        let mut steps = Vec::new();
        for percent in [10u8, 100, 40] {
            ctx.input.pause(&format!("\nPronto? Imposto la luminosità al {percent}%")).await;
            ctx.device.set_brightness(percent).await.map_err(err)?;
            let seen = ctx.input.yes("Hai visto la luminosità cambiare?").await;
            steps.push(json!({ "percento": percent, "cambiata": seen }));
        }
        let ok = steps.iter().all(|s| s["cambiata"] == true);
        ctx.note("Luminosità", Some(ok));
        ctx.report.insert("luminosita".into(), json!({ "passi": steps }));
        Ok(())
    }
    .await;

    say!("\n══ RIEPILOGO ══");
    for (name, ok) in &ctx.outcome {
        let mark = match ok {
            Some(true) => "OK     ",
            Some(false) => "NO     ",
            None => "saltata",
        };
        say!("  {mark}  {name}");
    }
    let path = exe_dir().join("verifica.json");
    match std::fs::write(&path, serde_json::to_string_pretty(&Value::Object(ctx.report.clone())).unwrap_or_default()) {
        Ok(()) => say!("Salvato: {}", path.display()),
        Err(e) => say!("Non riesco a salvare {}: {e}", path.display()),
    }
    ctx.stop_keep_alive();
    let _ = ctx.device.shutdown().await;
    result
}

fn exe_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| ".".into())
}

// ───────────────────────── Salvataggio ─────────────────────────

/// Primo evento di pressione (stato 1), oppure il primo evento in assoluto.
fn pick(events: &[Timed]) -> Option<&Timed> {
    events.iter().find(|t| t.ev.state == 1).or_else(|| events.first())
}

fn map_entry(events: &[Timed]) -> Value {
    match pick(events) {
        Some(t) => json!({ "codice": t.ev.code, "stato": t.ev.state }),
        None => Value::Null,
    }
}

fn save(ctx: &mut Ctx, map_steps: &[(String, Vec<Timed>)]) {
    let dir = exe_dir();

    let get = |id: &str| -> Value {
        map_steps.iter().find(|(i, _)| i == id).map(|(_, e)| map_entry(e)).unwrap_or(Value::Null)
    };

    let mappa = json!({
        "dispositivo": "Ajazz AKP03E",
        "nota": "codice = byte 9 del pacchetto di ingresso, stato = byte 10. Per le manopole il codice distingue il verso.",
        "tasti_lcd": {
            "alto_sinistra": get("lcd_alto_sinistra"), "alto_centro": get("lcd_alto_centro"), "alto_destra": get("lcd_alto_destra"),
            "basso_sinistra": get("lcd_basso_sinistra"), "basso_centro": get("lcd_basso_centro"), "basso_destra": get("lcd_basso_destra"),
        },
        "tasti_tondi": { "sinistra": get("tondo_sinistra"), "centro": get("tondo_centro"), "destra": get("tondo_destra") },
        "manopole": {
            "grande": { "orario": get("grande_orario"), "antiorario": get("grande_antiorario"), "pressione": get("grande_pressione") },
            "piccola_sinistra": { "orario": get("piccola_sinistra_orario"), "antiorario": get("piccola_sinistra_antiorario"), "pressione": get("piccola_sinistra_pressione") },
            "piccola_destra": { "orario": get("piccola_destra_orario"), "antiorario": get("piccola_destra_antiorario"), "pressione": get("piccola_destra_pressione") },
        },
        "grezzo": map_steps.iter().map(|(id, e)| json!({ "passo": id, "eventi": e.iter().map(ev_json).collect::<Vec<_>>() })).collect::<Vec<_>>(),
    });

    ctx.report.insert("data_unix".into(), json!(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)));
    ctx.report.insert("mappa".into(), mappa.clone());
    ctx.report.insert(
        "esiti".into(),
        Value::Array(
            ctx.outcome
                .iter()
                .map(|(n, ok)| json!({ "prova": n, "esito": match ok { Some(true) => "ok", Some(false) => "NO", None => "saltata" } }))
                .collect(),
        ),
    );

    for (name, value) in [
        ("risultati.json", Value::Object(ctx.report.clone())),
        ("mappa-akp03e.json", mappa),
    ] {
        let path = dir.join(name);
        match std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap_or_default()) {
            Ok(()) => say!("Salvato: {}", path.display()),
            Err(e) => say!("Non riesco a salvare {}: {e}", path.display()),
        }
    }
}

// ───────────────────────── Programma ─────────────────────────

async fn run(input: Input) -> Result<(), String> {
    say!("OpenDocky · prova del dispositivo, versione {}", env!("CARGO_PKG_VERSION"));
    say!("Prima di cominciare: chiudi il software Ajazz e OpenDeck (anche dall'icona vicino all'orologio).");
    say!("Il programma non cancella né modifica profili: manda solo immagini di prova ai display.");

    let mut ctx = phase_connect(input).await?;
    let mut map_steps = Vec::new();

    let result: Result<(), String> = async {
        phase_display(&mut ctx).await?;
        map_steps = phase_map(&mut ctx).await?;
        phase_behaviour(&mut ctx).await?;
        phase_brightness(&mut ctx).await?;
        phase_standby(&mut ctx).await?;
        Ok(())
    }
    .await;

    // Riepilogo e salvataggio anche se una fase si è interrotta
    say!("\n══ RIEPILOGO ══");
    for (name, ok) in &ctx.outcome {
        let mark = match ok {
            Some(true) => "OK     ",
            Some(false) => "NO     ",
            None => "saltata",
        };
        say!("  {mark}  {name}");
    }
    save(&mut ctx, &map_steps);

    ctx.stop_keep_alive();
    let _ = ctx.device.shutdown().await;
    result
}

#[cfg(windows)]
fn setup_console() {
    // Console in UTF-8, per le lettere accentate.
    let _ = std::process::Command::new("cmd").args(["/C", "chcp 65001 >nul"]).status();
}

#[cfg(not(windows))]
fn setup_console() {}

#[tokio::main]
async fn main() {
    let _ = START.set(Instant::now());
    setup_console();

    let verify = std::env::args().any(|a| a == "--verifica");
    let log_name = if verify { "verifica.log" } else { "prova.log" };
    if let Ok(file) = File::create(exe_dir().join(log_name)) {
        let _ = LOG.set(StdMutex::new(file));
    }

    // Con --cerca elenca soltanto i dispositivi trovati, senza aprirli né mandare nulla.
    if std::env::args().any(|a| a == "--cerca") {
        match list_devices(&QUERIES).await {
            Ok(found) if found.is_empty() => say!("Nessun AKP03E trovato (0300:3002 o 0300:1002)."),
            Ok(found) => {
                for d in found {
                    say!("Trovato: {:04X}:{:04X}  seriale {:?}", d.vendor_id, d.product_id, d.serial_number);
                }
            }
            Err(e) => say!("Errore nella ricerca: {e}"),
        }
        return;
    }

    let input = Input::start();
    let result = if verify { run_verify(input).await } else { run(input).await };
    if let Err(e) = result {
        say!("\nERRORE: {e}");
    }
    say!("\nFinito. I file sono accanto a questo programma.");
    input.pause("Puoi chiudere la finestra").await;
}
