//! Le finestre aperte: trovare quella di un'app e portarla avanti.

use opendocky_core::lang::tr;
use std::{
    collections::{HashMap, HashSet},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, PROPERTYKEY},
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        Storage::Packaging::Appx::GetApplicationUserModelId,
        System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        UI::{
            Shell::{
                IShellItem2, PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
                SHCreateItemFromParsingName,
            },
            WindowsAndMessaging::{
                EnumWindows, GA_ROOTOWNER, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetForegroundWindow,
                GetWindow, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
                IsWindow, IsWindowVisible, IsZoomed, PostMessageW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindowAsync, SwitchToThisWindow, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
                WM_CLOSE, WS_EX_TOPMOST,
            },
        },
    },
    core::{BOOL, GUID, HSTRING, PWSTR},
};

use opendocky_core::model::WindowOp;

use crate::matching::{Wanted, Window, is_script, is_shared, wanted};

const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
const LINK_TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };

/// Cosa cercare per riconoscere l'app salvata come `target`.
pub fn wanted_for(target: &str) -> Option<Wanted> {
    wanted(target, link_target(target).as_deref())
}

/// Come `wanted_for`, ma letto una volta sola: le app si controllano di continuo (volumi, profili).
pub fn known(path: &str) -> Option<Wanted> {
    static KNOWN: LazyLock<Mutex<HashMap<String, Option<Wanted>>>> = LazyLock::new(Mutex::default);
    if path.is_empty() {
        return None;
    }
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known.entry(path.into()).or_insert_with(|| wanted_for(path)).clone()
}

/// Cosa si sa della finestra in primo piano, se è di un altro programma: non la nostra, né il desktop.
pub fn front_description() -> Option<Window> {
    crate::windows_impl::prepare();
    let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) };
    if front.is_invalid() || process_of(front) == std::process::id() || is_shell(front) {
        return None;
    }
    Some(describe(front))
}

/// Davanti c'è il desktop.
pub fn desktop_in_front() -> bool {
    let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) };
    !front.is_invalid() && ["Progman", "WorkerW"].contains(&class_of(front).as_str())
}

/// Le finestre delle app che si vedono: quelle ridotte a icona non contano.
pub fn visible() -> Vec<Window> {
    on_taskbar().into_iter().filter(|w| !unsafe { IsIconic(*w) }.as_bool()).map(describe).collect()
}

/// L'id dell'app dello Store a cui appartiene un processo.
pub fn package_of(process: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let found = GetApplicationUserModelId(handle, &mut length, Some(PWSTR(buffer.as_mut_ptr()))).0 == 0;
        let _ = CloseHandle(handle);
        // la lunghezza comprende lo zero finale
        found.then(|| String::from_utf16_lossy(&buffer[..length.saturating_sub(1) as usize]))
    }
}

/// Il programma a cui punta un collegamento o una voce dell'elenco delle app.
/// Si chiama anche senza che nessuno prema un tasto (volumi, profili automatici, puntini): i percorsi
/// di rete non si toccano.
fn link_target(target: &str) -> Option<String> {
    if !opendocky_apps::is_local(target) {
        return None;
    }
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(target), None).ok()?;
        let text = item.GetString(&LINK_TARGET).ok()?;
        let result = text.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(text.0 as _));
        result
    }
}

/// Le finestre che stanno sulla barra delle applicazioni, dalla più usata di recente.
fn on_taskbar() -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
        let list = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
        if unsafe { is_app_window(window) } {
            list.push(window);
        }
        true.into()
    }
    let mut list: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut list as isize)) };
    list
}

unsafe fn is_app_window(window: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(window).as_bool() || GetWindowTextLengthW(window) == 0 {
            return false;
        }
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        let forced = style & WS_EX_APPWINDOW.0 != 0;
        let owned = GetWindow(window, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if !forced && (style & WS_EX_TOOLWINDOW.0 != 0 || owned) {
            return false;
        }
        // le finestre "coperte" non si vedono, a meno che siano solo ridotte a icona
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        cloaked == 0 || IsIconic(window).as_bool()
    }
}

