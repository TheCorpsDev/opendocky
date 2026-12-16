//! L'uscita audio predefinita di Windows: si passa alla successiva tra quelle attive, e così via in
//! giro. Windows non ha una chiamata pubblica per cambiarla: si usa `IPolicyConfig`, la stessa
//! interfaccia che usano il pannello Suono e le utility come SoundSwitch.

#![allow(non_snake_case, dead_code)]

use opendocky_core::lang::tr;
use opendocky_core::tf;
use std::ffi::c_void;

use windows::{
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{
            DEVICE_STATE_ACTIVE, PKEY_AudioEndpoint_FormFactor, IMMDeviceEnumerator, MMDeviceEnumerator, eCommunications, eConsole, eMultimedia,
            eRender,
        },
        System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ},
    },
    core::{GUID, HRESULT, PCWSTR, interface, IUnknown, IUnknown_Vtbl},
};

/// `IPolicyConfig`: dei suoi metodi servono solo i primi, ma vanno dichiarati tutti nell'ordine.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn GetMixFormat(&self, device: PCWSTR, format: *mut *mut c_void) -> HRESULT;
    fn GetDeviceFormat(&self, device: PCWSTR, default: i32, format: *mut *mut c_void) -> HRESULT;
    fn ResetDeviceFormat(&self, device: PCWSTR) -> HRESULT;
    fn SetDeviceFormat(&self, device: PCWSTR, endpoint: *mut c_void, mix: *mut c_void) -> HRESULT;
    fn GetProcessingPeriod(&self, device: PCWSTR, default: i32, default_period: *mut i64, min_period: *mut i64) -> HRESULT;
    fn SetProcessingPeriod(&self, device: PCWSTR, period: *mut i64) -> HRESULT;
    fn GetShareMode(&self, device: PCWSTR, mode: *mut c_void) -> HRESULT;
    fn SetShareMode(&self, device: PCWSTR, mode: *mut c_void) -> HRESULT;
    fn GetPropertyValue(&self, device: PCWSTR, fx: i32, key: *const c_void, value: *mut c_void) -> HRESULT;
    fn SetPropertyValue(&self, device: PCWSTR, fx: i32, key: *const c_void, value: *mut c_void) -> HRESULT;
    fn SetDefaultEndpoint(&self, device: PCWSTR, role: i32) -> HRESULT;
    fn SetEndpointVisibility(&self, device: PCWSTR, visible: i32) -> HRESULT;
}

const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// Un'uscita: id di Windows, nome come si legge nel pannello Suono, e se è quella in uso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub current: bool,
    /// Il nome dell'icona che le somiglia: cuffie, casse, monitor o uscita digitale.
    pub icon: &'static str,
}

fn fail(error: windows::core::Error) -> String {
    tf!("le uscite audio di Windows non rispondono: {}", "the Windows audio outputs do not answer: {}", error.message())
}

/// Le uscite attive (cuffie collegate, casse, monitor...), con quella predefinita.
pub fn outputs() -> Result<Vec<Output>, String> {
    crate::windows_impl::prepare();
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(fail)?;
        let current = devices
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .and_then(|d| d.GetId())
            .map(|id| id.to_string().unwrap_or_default())
            .unwrap_or_default();
        let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).map_err(fail)?;
        let mut found = Vec::new();
        for i in 0..list.GetCount().map_err(fail)? {
            let device = list.Item(i).map_err(fail)?;
            let id = device.GetId().map_err(fail)?.to_string().map_err(|e| e.to_string())?;
            let store = device.OpenPropertyStore(STGM_READ).map_err(fail)?;
            let name = store.GetValue(&PKEY_Device_FriendlyName).map(|v| v.to_string()).unwrap_or_default();
            // che genere di uscita è, come lo dice il driver
            let shape = store.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| v.to_string().parse::<u32>().ok());
            found.push(Output { current: id == current, icon: icon_for(shape, &name), name, id });
        }
        Ok(found)
    }
}

/// L'uscita in uso: id e icona.
pub fn current() -> Option<(String, String)> {
    outputs().ok()?.into_iter().find(|o| o.current).map(|o| (o.id, o.icon.to_string()))
}

/// Il driver spesso chiama «casse» anche le cuffie senza fili: se il nome lo dice, vince il nome.
fn icon_for(shape: Option<u32>, name: &str) -> &'static str {
    let name = name.to_lowercase();
    if ["headset", "headphone", "cuffi", "auricolar", "earbud", "buds"].iter().any(|k| name.contains(k)) {
        return "headphones";
    }
    match shape {
        // cuffie, cuffie con microfono
        Some(3 | 5) => "headphones",
        // HDMI o DisplayPort
        Some(9) => "monitor",
        // uscita digitale
        Some(7 | 8) => "plug",
        _ => "speaker",
    }
}

/// Rende questa l'uscita di sistema, per i suoni, i giochi e le chiamate.
pub fn set_default(id: &str) -> Result<(), String> {
    crate::windows_impl::prepare();
    let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL).map_err(fail)?;
        for role in [eConsole, eMultimedia, eCommunications] {
            policy.SetDefaultEndpoint(PCWSTR(wide.as_ptr()), role.0).ok().map_err(fail)?;
        }
    }
    Ok(())
}

/// L'uscita dopo quella in uso, in giro, tra quelle scelte (`allowed`, vuoto = tutte le attive).
/// Restituisce il nome della nuova.
pub fn switch_to_next(allowed: &[String]) -> Result<String, String> {
    let all: Vec<Output> = outputs()?.into_iter().filter(|o| allowed.is_empty() || allowed.contains(&o.id) || o.current).collect();
    let candidates: Vec<&Output> = all.iter().filter(|o| allowed.is_empty() || allowed.contains(&o.id)).collect();
    if candidates.is_empty() {
        return Err(tr("nessuna delle uscite audio scelte è collegata", "none of the chosen audio outputs is connected").into());
    }
    let at = match candidates.iter().position(|o| o.current) {
        Some(i) if candidates.len() == 1 => return Err(tf!("«{}» è già l'unica uscita scelta in uso", "«{}» is already the only chosen output in use", candidates[i].name)),
        Some(i) => (i + 1) % candidates.len(),
        None => 0,
    };
    set_default(&candidates[at].id)?;
    Ok(candidates[at].name.clone())
}
