//! Salvataggio su disco:
//!
//! ```text
//! <cartella dati>/settings.json
//! <cartella dati>/profiles/<id>.json
//! <cartella dati>/images/...
//! <cartella dati>/backups/<id>-<millisecondi>.json   (ultime 10 per profilo)
//! <cartella dati>/version.txt                        (l'ultima versione avviata)
//! ```
//!
//! Le scritture passano da un file temporaneo, così un'interruzione non lascia file a metà.

use crate::tf;
use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::model::{Profile, Settings};

const BACKUPS_PER_PROFILE: usize = 10;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Library {
    pub settings: Settings,
    pub profiles: Vec<Profile>,
}

impl Library {
    /// Mette i profili nell'ordine scelto.
    pub fn sort_profiles(&mut self) {
        let order = &self.settings.profile_order;
        self.profiles.sort_by_cached_key(|p| (order.iter().position(|id| *id == p.id).unwrap_or(usize::MAX), p.id.clone()));
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }
}

pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn images_dir(&self) -> PathBuf {
        self.dir.join("images")
    }

    fn profiles_dir(&self) -> PathBuf {
        self.dir.join("profiles")
    }

    fn settings_path(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    fn profile_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = fs::read_dir(self.profiles_dir())
            .map(|entries| {
                entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().is_some_and(|x| x == "json"))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        files
    }

    /// Nessun profilo salvato (primo avvio).
    pub fn is_empty(&self) -> bool {
        self.profile_files().is_empty()
    }

    /// Il primo avvio della copia dello Store parte dai profili di quella dell'installer, che restano dove
    /// sono. Non fa niente se qui c'è già qualcosa o se di là non c'è niente. Vero se li ha copiati.
    pub fn adopt(&self, other: &Path) -> Result<bool, String> {
        if self.dir.exists() || Store::new(other).is_empty() {
            return Ok(false);
        }
        // si copia accanto e si rinomina alla fine: un'interruzione non lascia dati a metà
        let partial = self.dir.with_extension("tmp");
        let _ = fs::remove_dir_all(&partial);
        let copy = || -> std::io::Result<()> {
            fs::create_dir_all(&partial)?;
            if other.join("settings.json").is_file() {
                fs::copy(other.join("settings.json"), partial.join("settings.json"))?;
            }
            for folder in ["profiles", "images"] {
                fs::create_dir_all(partial.join(folder))?;
                let Ok(files) = fs::read_dir(other.join(folder)) else { continue };
                for file in files {
                    let file = file?;
                    if file.file_type()?.is_file() {
                        fs::copy(file.path(), partial.join(folder).join(file.file_name()))?;
                    }
                }
            }
            fs::rename(&partial, &self.dir)
        };
        copy().map(|()| true).map_err(|e| format!("{}: {e}", other.display()))
    }

    /// Vero al primo avvio di questa versione su profili che c'erano già: l'app è appena stata
    /// aggiornata. Va chiesto una volta sola, prima che il motore crei i profili di esempio.
    pub fn just_updated(&self, version: &str) -> bool {
        let path = self.dir.join("version.txt");
        if fs::read_to_string(&path).is_ok_and(|last| last.trim() == version) {
            return false;
        }
        // senza riuscire a scriverlo sembrerebbe aggiornata a ogni avvio
        write_atomic(&path, version.as_bytes()).is_ok() && !self.is_empty()
    }

    pub fn load(&self) -> Result<Library, String> {
        let settings = match fs::read_to_string(self.settings_path()) {
            Ok(text) => parse(&text, &self.settings_path())?,
            Err(_) => Settings::default(),
        };
        let mut profiles = Vec::new();
        for path in self.profile_files() {
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut profile: Profile = parse(&text, &path)?;
            if profile.id.is_empty() {
                profile.id = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            }
            if profile.pages.is_empty() {
                profile.pages.push(Default::default());
            }
            profiles.push(profile);
        }
        if profiles.is_empty() {
            return Err(tf!("nessun profilo in {}", "no profile in {}", self.profiles_dir().display()));
        }
        let mut library = Library { settings, profiles };
        library.sort_profiles();
        Ok(library)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), String> {
        write_atomic(&self.settings_path(), &to_json(settings)?)
    }

    /// Salva tenendo una copia di com'era.
    pub fn save_profile(&self, profile: &Profile) -> Result<(), String> {
        let id = safe_id(&profile.id)?;
        let path = self.profiles_dir().join(format!("{id}.json"));
        if path.exists() {
            self.backup(&path, id)?;
        }
        self.write_profile(profile)
    }

    /// Salva senza copia: per le modifiche ravvicinate, che riempirebbero le copie di quasi doppioni.
    pub fn write_profile(&self, profile: &Profile) -> Result<(), String> {
        let id = safe_id(&profile.id)?;
        write_atomic(&self.profiles_dir().join(format!("{id}.json")), &to_json(profile)?)
    }

    /// Toglie un profilo dalla cartella dei dati, tenendone una copia tra quelle di sicurezza.
    pub fn delete_profile(&self, id: &str) -> Result<(), String> {
        let id = safe_id(id)?;
        let path = self.profiles_dir().join(format!("{id}.json"));
        if path.exists() {
            self.backup(&path, id)?;
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn save(&self, library: &Library) -> Result<(), String> {
        self.save_settings(&library.settings)?;
        library.profiles.iter().try_for_each(|p| self.save_profile(p))
    }

    fn backup(&self, path: &Path, id: &str) -> Result<(), String> {
        let dir = self.dir.join("backups");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        fs::copy(path, dir.join(format!("{id}-{stamp:015}.json"))).map_err(|e| e.to_string())?;

        let prefix = format!("{id}-");
        let mut old: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                // "<id>-<15 cifre>.json": non confonde "win" con "win-2"
                name.strip_prefix(&prefix)
                    .and_then(|r| r.strip_suffix(".json"))
                    .is_some_and(|r| r.len() == 15 && r.bytes().all(|b| b.is_ascii_digit()))
            })
            .collect();
        old.sort();
        while old.len() > BACKUPS_PER_PROFILE {
            let _ = fs::remove_file(old.remove(0));
        }
        Ok(())
    }

    /// Cambia quando un file di impostazioni o di profilo viene modificato: serve a ricaricare.
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        let mut files = self.profile_files();
        files.push(self.settings_path());
        for path in files {
            path.hash(&mut hasher);
            if let Ok(meta) = fs::metadata(&path) {
                meta.len().hash(&mut hasher);
                meta.modified().ok().hash(&mut hasher);
            }
        }
        hasher.finish()
    }
}