/// Il percorso del programma di un processo.
pub fn program_of(process: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let found = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length);
        let _ = CloseHandle(handle);
        found.ok().map(|()| String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

fn describe(window: HWND) -> Window {
    let mut seen = Window::default();
    unsafe {
        if let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(window)
            && let Ok(value) = store.GetValue(&APP_ID)
        {
            seen.id = Some(value.to_string()).filter(|id| !id.is_empty());
        }
        seen.program = program_of(process_of(window)).unwrap_or_default();
        seen.package = package_of(process_of(window));
    }
    seen
}

/// Quanto si aspetta la finestra di uno script appena avviato.
const SCRIPT_WINDOW: Duration = Duration::from_secs(10);

/// Quanto deve restare aperta per contare: la console di uno script che avvia altro sparisce subito.
const SETTLED: Duration = Duration::from_millis(1500);

/// Per ogni script, le sue finestre come numero e processo.
type Remembered = HashMap<String, Vec<(isize, u32)>>;

/// Le finestre aperte dagli script avviati da qui.
static REMEMBERED: LazyLock<Mutex<Remembered>> = LazyLock::new(Mutex::default);

/// Da chiamare prima di avviare `target`. Se è uno script, la finestra nuova che compare e resta è la
/// sua: la si tiene a mente per poterla poi mostrare, ridurre o chiudere.
pub fn watch_launch(target: &str) {
    if !is_script(target) && !link_target(target).is_some_and(|l| is_script(&l)) {
        return;
    }
    let before: HashSet<isize> = on_taskbar().into_iter().map(|w| w.0 as isize).collect();
    let target = target.to_string();
    std::thread::spawn(move || {
        if let Some((window, process)) = new_window(&before) {
            let mut remembered = REMEMBERED.lock().unwrap_or_else(|e| e.into_inner());
            remembered.entry(target).or_default().push((window, process));
        }
    });
}

/// La prima finestra non in `before` che resta aperta, meglio se è passata davanti. Una console (cmd,
/// PowerShell…) vale solo se alla fine non è comparso altro: allora è lo script stesso.
fn new_window(before: &HashSet<isize>) -> Option<(isize, u32)> {
    let start = Instant::now();
    let mut seen: HashMap<isize, (Instant, bool)> = HashMap::new();
    let mut console = None;
    while start.elapsed() < SCRIPT_WINDOW {
        std::thread::sleep(Duration::from_millis(150));
        let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) };
        let new: Vec<HWND> = on_taskbar()
            .into_iter()
            .filter(|&w| !before.contains(&(w.0 as isize)) && !is_shell(w) && process_of(w) != std::process::id())
            .collect();
        for &window in &new {
            let entry = seen.entry(window.0 as isize).or_insert((Instant::now(), false));
            entry.1 |= window == front;
            let (since, was_front) = *entry;
            // mai davanti (Windows può impedirlo): la si prende solo se è l'unica e si aspetta di più
            let wait = if was_front { SETTLED } else { SETTLED * 2 };
            if since.elapsed() < wait || !(was_front || new.len() == 1) {
                continue;
            }
            let process = process_of(window);
            let found = (window.0 as isize, process);
            if program_of(process).is_some_and(|p| is_shared(&p)) {
                console = Some(found);
            } else {
                return Some(found);
            }
        }
    }
    console.filter(|&(window, _)| unsafe { IsWindow(Some(HWND(window as *mut _))) }.as_bool())
}

/// Quelle ancora aperte tra le finestre ricordate di `target`.
fn remembered(target: &str) -> Vec<HWND> {
    let mut remembered = REMEMBERED.lock().unwrap_or_else(|e| e.into_inner());
    let Some(list) = remembered.get_mut(target) else { return Vec::new() };
    // chiusa la finestra, il suo numero può passare a un'altra: deve essere ancora dello stesso processo
    list.retain(|&(window, process)| {
        let window = HWND(window as *mut _);
        unsafe { IsWindow(Some(window)) }.as_bool() && process_of(window) == process
    });
    list.iter().rev().map(|&(window, _)| HWND(window as *mut _)).collect()
}

/// C'è ancora una finestra aperta da questo script?
pub fn has_remembered(target: &str) -> bool {
    !remembered(target).is_empty()
}

/// Tutte le finestre delle app, anche quelle ridotte a icona.
pub fn all() -> Vec<Window> {
    crate::windows_impl::prepare();
    on_taskbar().into_iter().map(describe).collect()
}

/// La finestra aperta dell'app, se c'è.
pub fn find(target: &str) -> Option<HWND> {
    crate::windows_impl::prepare();
    if let Some(window) = remembered(target).first() {
        return Some(*window);
    }
    let wanted: Wanted = wanted_for(target)?;
    let windows: Vec<(HWND, Window)> = on_taskbar().into_iter().map(|w| (w, describe(w))).collect();
    let by = |same: &dyn Fn(&Window) -> bool| windows.iter().find(|(_, seen)| same(seen)).map(|(w, _)| *w);
    by(&|seen| wanted.has_id(seen)).or_else(|| by(&|seen| wanted.has_program(seen)))
}

/// Tutte le finestre dell'app (o del programma in primo piano se `target` è vuoto).
pub fn find_all(target: &str) -> Vec<HWND> {
    crate::windows_impl::prepare();
    let windows: Vec<(HWND, Window)> = on_taskbar().into_iter().map(|w| (w, describe(w))).collect();
    if target.is_empty() {
        let Some(front) = in_front() else { return Vec::new() };
        let process = process_of(front);
        return windows.into_iter().filter(|(w, _)| process_of(*w) == process).map(|(w, _)| w).collect();
    }
    let opened = remembered(target);
    if !opened.is_empty() {
        return opened;
    }
    let Some(wanted) = wanted_for(target) else { return Vec::new() };
    let ids: Vec<HWND> = windows.iter().filter(|(_, seen)| wanted.has_id(seen)).map(|(w, _)| *w).collect();
    if !ids.is_empty() {
        return ids;
    }
    windows.into_iter().filter(|(_, seen)| wanted.has_program(seen)).map(|(w, _)| w).collect()
}

