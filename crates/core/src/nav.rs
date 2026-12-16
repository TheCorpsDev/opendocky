//! Dove si trova il dispositivo (profilo, pagina, cartelle aperte) e cosa succede con un'azione.

use crate::lang::tr;
use crate::tf;
use crate::{
    model::{Action, Button, Folder, Key, Knob, Overrides, Page, Profile, LCD_KEYS},
    store::Library,
};

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Niente da fare.
    Nothing,
    /// I display vanno ridisegnati.
    Redraw,
    /// È cambiato profilo (va ridisegnato e ricordato).
    ProfileChanged(String),
    BrightnessBy(i8),
    BrightnessTo(u8),
    ScreenOff,
    /// Azione di una fase successiva.
    External(Action),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Nav {
    pub profile: String,
    /// Pagina contata da 0.
    pub page: usize,
    pub folders: Vec<String>,
}

impl Nav {
    pub fn new(library: &Library) -> Self {
        let mut nav = Nav { profile: library.settings.active_profile.clone(), ..Default::default() };
        nav.clamp(library);
        nav
    }

    /// Dopo un ricaricamento: torna a una posizione che esiste ancora.
    pub fn clamp(&mut self, library: &Library) {
        if library.profile(&self.profile).is_none() {
            self.profile = library.profiles.first().map(|p| p.id.clone()).unwrap_or_default();
            self.page = 0;
            self.folders.clear();
        }
        if let Some(profile) = library.profile(&self.profile) {
            self.page = self.page.min(profile.pages.len().saturating_sub(1));
            if let Some(i) = self.folders.iter().position(|f| !profile.folders.contains_key(f)) {
                self.folders.truncate(i);
            }
        }
    }

