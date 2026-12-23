//! Il mixer di Windows (Core Audio): volume generale e volume delle singole app, riconosciute dal
//! programma (vedi `matching`). Deriva dal plugin Mixer.

use opendocky_core::lang::tr;
use opendocky_core::tf;
use windows::{
    Win32::{
        Foundation::S_OK,
        Media::Audio::{
            AudioSessionStateExpired, DEVICE_STATE_ACTIVE, Endpoints::IAudioEndpointVolume, IAudioSessionControl2,
            IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eCapture, eCommunications, eConsole, eMultimedia, eRender,
        },
        System::Com::{CLSCTX_ALL, CoCreateInstance},
    },
    core::Interface,
};

use opendocky_core::{controller::AudioChange, model::AppRef};

use crate::{
    matching::{Window, plain, plays},
    window::{known, package_of, program_of},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub percent: u8,
    pub muted: bool,
}

fn state(volume: f32, muted: bool) -> State {
    State { percent: (volume * 100.0).round().clamp(0.0, 100.0) as u8, muted }
}

fn fail(error: windows::core::Error) -> String {
    tf!("il mixer di Windows non risponde: {}", "the Windows mixer does not answer: {}", error.message())
}

fn devices() -> Result<IMMDeviceEnumerator, String> {
    crate::windows_impl::prepare();
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.map_err(fail)
}

fn endpoint() -> Result<IAudioEndpointVolume, String> {
    unsafe {
        let device = devices()?.GetDefaultAudioEndpoint(eRender, eMultimedia).map_err(fail)?;
        device.Activate(CLSCTX_ALL, None).map_err(fail)
    }
}

/// Volume generale dell'uscita predefinita.
pub fn master() -> Result<State, String> {
    let volume = endpoint()?;
    unsafe { Ok(state(volume.GetMasterVolumeLevelScalar().map_err(fail)?, volume.GetMute().map_err(fail)?.as_bool())) }
}

/// Imposta il volume generale senza passare dai tasti.
pub fn set_master(wanted: State) -> Result<(), String> {
    let volume = endpoint()?;
    unsafe {
        volume.SetMasterVolumeLevelScalar(f32::from(wanted.percent) / 100.0, std::ptr::null()).map_err(fail)?;
        volume.SetMute(wanted.muted, std::ptr::null()).map_err(fail)
    }
}

pub fn change_master(delta: i16) -> Result<(), String> {
    let now = master()?;
    let percent = (i16::from(now.percent) + delta).clamp(0, 100) as u8;
    set_master(State { percent, muted: now.muted && delta <= 0 })
}

pub fn toggle_master() -> Result<(), String> {
    let now = master()?;
    set_master(State { muted: !now.muted, ..now })
}

/// I microfoni predefiniti: quello di sistema e quello per le chiamate, che possono essere due.
fn microphones() -> Result<Vec<IAudioEndpointVolume>, String> {
    let devices = devices()?;
    let found: Vec<IAudioEndpointVolume> = [eConsole, eCommunications]
        .into_iter()
        .filter_map(|role| unsafe { devices.GetDefaultAudioEndpoint(eCapture, role).and_then(|d| d.Activate(CLSCTX_ALL, None)) }.ok())
        .collect();
    if found.is_empty() { Err(tr("non c'è nessun microfono", "there is no microphone").into()) } else { Ok(found) }
}

fn all_muted(microphones: &[IAudioEndpointVolume]) -> Result<bool, String> {
    let mut muted = true;
    for microphone in microphones {
        muted &= unsafe { microphone.GetMute() }.map_err(fail)?.as_bool();
    }
    Ok(muted)
}

/// Muto solo se lo sono tutti: meglio dire «aperto» che il contrario.
pub fn microphone_muted() -> Result<bool, String> {
    all_muted(&microphones()?)
}

/// Muta o riattiva; restituisce com'è rimasto.
pub fn toggle_microphone() -> Result<bool, String> {
    let microphones = microphones()?;
    let wanted = !all_muted(&microphones)?;
    for microphone in &microphones {
        unsafe { microphone.SetMute(wanted, std::ptr::null()) }.map_err(fail)?;
    }
    Ok(wanted)
}