/// Chiede alla finestra di chiudersi, come farebbe la X. Niente di forzato.
pub fn close(window: HWND) {
    unsafe {
        let _ = PostMessageW(Some(window), WM_CLOSE, Default::default(), Default::default());
    }
}

fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

/// La finestra dell'ultimo programma usato che non è il nostro, né ridotta a icona.
fn last_used_elsewhere() -> Option<HWND> {
    let ours = std::process::id();
    on_taskbar().into_iter().find(|&w| {
        // quelle "sempre in primo piano" stanno in cima senza essere state usate
        let style = unsafe { GetWindowLongPtrW(w, GWL_EXSTYLE) } as u32;
        process_of(w) != ours && !is_shell(w) && style & WS_EX_TOPMOST.0 == 0 && !unsafe { IsIconic(w) }.as_bool()
    })
}

/// Il desktop e la barra delle applicazioni non sono finestre su cui agire.
fn class_of(window: HWND) -> String {
    let mut name = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..length])
}

fn is_shell(window: HWND) -> bool {
    ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class_of(window).as_str())
}

/// La finestra su cui sta lavorando l'utente. Se davanti c'è la nostra (o il desktop) è l'ultima di
/// un altro programma: così un tasto premuto mentre si configura non riduce OpenDocky stessa.
pub fn in_front() -> Option<HWND> {
    crate::windows_impl::prepare();
    let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) };
    let usable = !front.is_invalid() && process_of(front) != std::process::id() && !is_shell(front) && unsafe { is_app_window(front) };
    if usable { Some(front) } else { last_used_elsewhere() }
}

/// Riduce, ingrandisce o ripristina. Ingrandire e ripristinare portano anche davanti.
pub fn set_state(window: HWND, op: WindowOp) {
    unsafe {
        let show = match op {
            WindowOp::Minimize => SW_MINIMIZE,
            WindowOp::Maximize => SW_MAXIMIZE,
            WindowOp::Restore => SW_RESTORE,
            WindowOp::ToggleMaximize if IsZoomed(window).as_bool() => SW_RESTORE,
            WindowOp::ToggleMaximize => SW_MAXIMIZE,
            WindowOp::Close | WindowOp::CloseApp => return close(window),
        };
        let _ = ShowWindowAsync(window, show);
        if op != WindowOp::Minimize {
            // senza SwitchToThisWindow: ripristinerebbe la finestra mentre si sta ingrandendo
            let _ = SetForegroundWindow(window);
        }
    }
}

/// Porta avanti l'ultima finestra di un altro programma, se davanti c'è la nostra.
pub fn step_aside() -> bool {
    if process_of(unsafe { GetForegroundWindow() }) != std::process::id() {
        return false;
    }
    let previous = last_used_elsewhere();
    if let Some(window) = previous {
        bring_forward(window);
    }
    previous.is_some()
}

/// Porta avanti `window` e fa `then` solo se davanti c'è davvero il suo programma: i tasti non devono
/// finire dove l'utente sta scrivendo.
pub fn once_in_front(window: HWND, then: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let process = process_of(window);
    let there = || process_of(unsafe { GetForegroundWindow() }) == process;
    bring_forward(window);
    let started = Instant::now();
    while !there() && started.elapsed() < Duration::from_millis(400) {
        std::thread::sleep(Duration::from_millis(10));
    }
    // un attimo perché la finestra sia pronta ai tasti, e si ricontrolla
    std::thread::sleep(Duration::from_millis(80));
    if there() { then() } else { Err(tr("la finestra non è venuta davanti: non ho premuto niente", "the window did not come to the front: I pressed nothing").into()) }
}

/// Come `once_in_front`, poi rimette le cose com'erano.
pub fn visit(window: HWND, then: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let previous = unsafe { GetForegroundWindow() };
    let minimized = unsafe { IsIconic(window) }.as_bool();
    let done = once_in_front(window, then);
    std::thread::sleep(Duration::from_millis(150));
    if minimized {
        let _ = unsafe { ShowWindowAsync(window, SW_MINIMIZE) };
    }
    if !previous.is_invalid() && previous != window {
        bring_forward(previous);
    }
    done
}

pub fn bring_forward(window: HWND) {
    unsafe {
        if IsIconic(window).as_bool() {
            // torna com'era prima: a tutto schermo se lo era
            let _ = ShowWindowAsync(window, SW_RESTORE);
        }
        let _ = SetForegroundWindow(window);
        if GetForegroundWindow() != window {
            SwitchToThisWindow(window, true);
        }
    }
}