    pub fn current_profile<'a>(&self, library: &'a Library) -> Option<&'a Profile> {
        library.profile(&self.profile)
    }

    fn folder<'a>(&self, library: &'a Library) -> Option<&'a Folder> {
        self.current_profile(library)?.folders.get(self.folders.last()?)
    }

    fn page_data<'a>(&self, library: &'a Library) -> Option<&'a Page> {
        self.current_profile(library)?.pages.get(self.page)
    }

    pub fn keys<'a>(&self, library: &'a Library) -> [Option<&'a Key>; LCD_KEYS] {
        let keys = match (self.folder(library), self.page_data(library)) {
            (Some(folder), _) => Some(&folder.keys),
            (None, Some(page)) => Some(&page.keys),
            _ => None,
        };
        std::array::from_fn(|i| keys.and_then(|k| k[i].as_ref()))
    }

    /// Lo sfondo unico di quello che si vede.
    pub fn wall<'a>(&self, library: &'a Library) -> Option<&'a str> {
        match self.folder(library) {
            Some(folder) => folder.wall.as_deref(),
            None => self.page_data(library)?.wall.as_deref(),
        }
    }

    fn overrides<'a>(&self, library: &'a Library) -> Option<&'a Overrides> {
        match self.folder(library) {
            Some(folder) => Some(&folder.overrides),
            None => self.page_data(library).map(|p| &p.overrides),
        }
    }

    pub fn button<'a>(&self, library: &'a Library, index: usize) -> Option<&'a Button> {
        self.overrides(library)
            .and_then(|o| o.buttons.get(index)?.as_ref())
            .or_else(|| self.current_profile(library)?.buttons.get(index))
    }

    pub fn knob<'a>(&self, library: &'a Library, index: usize) -> Option<&'a Knob> {
        self.overrides(library)
            .and_then(|o| o.knobs.get(index)?.as_ref())
            .or_else(|| self.current_profile(library)?.knobs.get(index))
    }

    /// Descrizione della posizione, per il log.
    pub fn place(&self, library: &Library) -> String {
        let Some(profile) = self.current_profile(library) else { return tr("nessun profilo", "no profile").into() };
        let mut text = tf!("{}, pagina {}/{}", "{}, page {}/{}", profile.name, self.page + 1, profile.pages.len());
        for id in &self.folders {
            if let Some(folder) = profile.folders.get(id) {
                text.push_str(" › ");
                text.push_str(&folder.name);
            }
        }
        text
    }

    /// Dove si è arrivati, detto per gli eventi della finestra.
    pub fn announce(&self, library: &Library) -> String {
        let Some(profile) = self.current_profile(library) else { return tr("Nessun profilo", "No profile").into() };
        match self.folders.last().and_then(|id| profile.folders.get(id)) {
            Some(folder) => tf!("Aperta la cartella «{}»", "Opened the folder «{}»", folder.name),
            None => tf!("Profilo «{}», pagina «{}» di {}", "Profile «{}», page «{}» of {}", profile.name, self.page + 1, profile.pages.len()),
        }
    }

    pub fn apply(&mut self, library: &Library, action: &Action) -> Effect {
        let Some(profile) = self.current_profile(library) else { return Effect::Nothing };
        let pages = profile.pages.len().max(1);
        match action {
            Action::None | Action::PageIndicator | Action::Clock => Effect::Nothing,
            Action::OpenFolder { folder } => {
                if profile.folders.contains_key(folder) && self.folders.last() != Some(folder) {
                    self.folders.push(folder.clone());
                    Effect::Redraw
                } else {
                    Effect::Nothing
                }
            }
            Action::Back => match self.folders.pop() {
                Some(_) => Effect::Redraw,
                None => Effect::Nothing,
            },
            Action::PagePrevious => self.go_to((self.page + pages - 1) % pages),
            Action::PageNext => self.go_to((self.page + 1) % pages),
            Action::PageGoto { page } => self.go_to(page.saturating_sub(1).min(pages - 1)),
            Action::SwitchProfile { profile: id } => {
                if library.profile(id).is_some() && *id != self.profile {
                    *self = Nav { profile: id.clone(), page: 0, folders: Vec::new() };
                    Effect::ProfileChanged(id.clone())
                } else {
                    Effect::Nothing
                }
            }
            Action::Brightness { value: Some(value), .. } => Effect::BrightnessTo(*value),
            Action::Brightness { change, .. } => Effect::BrightnessBy(*change),
            Action::ScreenOff => Effect::ScreenOff,
            other => Effect::External(other.clone()),
        }
    }

    fn go_to(&mut self, page: usize) -> Effect {
        if page == self.page && self.folders.is_empty() {
            return Effect::Nothing;
        }
        self.page = page;
        self.folders.clear();
        Effect::Redraw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cartella_e_ritorno() {
        let lib = crate::example::library();
        let mut nav = Nav::new(&lib);
        let open = nav.keys(&lib)[0].unwrap().action.clone();
        assert_eq!(nav.apply(&lib, &open), Effect::Redraw);
        assert_eq!(nav.folders.len(), 1);
        assert_eq!(nav.keys(&lib)[0].unwrap().action, Action::Back);
        assert_eq!(nav.apply(&lib, &Action::Back), Effect::Redraw);
        assert_eq!(nav.apply(&lib, &Action::Back), Effect::Nothing);
    }

    #[test]
    fn pagine_in_cerchio() {
        let lib = crate::example::library();
        let mut nav = Nav::new(&lib);
        let total = nav.current_profile(&lib).unwrap().pages.len();
        nav.apply(&lib, &Action::PagePrevious);
        assert_eq!(nav.page, total - 1);
        nav.apply(&lib, &Action::PageNext);
        assert_eq!(nav.page, 0);
        nav.apply(&lib, &Action::PageGoto { page: 99 });
        assert_eq!(nav.page, total - 1);
    }

    #[test]
    fn manopole_ereditate_e_sostituite() {
        let mut lib = crate::example::library();
        let nav = Nav::new(&lib);
        let inherited = nav.knob(&lib, 1).unwrap().clone();
        let custom = Knob { title: "Solo qui".into(), ..Default::default() };
        let id = nav.profile.clone();
        let profile = lib.profiles.iter_mut().find(|p| p.id == id).unwrap();
        profile.pages[0].overrides.knobs[1] = Some(custom.clone());
        assert_eq!(nav.knob(&lib, 1), Some(&custom));
        assert_ne!(nav.knob(&lib, 0), Some(&custom));
        assert_ne!(inherited, custom);
    }

    #[test]
    fn cambio_profilo_e_posizione_valida_dopo_ricaricamento() {
        let mut lib = crate::example::library();
        let mut nav = Nav::new(&lib);
        let other = lib.profiles[1].id.clone();
        assert_eq!(
            nav.apply(&lib, &Action::SwitchProfile { profile: other.clone() }),
            Effect::ProfileChanged(other.clone())
        );
        lib.profiles.retain(|p| p.id != other);
        nav.page = 7;
        nav.clamp(&lib);
        assert_eq!(nav.profile, lib.profiles[0].id);
        assert_eq!(nav.page, 0);
    }
}