fn parse<T: serde::de::DeserializeOwned>(text: &str, path: &Path) -> Result<T, String> {
    // Il Blocco note di Windows può aggiungere un BOM all'inizio del file.
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", path.display()))
}

fn to_json<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(value).map_err(|e| e.to_string())
}

/// L'id diventa un nome di file: solo lettere, cifre, `-` e `_`.
fn safe_id(id: &str) -> Result<&str, String> {
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        Ok(id)
    } else {
        Err(tf!("id di profilo non valido: «{id}»", "invalid profile id: «{id}»"))
    }
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("opendocky-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::new(dir)
    }

    #[test]
    fn salva_e_ricarica_senza_perdite() {
        let store = temp_store("roundtrip");
        assert!(store.is_empty());
        let library = crate::example::library();
        store.save(&library).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.settings, library.settings);
        for profile in &library.profiles {
            assert_eq!(loaded.profile(&profile.id), Some(profile));
        }
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn si_accorge_di_essere_stata_aggiornata_una_volta_sola() {
        let store = temp_store("versione");
        assert!(!store.just_updated("1.0.0"), "la prima installazione non è un aggiornamento");
        store.save(&crate::example::library()).unwrap();
        assert!(!store.just_updated("1.0.0"));
        assert!(store.just_updated("1.1.0"));
        assert!(!store.just_updated("1.1.0"));
        // le versioni fino alla 1.3.1 non lasciavano scritto niente
        fs::remove_file(store.dir.join("version.txt")).unwrap();
        assert!(store.just_updated("1.1.0"));
        assert!(!store.just_updated("1.1.0"));
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn la_copia_dello_store_parte_dai_profili_di_quella_installata() {
        let (installed, packaged) = (temp_store("installata"), temp_store("pacchetto"));
        let _ = fs::remove_dir_all(&packaged.dir);
        assert!(!packaged.adopt(&installed.dir).unwrap(), "di là non c'è ancora niente");
        assert!(!packaged.dir.exists());

        let library = crate::example::library();
        installed.save(&library).unwrap();
        fs::create_dir_all(installed.images_dir()).unwrap();
        fs::write(installed.images_dir().join("a.png"), b"immagine").unwrap();
        assert!(packaged.adopt(&installed.dir).unwrap());
        assert_eq!(packaged.load().unwrap(), installed.load().unwrap());
        assert_eq!(fs::read(packaged.images_dir().join("a.png")).unwrap(), b"immagine");

        // la seconda volta valgono quelli di qui
        fs::remove_dir_all(installed.profiles_dir()).unwrap();
        installed.save_profile(&library.profiles[0]).unwrap();
        assert!(!packaged.adopt(&installed.dir).unwrap());
        assert_eq!(packaged.load().unwrap().profiles.len(), library.profiles.len());
        for store in [installed, packaged] {
            let _ = fs::remove_dir_all(&store.dir);
        }
    }

    #[test]
    fn i_profili_tornano_nell_ordine_scelto() {
        let store = temp_store("ordine");
        let mut library = crate::example::library();
        let mut ids: Vec<String> = library.profiles.iter().map(|p| p.id.clone()).collect();
        ids.reverse();
        // uno che non è nell'elenco va in fondo
        library.settings.profile_order = ids[..ids.len() - 1].to_vec();
        store.save(&library).unwrap();
        let loaded: Vec<String> = store.load().unwrap().profiles.into_iter().map(|p| p.id).collect();
        assert_eq!(loaded, ids);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn tiene_solo_le_ultime_copie() {
        let store = temp_store("backup");
        let profile = crate::example::library().profiles.remove(0);
        for _ in 0..16 {
            store.save_profile(&profile).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let copies = fs::read_dir(store.dir.join("backups")).unwrap().count();
        assert_eq!(copies, BACKUPS_PER_PROFILE);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn rifiuta_id_che_escono_dalla_cartella() {
        assert!(safe_id("../fuori").is_err());
        assert!(safe_id("").is_err());
        assert!(safe_id("windows_2").is_ok());
    }

    #[test]
    fn json_scritto_a_mano_con_campi_mancanti() {
        let p: Profile = parse("\u{feff}{\"id\":\"x\",\"name\":\"X\"}", Path::new("x.json")).unwrap();
        assert_eq!(p.knobs[0].step, 2);
        assert!(p.pages.is_empty());
    }
}
