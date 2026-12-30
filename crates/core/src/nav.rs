//! Dove si trova il dispositivo (profilo, pagina, cartelle aperte) e cosa succede con un'azione.

use crate::lang::tr;
use crate::tf;
use crate::{
    model::{Action, Button, Folder, Key, Knob, Overrides, Page, Profile, LCD_KEYS},
    store::Library,
};
use serde::{Deserialize, Serialize};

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

/// Una cartella aperta e la sua pagina in vista, contata da 0.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FolderAt {
    pub id: String,
    #[serde(default)]
    pub page: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Nav {
    pub profile: String,
    /// Pagina contata da 0.
    pub page: usize,
    /// Dalla più esterna: ognuna ricorda la sua pagina, per tornarci uscendo da quelle dentro.
    pub folders: Vec<FolderAt>,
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
            if let Some(i) = self.folders.iter().position(|f| !profile.folders.contains_key(&f.id)) {
                self.folders.truncate(i);
            }
            for open in &mut self.folders {
                open.page = open.page.min(profile.folders[&open.id].pages.len().saturating_sub(1));
            }
        }
    }

    pub fn current_profile<'a>(&self, library: &'a Library) -> Option<&'a Profile> {
        library.profile(&self.profile)
    }

    /// La cartella aperta e la sua pagina in vista.
    fn folder<'a>(&self, library: &'a Library) -> Option<(&'a Folder, usize)> {
        let open = self.folders.last()?;
        Some((self.current_profile(library)?.folders.get(&open.id)?, open.page))
    }

    fn page_data<'a>(&self, library: &'a Library) -> Option<&'a Page> {
        self.current_profile(library)?.pages.get(self.page)
    }

    pub fn keys<'a>(&self, library: &'a Library) -> [Option<&'a Key>; LCD_KEYS] {
        let keys = match self.folder(library) {
            Some((folder, page)) => folder.pages.get(page).map(|p| &p.keys),
            None => self.page_data(library).map(|p| &p.keys),
        };
        std::array::from_fn(|i| keys.and_then(|k| k[i].as_ref()))
    }

    /// Lo sfondo unico di quello che si vede.
    pub fn wall<'a>(&self, library: &'a Library) -> Option<&'a str> {
        match self.folder(library) {
            Some((folder, page)) => folder.pages.get(page)?.wall.as_deref(),
            None => self.page_data(library)?.wall.as_deref(),
        }
    }

    /// I tondi e le manopole diversi qui: quelli della cartella aperta, o della pagina.
    pub fn overrides<'a>(&self, library: &'a Library) -> Option<&'a Overrides> {
        match self.folder(library) {
            Some((folder, _)) => Some(&folder.overrides),
            None => self.page_data(library).map(|p| &p.overrides),
        }
    }

    /// Le pagine che girano «Pagina precedente» e «Pagina successiva»: a quale si è (da 0) e quante
    /// sono. Dentro una cartella che ne ha più d'una sono le sue, altrimenti quelle del profilo.
    pub fn paging(&self, library: &Library) -> (usize, usize) {
        match self.folder(library) {
            Some((folder, page)) if folder.pages.len() > 1 => (page, folder.pages.len()),
            _ => (self.page, self.current_profile(library).map_or(1, |p| p.pages.len().max(1))),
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
        for open in &self.folders {
            if let Some(folder) = profile.folders.get(&open.id) {
                text.push_str(" › ");
                text.push_str(&folder.name);
                if folder.pages.len() > 1 {
                    text.push_str(&format!(" {}/{}", open.page + 1, folder.pages.len()));
                }
            }
        }
        text
    }

    /// Dove si è arrivati, detto per gli eventi della finestra.
    pub fn announce(&self, library: &Library) -> String {
        let Some(profile) = self.current_profile(library) else { return tr("Nessun profilo", "No profile").into() };
        match self.folder(library) {
            Some((folder, page)) if folder.pages.len() > 1 => {
                tf!("Cartella «{}», pagina «{}» di {}", "Folder «{}», page «{}» of {}", folder.name, page + 1, folder.pages.len())
            }
            Some((folder, _)) => tf!("Aperta la cartella «{}»", "Opened the folder «{}»", folder.name),
            None => tf!("Profilo «{}», pagina «{}» di {}", "Profile «{}», page «{}» of {}", profile.name, self.page + 1, profile.pages.len()),
        }
    }

    pub fn apply(&mut self, library: &Library, action: &Action) -> Effect {
        let Some(profile) = self.current_profile(library) else { return Effect::Nothing };
        let pages = profile.pages.len().max(1);
        match action {
            Action::None | Action::PageIndicator | Action::Clock => Effect::Nothing,
            Action::OpenFolder { folder } => {
                if profile.folders.contains_key(folder) && self.folders.last().is_none_or(|open| open.id != *folder) {
                    self.folders.push(FolderAt { id: folder.clone(), page: 0 });
                    Effect::Redraw
                } else {
                    Effect::Nothing
                }
            }
            Action::Back => match self.folders.pop() {
                Some(_) => Effect::Redraw,
                None => Effect::Nothing,
            },
            Action::PagePrevious => self.turn(library, |page, pages| (page + pages - 1) % pages),
            Action::PageNext => self.turn(library, |page, pages| (page + 1) % pages),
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

    /// Gira pagina: tra quelle della cartella aperta se ne ha più d'una, altrimenti tra quelle del
    /// profilo, uscendo dalla cartella.
    fn turn(&mut self, library: &Library, to: impl FnOnce(usize, usize) -> usize) -> Effect {
        let (page, pages) = self.paging(library);
        let to = to(page, pages);
        match self.folder(library) {
            Some((folder, _)) if folder.pages.len() > 1 => {
                if let Some(open) = self.folders.last_mut() {
                    open.page = to;
                }
                Effect::Redraw
            }
            _ => self.go_to(to),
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

    /// La libreria di esempio, con `count` pagine nella cartella «dev».
    fn with_pages(count: usize) -> Library {
        let mut lib = crate::example::library();
        let id = lib.settings.active_profile.clone();
        let profile = lib.profiles.iter_mut().find(|p| p.id == id).unwrap();
        profile.folders.get_mut("dev").unwrap().pages.resize_with(count, Default::default);
        lib
    }

    #[test]
    fn inside_a_folder_with_more_pages_the_page_keys_turn_its_pages() {
        let lib = with_pages(3);
        let mut nav = Nav::new(&lib);
        nav.page = 1;
        nav.apply(&lib, &Action::OpenFolder { folder: "dev".into() });
        assert_eq!((nav.folders[0].page, nav.paging(&lib)), (0, (0, 3)), "si apre dalla prima");
        assert_eq!(nav.apply(&lib, &Action::PagePrevious), Effect::Redraw);
        assert_eq!((nav.page, nav.paging(&lib)), (1, (2, 3)), "in cerchio, senza uscire");
        assert!(nav.announce(&lib).contains("pagina «3» di 3") && nav.place(&lib).ends_with("Dev 3/3"));
        nav.apply(&lib, &Action::PageNext);
        assert_eq!(nav.paging(&lib), (0, 3));
        // «Vai alla pagina» porta sempre a quelle del profilo
        assert_eq!(nav.apply(&lib, &Action::PageGoto { page: 1 }), Effect::Redraw);
        assert_eq!((nav.page, nav.folders.len()), (0, 0));

        // riaprendola si riparte dalla prima; se una pagina sparisce si va all'ultima rimasta
        nav.folders = vec![FolderAt { id: "dev".into(), page: 2 }];
        nav.apply(&lib, &Action::Back);
        nav.apply(&lib, &Action::OpenFolder { folder: "dev".into() });
        assert_eq!(nav.folders[0].page, 0);
        nav.folders[0].page = 2;
        nav.clamp(&with_pages(2));
        assert_eq!(nav.folders[0].page, 1);
    }

    #[test]
    fn inside_a_folder_with_one_page_the_page_keys_leave_it_as_before() {
        let lib = with_pages(1);
        let mut nav = Nav::new(&lib);
        nav.apply(&lib, &Action::OpenFolder { folder: "dev".into() });
        let pages = nav.current_profile(&lib).unwrap().pages.len();
        assert_eq!(nav.paging(&lib), (0, pages));
        assert_eq!(nav.apply(&lib, &Action::PageNext), Effect::Redraw);
        assert_eq!((nav.page, nav.folders.len()), (1, 0));
    }
}
