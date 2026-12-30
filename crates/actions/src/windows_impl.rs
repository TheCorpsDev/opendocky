//! Le chiamate a Windows: apertura con la shell e tasti simulati.

use opendocky_core::lang::tr;
use opendocky_core::tf;
use std::{path::Path, thread, time::Duration};

use windows::{
    Win32::{
        Foundation::POINT,
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
        UI::{
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
                KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VkKeyScanW,
                GetKeyState, GetKeyboardLayout, HKL, MapVirtualKeyExW, ToUnicodeEx, VK_CAPITAL, VK_CONTROL, VK_LCONTROL, VK_LSHIFT,
                VK_MENU, VK_RETURN, VK_RMENU, VK_SHIFT, VK_TAB, VkKeyScanExW,
            },
            Shell::{
                ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, AssocQueryStringW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
                ShellExecuteExW,
            },
            WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, SW_SHOWNORMAL, SetCursorPos},
        },
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

use opendocky_core::{
    controller::{Audio, AudioChange, Level},
    model::{AppRef, MouseOp, WindowOp},
};

use crate::{
    audio,
    keys::{self, Stroke},
    window,
};

/// Un codice che nessun programma usa.
const UNUSED_KEY: u16 = 0xE8;

fn event(code: u16, extended: bool, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(code),
                wScan: unsafe { MapVirtualKeyW(u32::from(code), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(events: &[INPUT]) -> Result<(), String> {
    let sent = unsafe { SendInput(events, size_of::<INPUT>() as i32) };
    if sent as usize == events.len() {
        Ok(())
    } else {
        Err(tr("Windows ha rifiutato i tasti (la finestra attiva è di un programma da amministratore?)", "Windows refused the keys (is the active window a program run as administrator?)").into())
    }
}

/// I tasti che compongono un carattere sulla tastiera in uso (per esempio AltGr + ò per "@").
fn of_char(c: char) -> Result<Vec<(u16, bool)>, String> {
    let mut units = [0u16; 2];
    let scan = match c.encode_utf16(&mut units).len() {
        1 => unsafe { VkKeyScanW(units[0]) },
        _ => -1,
    };
    if scan == -1 {
        return Err(tf!("la tastiera in uso non ha il tasto «{c}»", "the keyboard in use does not have the key «{c}»"));
    }
    let (code, state) = ((scan & 0xFF) as u16, (scan >> 8) as u8);
    let mut keys: Vec<(u16, bool)> =
        [(1, 0x10), (2, 0x11), (4, 0x12)].iter().filter(|(bit, _)| state & bit != 0).map(|(_, k)| (*k, false)).collect();
    keys.push((code, false));
    Ok(keys)
}

/// Preme la combinazione e la rilascia in ordine inverso.
pub fn press(strokes: &[Stroke]) -> Result<(), String> {
    let mut keys: Vec<(u16, bool)> = Vec::new();
    for stroke in strokes {
        let add = match *stroke {
            Stroke::Key { code, extended } => vec![(code, extended)],
            Stroke::Char(c) => of_char(c)?,
        };
        for key in add {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    let down = keys.iter().map(|&(code, extended)| event(code, extended, false));
    let up = keys.iter().rev().map(|&(code, extended)| event(code, extended, true));
    send(&down.chain(up).collect::<Vec<_>>())
}

/// Un clic, uno scatto di rotella o uno spostamento, dove si trova il puntatore.
pub fn mouse(op: MouseOp, amount: i32, x: i32, y: i32) -> Result<(), String> {
    let event = |flags: MOUSE_EVENT_FLAGS, data: i32| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let click = |down, up| [event(down, 0), event(up, 0)];
    let events: Vec<INPUT> = match op {
        MouseOp::Click => click(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP).to_vec(),
        MouseOp::RightClick => click(MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP).to_vec(),
        MouseOp::MiddleClick => click(MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP).to_vec(),
        MouseOp::DoubleClick => {
            let one = click(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP);
            one.into_iter().chain(click(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)).collect()
        }
        // un scatto sono 120 unità; verso l'alto è positivo
        MouseOp::WheelUp => vec![event(MOUSEEVENTF_WHEEL, 120 * amount.clamp(1, 100))],
        MouseOp::WheelDown => vec![event(MOUSEEVENTF_WHEEL, -120 * amount.clamp(1, 100))],
        // posizione esatta: un movimento simulato passerebbe dall'accelerazione di Windows
        MouseOp::Move => return move_by(x, y),
    };
    send(&events)
}

fn move_by(x: i32, y: i32) -> Result<(), String> {
    let mut at = POINT::default();
    unsafe { GetCursorPos(&mut at).and_then(|()| SetCursorPos(at.x + x, at.y + y)) }
        .map_err(|e| tf!("non riesco a spostare il puntatore: {}", "I cannot move the pointer: {}", e.message()))
}

/// La disposizione di tastiera della finestra che riceverà i tasti.
fn front_layout() -> HKL {
    let layout = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
    if layout.is_invalid() { unsafe { GetKeyboardLayout(0) } } else { layout }
}

fn caps_lock() -> bool {
    // la prima chiamata aggiorna lo stato visto da questo thread, che non riceve messaggi
    unsafe {
        GetKeyState(0);
        GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0
    }
}

/// I tasti che scrivono proprio quel carattere su quella tastiera (codice ed "esteso"), prima i
/// modificatori. `None` se non ce li ha: emoji, altri alfabeti, tasti morti.
fn typed_keys(c: char, layout: HKL, caps: bool) -> Option<Vec<(u16, bool)>> {
    let mut units = [0u16; 2];
    let [unit] = *c.encode_utf16(&mut units) else { return None };
    let scan = unsafe { VkKeyScanExW(unit, layout) };
    if scan == -1 {
        return None;
    }
    let (code, mods) = ((scan & 0xFF) as u16, (scan >> 8) as u8);
    // solo Maiusc e AltGr (Ctrl+Alt insieme): il resto sarebbe una scorciatoia
    if mods & !7 != 0 || !matches!(mods & 6, 0 | 6) {
        return None;
    }
    let altgr = mods & 6 == 6;
    let position = unsafe { MapVirtualKeyExW(u32::from(code), MAPVK_VK_TO_VSC, Some(layout)) };
    // col blocco maiuscole le lettere vogliono Maiusc al contrario: si controlla cosa uscirebbe
    [mods & 1 != 0, mods & 1 == 0].into_iter().find_map(|shift| {
        let mut state = [0u8; 256];
        state[usize::from(VK_SHIFT.0)] = if shift { 0x80 } else { 0 };
        state[usize::from(VK_CONTROL.0)] = if altgr { 0x80 } else { 0 };
        state[usize::from(VK_MENU.0)] = if altgr { 0x80 } else { 0 };
        state[usize::from(VK_CAPITAL.0)] = u8::from(caps);
        let mut out = [0u16; 4];
        // il 4 chiede di non toccare lo stato della tastiera
        let written = unsafe { ToUnicodeEx(u32::from(code), position, &state, &mut out, 4, Some(layout)) };
        (written == 1 && out[0] == unit).then(|| {
            let mut keys = Vec::new();
            if shift {
                keys.push((VK_LSHIFT.0, false));
            }
            if altgr {
                keys.extend([(VK_LCONTROL.0, false), (VK_RMENU.0, true)]);
            }
            keys.push((code, false));
            keys
        })
    })
}

/// Per la prova: quali caratteri del testo si scrivono con i tasti della tastiera in uso.
pub fn typing_plan(text: &str) -> Vec<(char, bool)> {
    let (layout, caps) = (front_layout(), caps_lock());
    text.chars().map(|c| (c, typed_keys(c, layout, caps).is_some())).collect()
}

/// Un carattere alla volta, con i tasti della tastiera in uso come scrivendo a mano; quelli che non
/// ha si mandano come carattere "nudo". A capo e tabulazioni diventano Invio e Tab.
///
/// Non si mandano mai tanti caratteri nudi insieme: alcuni programmi (il Blocco note di Windows 11)
/// leggendoli in ritardo li fanno diventare tutti uguali all'ultimo.
pub fn type_text(text: &str, enter: bool) -> Result<(), String> {
    let unicode = |unit: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: unit,
                dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let stroke = |keys: &[(u16, bool)]| -> Vec<INPUT> {
        let down = keys.iter().map(|&(code, extended)| event(code, extended, false));
        let up = keys.iter().rev().map(|&(code, extended)| event(code, extended, true));
        down.chain(up).collect()
    };
    let (layout, caps) = (front_layout(), caps_lock());
    let enter = enter.then_some('\n');
    for c in text.chars().chain(enter) {
        let (events, pause) = match c {
            '\r' => continue,
            '\n' => (stroke(&[(VK_RETURN.0, false)]), 5),
            '\t' => (stroke(&[(VK_TAB.0, false)]), 5),
            c => match typed_keys(c, layout, caps) {
                Some(keys) => (stroke(&keys), 5),
                None => {
                    let mut units = [0u16; 2];
                    let events = c.encode_utf16(&mut units).iter().flat_map(|u| [unicode(*u, false), unicode(*u, true)]).collect();
                    (events, 30)
                }
            },
        };
        send(&events)?;
        thread::sleep(Duration::from_millis(pause));
    }
    Ok(())
}

/// Il testo passa dagli appunti (e poi tornano com'erano) e si incolla con Ctrl+V.
pub fn paste_text(text: &str, enter: bool) -> Result<(), String> {
    crate::clipboard::lend(text, || press(&keys::parse(&["Ctrl".to_string(), "V".to_string()])?))?;
    if enter {
        press(&keys::parse(&["Enter".to_string()])?)?;
    }
    Ok(())
}

pub use crate::secret::open as unseal;
pub use crate::sound::{play as play_sound, stop_all as stop_sounds};

/// Se davanti c'è una finestra di questo programma, passa a quella usata prima.
pub fn step_aside() {
    if window::step_aside() {
        // il tempo di passare davanti, prima che arrivino i tasti
        thread::sleep(Duration::from_millis(200));
    }
}

/// Il volume generale al valore voluto, con il riquadro di Windows: compare solo premendo un tasto
/// del volume, quindi se ne preme uno e subito dopo si rimette il valore esatto.
fn master_to(percent: u8) -> Result<(), String> {
    let before = audio::master()?;
    let rising = percent > before.percent || percent == 100;
    let muted = before.muted && !rising;
    // da muto, abbassando, il tasto farebbe sentire l'audio per un istante
    if !muted && press(&[keys::media(if rising { "volume_up" } else { "volume_down" })?]).is_ok() {
        thread::sleep(Duration::from_millis(30));
    }
    audio::set_master(audio::State { percent, muted })
}

/// Il mixer di Windows. Il volume generale passa sempre da un tasto del volume, per far comparire il
/// riquadro di Windows. La ghiera girata nella finestra non riceve risposta: il valore lo mostra già.
pub fn audio(request: &Audio) -> Result<Option<Level>, String> {
    prepare();
    let level = |name: String, state: audio::State| Level {
        knob: request.knob,
        name,
        percent: state.percent,
        muted: state.muted,
        missing: false,
        min: 0,
        popup: request.popup,
    };
    let Some(apps) = &request.apps else {
        match request.change {
            AudioChange::To(percent) => {
                master_to(percent)?;
                return Ok(None);
            }
            AudioChange::By(delta) => {
                let presses = request.points().unwrap_or(delta).unsigned_abs() / 2;
                let (up, down) = (keys::media("volume_up")?, keys::media("volume_down")?);
                // Windows 10 dopo sei «giù» di fila scende di 6 punti alla volta: il «su» in mezzo azzera il conto
                let notch: &[_] = match delta > 0 {
                    true => &[up],
                    false if crate::windows_10() => &[down, up, down],
                    false => &[down],
                };
                if (0..presses).flat_map(|_| notch).any(|key| press(&[*key]).is_err()) {
                    audio::change_master(delta)?;
                }
            }
            AudioChange::ToggleMute => {
                if press(&[keys::media("mute")?]).is_err() {
                    audio::toggle_master()?;
                }
            }
        }
        // Windows applica i tasti un attimo dopo
        thread::sleep(Duration::from_millis(30));
        return Ok(Some(level(tr("Volume generale", "Master volume").into(), audio::master()?)));
    };
    if apps.is_empty() {
        return Err(tr("per questa manopola non è stata scelta nessuna app", "no app has been chosen for this knob").into());
    }
    Ok(match audio::change_app(apps, request.change)? {
        Some((_, _)) if matches!(request.change, AudioChange::To(_)) => None,
        Some((name, state)) => Some(level(name, state)),
        None => {
            Some(Level { knob: request.knob, name: either(apps), percent: 0, muted: false, missing: true, min: 0, popup: request.popup })
        }
    })
}

fn either(apps: &[AppRef]) -> String {
    apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(" o ")
}

/// Il livello attuale di una manopola del volume.
pub fn peek(ask: &[(usize, Option<Vec<AppRef>>)]) -> Vec<Level> {
    let mixer = std::cell::OnceCell::new();
    // una lettura che fallisce si ripete tra poco: inutile segnalarla
    let level = |(knob, apps): &(usize, Option<Vec<AppRef>>)| {
        let (name, state) = match apps {
            None => (tr("Volume generale", "Master volume").into(), Some(audio::master().ok()?)),
            Some(apps) => match mixer.get_or_init(|| audio::Mixer::read().ok()).as_ref()?.app(apps) {
                Some((name, state)) => (name, Some(state)),
                None => (either(apps), None),
            },
        };
        Some(Level {
            knob: Some(*knob),
            name,
            percent: state.map_or(0, |s| s.percent),
            muted: state.is_some_and(|s| s.muted),
            missing: state.is_none(),
            min: 0,
            popup: false,
        })
    };
    ask.iter().filter_map(level).collect()
}

/// Di queste app (come sono salvate nei tasti) quali sono aperte: il loro programma è in esecuzione,
/// o hanno una finestra. Un'app che sta solo vicino all'orologio conta come aperta.
pub fn apps_open(targets: &[String]) -> Vec<String> {
    let running = crate::processes::running_programs();
    // le finestre si guardano solo per le app che non si trovano così, e una volta per tutte
    let windows = std::cell::OnceCell::new();
    targets
        .iter()
        .filter(|target| {
            let wanted = window::known(target);
            let program = wanted.as_ref().and_then(|w| w.program.as_deref()).map(crate::matching::name_of);
            program.is_some_and(|p| running.iter().any(|name| name.eq_ignore_ascii_case(p)))
                || window::has_remembered(target)
                || wanted.is_some_and(|w| windows.get_or_init(window::all).iter().any(|seen| w.has_id(seen) || w.has_program(seen)))
        })
        .cloned()
        .collect()
}

/// Cosa ricordare dalla lettura prima per fare le differenze.
struct Before {
    at: std::time::Instant,
    /// Tempo di inattività e totale dei processori.
    cpu: (u64, u64),
    /// Byte ricevuti e inviati.
    net: (u64, u64),
    /// Tempo di inattività e istante della lettura del disco, in unità da 100 ns.
    disk: Option<(i64, i64)>,
}

/// Com'è il computer: processore (dall'ultima lettura), memoria, disco di sistema e velocità di rete.
/// Alla prima chiamata processore e rete valgono zero: servono due letture per una differenza.
pub fn pc_stats() -> Option<opendocky_core::pcstats::Stats> {
    use std::sync::Mutex;
    static BEFORE: Mutex<Option<Before>> = Mutex::new(None);

    let cpu = cpu_times()?;
    let net = network_bytes();
    let disk = disk_times();
    let mut before = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    let (mut busy, mut down, mut up, mut active) = (0u8, 0u64, 0u64, 0u8);
    if let Some(prev) = before.as_ref() {
        let (idle, total) = (cpu.0.saturating_sub(prev.cpu.0), cpu.1.saturating_sub(prev.cpu.1));
        if total > 0 {
            busy = (100 - (idle * 100 / total).min(100)) as u8;
        }
        if let (Some(before), Some(now)) = (prev.disk, disk) {
            let (idle, total) = (now.0 - before.0, now.1 - before.1);
            if total > 0 {
                active = (100 - (idle * 100 / total).clamp(0, 100)) as u8;
            }
        }
        let seconds = now.duration_since(prev.at).as_secs_f64().max(0.001);
        down = (net.0.saturating_sub(prev.net.0) as f64 / seconds) as u64;
        up = (net.1.saturating_sub(prev.net.1) as f64 / seconds) as u64;
    }
    *before = Some(Before { at: now, cpu, net, disk });
    Some(opendocky_core::pcstats::Stats { cpu: busy, ram: memory_load(), disk: active, down, up })
}

fn ticks(time: windows::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// Tempo di inattività e tempo totale (il tempo del sistema comprende già quello di inattività).
fn cpu_times() -> Option<(u64, u64)> {
    use windows::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    Some((ticks(idle), ticks(kernel) + ticks(user)))
}

fn memory_load() -> u8 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    match unsafe { GlobalMemoryStatusEx(&mut status) } {
        Ok(()) => status.dwMemoryLoad.min(100) as u8,
        Err(_) => 0,
    }
}

/// Quanto tempo il disco di Windows è rimasto inattivo e a che istante lo si è letto (unità da
/// 100 ns): la differenza tra due letture dà «Tempo di attività», la percentuale di Gestione attività.
fn disk_times() -> Option<(i64, i64)> {
    use windows::Win32::{
        Foundation::CloseHandle,
        Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
        System::{
            IO::DeviceIoControl,
            Ioctl::{DISK_PERFORMANCE, IOCTL_DISK_PERFORMANCE},
        },
    };
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let path = HSTRING::from(format!("\\\\.\\{drive}"));
    // senza diritti di lettura: basta per chiedere i contatori e non serve essere amministratori
    let handle = unsafe { CreateFileW(&path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok()?;
    let mut counters = DISK_PERFORMANCE::default();
    let mut returned = 0u32;
    let done = unsafe {
        DeviceIoControl(handle, IOCTL_DISK_PERFORMANCE, None, 0, Some(&mut counters as *mut _ as *mut _), size_of::<DISK_PERFORMANCE>() as u32, Some(&mut returned), None)
    };
    let _ = unsafe { CloseHandle(handle) };
    done.ok()?;
    Some((counters.IdleTime, counters.QueryTime))
}

/// Byte ricevuti e inviati dalle schede di rete fisiche che sono attive (Ethernet e Wi-Fi): quelle
/// virtuali (WSL, Hyper-V, VPN) ripeterebbero lo stesso traffico.
fn network_bytes() -> (u64, u64) {
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) }.0 != 0 || table.is_null() {
        return (0, 0);
    }
    let (mut received, mut sent) = (0u64, 0u64);
    unsafe {
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        for row in rows {
            // 6 = Ethernet, 71 = Wi-Fi; stato 1 = attiva; il primo bit dice che è una scheda vera
            let physical = row.InterfaceAndOperStatusFlags._bitfield & 1 == 1;
            if physical && row.OperStatus.0 == 1 && (row.Type == 6 || row.Type == 71) {
                received += row.InOctets;
                sent += row.OutOctets;
            }
        }
        FreeMibTable(table as *const _);
    }
    (received, sent)
}

/// `None` se non c'è un microfono da leggere.
pub fn microphone_muted() -> Option<bool> {
    audio::microphone_muted().ok()
}

pub fn toggle_microphone() -> Result<bool, String> {
    audio::toggle_microphone()
}

/// La shell ha bisogno di COM; ripeterlo sullo stesso thread non fa danni.
pub fn prepare() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}

/// Windows lascia portare avanti una finestra solo a chi ha appena "usato la tastiera": senza questo
/// tocco a vuoto l'app resterebbe dietro, perché il dispositivo non conta.
fn claim_foreground() {
    let _ = send(&[event(UNUSED_KEY, false, false), event(UNUSED_KEY, false, true)]);
}

/// «Mi piace» di Spotify: la sua scorciatoia (Alt+Shift+B) vale solo nella sua finestra, che passa
/// davanti il tempo di premerla.
pub fn spotify_like() -> Result<(), String> {
    prepare();
    let Some(spotify) = window::find("Spotify.exe") else {
        return Err(tr("Spotify non ha una finestra aperta", "Spotify has no window open").into());
    };
    let chord = keys::parse(&["Alt".to_string(), "Shift".to_string(), "B".to_string()])?;
    claim_foreground();
    window::visit(spotify, || press(&chord))
}

/// La sezione playlist di Spotify (Alt+Shift+1), che qui resta davanti. Se è chiuso lo si apre.
pub fn spotify_playlists() -> Result<(), String> {
    prepare();
    let chord = keys::parse(&["Alt".to_string(), "Shift".to_string(), "1".to_string()])?;
    claim_foreground();
    let spotify = match window::find("Spotify.exe") {
        Some(found) => found,
        None => {
            open("spotify:")?;
            let started = std::time::Instant::now();
            let found = loop {
                std::thread::sleep(std::time::Duration::from_millis(200));
                match window::find("Spotify.exe") {
                    Some(found) => break found,
                    None if started.elapsed().as_secs() >= 10 => return Err(tr("Spotify non si è aperto", "Spotify did not open").into()),
                    None => {}
                }
            };
            // appena aperto non ascolta ancora i tasti
            std::thread::sleep(std::time::Duration::from_secs(3));
            claim_foreground();
            found
        }
    };
    window::once_in_front(spotify, || press(&chord))
}

/// Se l'app è già aperta in una finestra la porta avanti, altrimenti la avvia. Quelle chiuse vicino
/// all'orologio non hanno finestre: riavviandole si mostrano da sole.
pub fn open_app(target: &str) -> Result<(), String> {
    prepare();
    claim_foreground();
    match window::find(target) {
        Some(found) => {
            window::bring_forward(found);
            Ok(())
        }
        None => {
            window::watch_launch(target);
            launch(target)
        }
    }
}

fn no_window(target: &str, name: &str) -> String {
    if target.is_empty() {
        tr("non c'è nessuna finestra su cui agire", "there is no window to act on").into()
    } else {
        tf!("«{}» non ha finestre aperte", "«{}» has no open windows", if name.is_empty() { target } else { name })
    }
}

/// Riduce, ingrandisce, ripristina o chiude la finestra dell'app, o quella in primo piano se `target` è vuoto.
/// Un'app senza finestre non viene avviata: qui non c'è niente da mostrare.
pub fn window(op: WindowOp, target: &str, name: &str) -> Result<(), String> {
    prepare();
    if op == WindowOp::CloseApp {
        let all = window::find_all(target);
        if all.is_empty() {
            return Err(no_window(target, name));
        }
        all.into_iter().for_each(window::close);
        return Ok(());
    }
    let found = if target.is_empty() { window::in_front() } else { window::find(target) };
    let Some(found) = found else {
        return Err(no_window(target, name));
    };
    if !matches!(op, WindowOp::Minimize | WindowOp::Close) {
        claim_foreground();
    }
    window::set_state(found, op);
    Ok(())
}

/// Quale profilo riguarda l'app in primo piano e, quando non si sa, quali app dei profili si vedono.
///
/// Il primo valore è `None` se davanti c'è OpenDocky, la barra o niente, `Some(None)` se è il desktop o
/// un'app senza profilo.
pub fn front(candidates: &[(String, AppRef)]) -> (Option<Option<String>>, Option<Vec<String>>) {
    prepare();
    let plays = |app: &AppRef, seen: &_| crate::matching::plays(app, window::known(&app.path).as_ref(), seen);
    if window::desktop_in_front() {
        return (Some(None), None);
    }
    if let Some(seen) = window::front_description() {
        let found = candidates.iter().find(|(_, app)| plays(app, &seen));
        return (Some(found.map(|(id, _)| id.clone())), None);
    }
    let windows = window::visible();
    let shown = candidates.iter().filter(|(_, app)| windows.iter().any(|seen| plays(app, seen)));
    (None, Some(shown.map(|(id, _)| id.clone()).collect()))
}

/// Apre un indirizzo.
pub fn open(target: &str) -> Result<(), String> {
    prepare();
    claim_foreground();
    launch(target)
}

/// Il programma del browser predefinito.
fn browser() -> Option<String> {
    let mut path = [0u16; 520];
    let mut length = path.len() as u32;
    unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_EXECUTABLE,
            &HSTRING::from("https"),
            &HSTRING::from("open"),
            Some(PWSTR(path.as_mut_ptr())),
            &mut length,
        )
    }
    .ok()
    .ok()?;
    let end = path.iter().position(|c| *c == 0)?;
    Some(String::from_utf16_lossy(&path[..end]))
}

/// Apre un sito in una finestra nuova. Con un browser di cui non si sa come chiederla, lo apre nel
/// modo solito e lo dice.
pub fn open_window(url: &str) -> Result<(), String> {
    prepare();
    claim_foreground();
    match browser().and_then(|program| Some((crate::window_arguments(&program, url)?, program))) {
        Some((arguments, program)) => start(&program, &arguments),
        None => {
            launch(url)?;
            if url.starts_with("http") {
                return Err(tr("sito aperto nel modo solito: con questo browser non so chiedere una finestra nuova", "site opened the usual way: I cannot ask this browser for a new window").into());
            }
            Ok(())
        }
    }
}

/// Come un doppio clic.
fn launch(target: &str) -> Result<(), String> {
    start(target, "")
}

fn start(target: &str, arguments: &str) -> Result<(), String> {
    // un programma si aspetta di partire dalla sua cartella
    let folder = Path::new(target).parent().filter(|p| p.is_absolute() && p.is_dir());
    let folder = folder.map(|p| HSTRING::from(p.as_os_str()));
    let file = HSTRING::from(target);
    let parameters = HSTRING::from(arguments);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // niente finestre di errore, che bloccherebbero le azioni successive: finisce negli eventi
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: if arguments.is_empty() { PCWSTR::null() } else { PCWSTR(parameters.as_ptr()) },
        lpDirectory: folder.as_ref().map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }
        .map_err(|e| tf!("Windows non riesce ad aprire «{target}»: {}", "Windows cannot open «{target}»: {}", e.message()))
}

pub fn local_time() -> Option<opendocky_core::render::Moment> {
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Some(opendocky_core::render::Moment {
        hour: now.wHour as u8,
        minute: now.wMinute as u8,
        weekday: now.wDayOfWeek as u8,
        day: now.wDay as u8,
        month: now.wMonth as u8,
    })
}

#[cfg(test)]
mod browser_tests {
    /// Solo lettura: non apre niente.
    #[test]
    fn finds_the_default_browser() {
        let program = super::browser().unwrap();
        assert!(program.to_lowercase().ends_with(".exe"), "{program}");
        let flag = crate::window_arguments(&program, "https://a.it");
        eprintln!("{program} -> {flag:?}");
    }
}

#[cfg(test)]
mod stats_tests {
    #[test]
    fn the_pc_readings_are_plausible() {
        let first = super::pc_stats().expect("a reading");
        std::thread::sleep(std::time::Duration::from_millis(400));
        let second = super::pc_stats().expect("a reading");
        assert!((1..=100).contains(&second.ram), "memory {second:?}");
        assert!(second.disk <= 100, "disk {second:?}");
        assert!(super::disk_times().is_some(), "the disk counters of the system drive can be read");
        assert!(second.cpu <= 100, "cpu {second:?}");
        assert_eq!(first.cpu, 0, "the first reading has nothing to compare with");
    }
}