/// Una "voce" del mixer: un programma che sta usando l'audio su una delle uscite.
struct Session {
    seen: Window,
    volume: ISimpleAudioVolume,
}

/// Le voci di tutte le uscite attive, non solo di quella predefinita: Discord, per esempio, può
/// uscire sulle cuffie.
fn all_sessions() -> Result<Vec<Session>, String> {
    let mut list = Vec::new();
    unsafe {
        let outputs = devices()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).map_err(fail)?;
        for i in 0..outputs.GetCount().map_err(fail)? {
            // un'uscita staccata nel frattempo non deve fermare le altre
            let Ok(manager) = outputs.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else {
                continue;
            };
            let Ok(sessions) = manager.GetSessionEnumerator() else { continue };
            for j in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(control) = sessions.GetSession(j).and_then(|s| s.cast::<IAudioSessionControl2>()) else {
                    continue;
                };
                if control.IsSystemSoundsSession() == S_OK || control.GetState() == Ok(AudioSessionStateExpired) {
                    continue;
                }
                let Ok(process) = control.GetProcessId() else { continue };
                let Some(program) = program_of(process) else { continue };
                let Ok(volume) = control.cast::<ISimpleAudioVolume>() else { continue };
                list.push(Session { seen: Window { id: None, package: package_of(process), program }, volume });
            }
        }
    }
    Ok(list)
}

fn read(sessions: &[&Session]) -> State {
    unsafe {
        let volume = sessions[0].volume.GetMasterVolume().unwrap_or(0.0);
        // muta solo se lo sono tutte le sue voci
        state(volume, sessions.iter().all(|s| s.volume.GetMute().is_ok_and(|m| m.as_bool())))
    }
}

/// Le app che stanno usando l'audio, con il loro volume.
pub fn sessions() -> Result<Vec<(String, State)>, String> {
    let all = all_sessions()?;
    let mut names: Vec<String> = all.iter().map(|s| plain(&s.seen.program)).collect();
    names.sort_unstable();
    names.dedup();
    let of = |name: &str| read(&all.iter().filter(|s| plain(&s.seen.program) == name).collect::<Vec<_>>());
    Ok(names.into_iter().map(|n| (n.clone(), of(&n))).collect())
}

/// Il mixer com'è adesso: leggerlo costa qualche millisecondo, quindi una volta per tutte le manopole.
pub struct Mixer(Vec<Session>);

impl Mixer {
    pub fn read() -> Result<Self, String> {
        all_sessions().map(Self)
    }

    /// La prima app dell'elenco che sta usando l'audio.
    pub fn app(&self, apps: &[AppRef]) -> Option<(String, State)> {
        first(&self.0, apps).map(|(name, found)| (name, read(&found)))
    }
}

fn first<'a>(all: &'a [Session], apps: &[AppRef]) -> Option<(String, Vec<&'a Session>)> {
    apps.iter().find_map(|app| {
        let wanted = known(&app.path);
        let found: Vec<&Session> = all.iter().filter(|s| plays(app, wanted.as_ref(), &s.seen)).collect();
        (!found.is_empty()).then(|| (app.name.clone(), found))
    })
}

/// Cambia volume o muto alla prima app dell'elenco che sta usando l'audio.
pub fn change_app(apps: &[AppRef], change: AudioChange) -> Result<Option<(String, State)>, String> {
    let all = all_sessions()?;
    let Some((name, found)) = first(&all, apps) else { return Ok(None) };
    let now = read(&found);
    let percent = match change {
        AudioChange::By(delta) => Some((i16::from(now.percent) + delta).clamp(0, 100) as u8),
        AudioChange::To(percent) => Some(percent.min(100)),
        AudioChange::ToggleMute => None,
    };
    for session in &found {
        unsafe {
            match percent {
                Some(percent) => {
                    session.volume.SetMasterVolume(f32::from(percent) / 100.0, std::ptr::null()).map_err(fail)?;
                    // alzare da muto toglie il muto, come fa Windows
                    if now.muted && percent > now.percent {
                        session.volume.SetMute(false, std::ptr::null()).map_err(fail)?;
                    }
                }
                None => session.volume.SetMute(!now.muted, std::ptr::null()).map_err(fail)?,
            }
        }
    }
    Ok(Some((name, read(&found))))
}
