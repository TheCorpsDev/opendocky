//! Il pulsante «casuale» di Spotify, visto e premuto con l'accessibilità di Windows: i comandi dei
//! contenuti multimediali conoscono solo casuale sì o no, il pulsante anche la casuale intelligente.
//! Premerlo non porta Spotify davanti. Si usa dal filo dei contenuti multimediali.

use std::{
    thread,
    time::{Duration, Instant},
};

use opendocky_core::spotify::{self, Shuffle};
use windows::{
    Win32::{
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Variant::VARIANT,
        },
        UI::Accessibility::{
            CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Descendants,
            UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_InvokePatternId, UIA_NamePropertyId,
        },
    },
    core::Interface,
};

/// Ogni tanto si ricerca da capo, anche se quello di prima risponde.
const KEPT: Duration = Duration::from_secs(10);
/// Senza averlo trovato, la lettura non lo ricerca di continuo.
const AGAIN: Duration = Duration::from_secs(5);
/// Un programma fermo non deve fermare anche il tasto del brano.
const PATIENCE_MS: u32 = 2000;

#[derive(Default)]
pub struct Button {
    automation: Option<IUIAutomation2>,
    found: Option<(IUIAutomationElement, Instant)>,
    missed: Option<Instant>,
}

impl Button {
    /// Com'è la casuale secondo il pulsante; `None` se non si trova.
    pub fn read(&mut self) -> Option<Shuffle> {
        if let Some((element, at)) = &self.found
            && at.elapsed() < KEPT
            && let Some(state) = label(element)
        {
            return Some(state);
        }
        if self.missed.is_some_and(|at| at.elapsed() < AGAIN) {
            return None;
        }
        self.search()
    }

    /// Preme il pulsante. `Ok(false)` se non si trova: Spotify chiuso vicino all'orologio, o in una
    /// lingua che non si riconosce.
    pub fn press(&mut self) -> Result<bool, String> {
        // la prima volta Spotify prepara i suoi elementi solo perché qualcuno li chiede
        let mut tries = 0;
        while self.search().is_none() {
            tries += 1;
            if tries == 5 {
                return Ok(false);
            }
            thread::sleep(Duration::from_millis(250));
        }
        let Some((element, _)) = &self.found else { return Ok(false) };
        unsafe { element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|button| button.Invoke()) }
            .map_err(|e| e.message())?;
        // la scritta cambia un attimo dopo
        thread::sleep(Duration::from_millis(300));
        Ok(true)
    }

    fn search(&mut self) -> Option<Shuffle> {
        let found = self.look().ok().flatten();
        self.missed = found.is_none().then(Instant::now);
        let state = found.as_ref().and_then(label);
        self.found = found.map(|element| (element, Instant::now()));
        state
    }

    fn look(&mut self) -> windows::core::Result<Option<IUIAutomationElement>> {
        let Some(window) = crate::window::find("Spotify.exe") else { return Ok(None) };
        let automation = match &self.automation {
            Some(automation) => automation.clone(),
            None => {
                let automation: IUIAutomation2 = unsafe { CoCreateInstance::<_, IUIAutomation2>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)? }.cast()?;
                unsafe {
                    automation.SetConnectionTimeout(PATIENCE_MS)?;
                    automation.SetTransactionTimeout(PATIENCE_MS)?;
                }
                self.automation.insert(automation).clone()
            }
        };
        // le ricerche stanno sull'interfaccia di base
        let automation: IUIAutomation = automation.cast()?;
        unsafe {
            let buttons = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?;
            let cache = automation.CreateCacheRequest()?;
            cache.AddProperty(UIA_NamePropertyId)?;
            let all = automation.ElementFromHandle(window)?.FindAllBuildCache(TreeScope_Descendants, &buttons, &cache)?;
            // anche la pagina di una playlist ha il suo: quello che conta è nella barra in basso
            let mut lowest: Option<(i32, IUIAutomationElement)> = None;
            for i in 0..all.Length()? {
                let element = all.GetElement(i)?;
                if spotify::shuffle_from_button(&element.CachedName()?.to_string()).is_none() {
                    continue;
                }
                let top = element.CurrentBoundingRectangle()?.top;
                if lowest.as_ref().is_none_or(|(best, _)| top >= *best) {
                    lowest = Some((top, element));
                }
            }
            Ok(lowest.map(|(_, element)| element))
        }
    }
}

fn label(element: &IUIAutomationElement) -> Option<Shuffle> {
    let name = unsafe { element.CurrentName() }.ok()?;
    spotify::shuffle_from_button(&name.to_string())
}
