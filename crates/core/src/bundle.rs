//! Un file con dei profili e le loro immagini: per portarli su un altro PC o tenerne una copia.
//!
//! Le password salvate nei tasti sono cifrate da Windows e altrove non si rileggono. Per portarle con
//! sé tutto il file si chiude con una password scelta esportando (versione 2); senza, restano fuori.

use crate::lang::tr;
use std::{
    collections::{BTreeMap, hash_map::DefaultHasher},
    fs,
    hash::Hasher,
    io::Cursor,
    path::Path,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

use crate::{
    edit::for_each_action,
    model::{Key, Overrides, Profile, LCD_KEYS, WALL_EMBLEM},
    vault::{self, Sealed},
};

const FORMAT: &str = "opendocky-profiles";
/// Oltre questo un file di profili non si legge nemmeno.
pub const MAX_FILE: usize = 50 * 1024 * 1024;
const MAX_IMAGE: usize = 2 * 1024 * 1024;
/// Lato massimo: quelle salvate dall'app arrivano a 640. Pochi byte possono contenere un'immagine enorme,
/// da ingrandire in memoria a ogni disegno.
const MAX_IMAGE_SIDE: u32 = 2048;

#[derive(Serialize, Deserialize)]
struct Bundle {
    format: String,
    version: u32,
    profiles: Vec<Profile>,
    /// Il profilo di sistema (id), per ritrovarlo sostituendo.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    default: String,
    /// Nome del file → PNG in base64.
    #[serde(default)]
    images: BTreeMap<String, String>,
}

/// Il file protetto: dentro `locked` c'è un file normale, con le password in chiaro.
#[derive(Serialize, Deserialize)]
struct Locked {
    format: String,
    version: u32,
    locked: Sealed,
}

/// Quante password salvate ci sono, ovunque stiano.
pub fn count_secrets(profiles: &[Profile]) -> usize {
    let mut count = 0;
    for profile in &mut profiles.to_vec() {
        for_each_action(profile, |action| {
            count += usize::from(action.secret_mut().is_some_and(|secret| !secret.is_empty()));
        });
    }
    count
}

/// Trasforma ogni password salvata; si ferma al primo errore.
pub fn map_secrets(profiles: &mut [Profile], change: impl Fn(&str) -> Result<String, String>) -> Result<(), String> {
    let mut failed = None;
    for profile in profiles {
        for_each_action(profile, |action| {
            if let Some(secret) = action.secret_mut()
                && !secret.is_empty() && failed.is_none() {
                    match change(secret) {
                        Ok(new) => *secret = new,
                        Err(e) => failed = Some(e),
                    }
                }
        });
    }
    failed.map_or(Ok(()), Err)
}

/// I nomi delle immagini che un profilo usa, da leggere o cambiare.
fn for_each_image(profile: &mut Profile, mut visit: impl FnMut(&mut Option<String>)) {
    visit(&mut profile.image);
    profile.buttons.iter_mut().for_each(|b| visit(&mut b.image));
    profile.knobs.iter_mut().for_each(|k| visit(&mut k.image));
    let mut sheets: Vec<(&mut [Option<Key>; LCD_KEYS], &mut Option<String>)> = Vec::new();
    let mut own: Vec<&mut Overrides> = Vec::new();
    for page in &mut profile.pages {
        sheets.push((&mut page.keys, &mut page.wall));
        own.push(&mut page.overrides);
    }
    for folder in profile.folders.values_mut() {
        sheets.extend(folder.pages.iter_mut().map(|p| (&mut p.keys, &mut p.wall)));
        own.push(&mut folder.overrides);
    }
    for (keys, wall) in sheets {
        // lo sfondo incluso non è un file
        if wall.as_deref() != Some(WALL_EMBLEM) {
            visit(wall);
        }
        keys.iter_mut().flatten().for_each(|k| visit(&mut k.image));
    }
    for Overrides { buttons, knobs } in own {
        buttons.iter_mut().flatten().for_each(|b| visit(&mut b.image));
        knobs.iter_mut().flatten().for_each(|k| visit(&mut k.image));
    }
}

/// Il contenuto del file per questi profili, senza le password. Le immagini che non si trovano
/// vengono saltate.
pub fn export(profiles: &[Profile], default: &str, images_dir: &Path) -> Result<String, String> {
    let mut profiles = profiles.to_vec();
    map_secrets(&mut profiles, |_| Ok(String::new()))?;
    write(profiles, default, images_dir)
}

/// Come `export`, ma con le password e tutto il file chiuso da `password`. `unseal` rilegge quelle
/// cifrate da Windows.
pub fn export_locked(
    profiles: &[Profile],
    default: &str,
    images_dir: &Path,
    password: &str,
    unseal: impl Fn(&str) -> Result<String, String>,
) -> Result<String, String> {
    let mut profiles = profiles.to_vec();
    map_secrets(&mut profiles, unseal)?;
    let locked = vault::seal(&write(profiles, default, images_dir)?, password)?;
    serde_json::to_string_pretty(&Locked { format: FORMAT.into(), version: 2, locked }).map_err(|e| e.to_string())
}

fn write(mut profiles: Vec<Profile>, default: &str, images_dir: &Path) -> Result<String, String> {
    let mut images = BTreeMap::new();
    for profile in &mut profiles {
        for_each_image(profile, |image| {
            if let Some(name) = image
                && let Some(bytes) = crate::import::read(images_dir, name) {
                    images.insert(name.clone(), STANDARD.encode(bytes));
                }
        });
    }
    let default = profiles.iter().find(|p| p.id == default).map(|p| p.id.clone()).unwrap_or_default();
    let bundle = Bundle { format: FORMAT.into(), version: 1, profiles, default, images };
    serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())
}

/// Il file chiede la sua password?
pub fn is_locked(text: &str) -> bool {
    text.len() <= MAX_FILE && serde_json::from_str::<Locked>(text).is_ok_and(|f| f.format == FORMAT)
}

/// Un file letto ma non ancora importato: le immagini non sono state scritte.
pub struct Parsed {
    pub profiles: Vec<Profile>,
    pub default: String,
    /// Nome con cui salvarla → PNG.
    images: Vec<(String, Vec<u8>)>,
}

impl Parsed {
    /// Copia le immagini del file tra quelle dei dati.
    pub fn save_images(&self, images_dir: &Path) -> Result<(), String> {
        for (name, png) in &self.images {
            fs::create_dir_all(images_dir).map_err(|e| e.to_string())?;
            fs::write(images_dir.join(name), png).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// Legge un file esportato. Se è protetto serve `password`, e le password dei tasti escono in chiaro:
/// vanno ricifrate (`map_secrets`) prima di darle al motore.
pub fn parse(text: &str, password: Option<&str>) -> Result<Parsed, String> {
    if !is_locked(text) {
        return parse_open(text);
    }
    let Some(password) = password else { return Err(tr("il file è protetto: serve la sua password", "the file is protected: its password is needed").into()) };
    let file: Locked = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if file.version != 2 {
        return Err(tr("il file è di una versione più nuova di OpenDocky", "the file comes from a newer version of OpenDocky").into());
    }
    parse_open(&vault::open(&file.locked, password)?)
}

/// Le misure si guardano prima di decodificare.
fn is_small_png(png: &[u8]) -> bool {
    let reader = || image::ImageReader::with_format(Cursor::new(png), image::ImageFormat::Png);
    reader().into_dimensions().is_ok_and(|(width, height)| width.max(height) <= MAX_IMAGE_SIDE) && reader().decode().is_ok()
}

fn parse_open(text: &str) -> Result<Parsed, String> {
    let not_ours = || tr("non è un file di profili di OpenDocky", "this is not an OpenDocky profile file");
    if text.len() > MAX_FILE {
        return Err(tr("il file è troppo grande", "the file is too large").into());
    }
    let bundle: Bundle = serde_json::from_str(text).map_err(|_| not_ours().to_string())?;
    if bundle.format != FORMAT {
        return Err(not_ours().into());
    }
    if bundle.version != 1 {
        return Err(tr("il file è di una versione più nuova di OpenDocky", "the file comes from a newer version of OpenDocky").into());
    }
    if bundle.profiles.is_empty() {
        return Err(tr("il file non contiene profili", "the file has no profiles").into());
    }
    // il nome nel file non conta: si salva con quello del contenuto, così non può uscire dalla cartella
    let mut names = BTreeMap::new();
    let mut images = Vec::new();
    for (name, data) in &bundle.images {
        let png = STANDARD.decode(data).map_err(|_| not_ours().to_string())?;
        if png.len() > MAX_IMAGE || !is_small_png(&png) {
            return Err(tr("il file contiene un'immagine non valida", "the file holds an invalid picture").into());
        }
        let mut hasher = DefaultHasher::new();
        hasher.write(&png);
        let saved = format!("{:016x}.png", hasher.finish());
        names.insert(name.clone(), saved.clone());
        images.push((saved, png));
    }
    let mut profiles = bundle.profiles;
    for profile in &mut profiles {
        for_each_image(profile, |image| *image = image.take().and_then(|name| names.get(&name).cloned()));
    }
    Ok(Parsed { profiles, default: bundle.default, images })
}

/// Come un profilo del file sta rispetto a quelli che ci sono.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    New,
    /// C'è già, identico: unendo non si aggiunge.
    Same,
    /// C'è un profilo con lo stesso nome ma diverso: arriva come copia.
    Changed,
}

/// Le password salvate di un profilo, nell'ordine in cui si incontrano, e il profilo senza.
fn bare(profile: &Profile) -> (Profile, Vec<String>) {
    let mut profile = profile.clone();
    let mut secrets = Vec::new();
    for_each_action(&mut profile, |action| {
        if let Some(secret) = action.secret_mut() {
            secrets.push(std::mem::take(secret));
        }
    });
    // id e cambio automatico spento dipendono da cosa c'era importandolo, non dal profilo
    profile.id.clear();
    profile.auto_off = false;
    (profile, secrets)
}

/// Il profilo del file è già qui? Le password vanno confrontate in chiaro da entrambe le parti; una
/// vuota nel file (esportato senza) vale quella che c'è.
pub fn status(here: &[Profile], incoming: &Profile) -> Status {
    let (wanted, secrets) = bare(incoming);
    let same = here.iter().any(|p| {
        let (have, mine) = bare(p);
        have == wanted && mine.len() == secrets.len() && mine.iter().zip(&secrets).all(|(m, s)| s.is_empty() || m == s)
    });
    match (same, here.iter().any(|p| p.name == incoming.name)) {
        (true, _) => Status::Same,
        (false, true) => Status::Changed,
        (false, false) => Status::New,
    }
}

/// Ci sono solo i profili di esempio, mai toccati: importando non si perde niente.
pub fn untouched(here: &[Profile]) -> bool {
    // in tutte e due le lingue: cambiando lingua gli esempi restano quelli di prima
    [false, true].into_iter().any(|english| {
        let example = crate::example::library_in(english).profiles;
        here.len() == example.len() && example.iter().all(|p| status(here, p) == Status::Same)
    })
}

/// Svuota le password che qui non si rileggono (vengono da un altro PC o utente) e dice quante sono.
pub fn drop_unreadable(profiles: &mut [Profile], readable: impl Fn(&str) -> bool) -> usize {
    let mut lost = 0;
    for profile in profiles {
        for_each_action(profile, |action| {
            if let Some(secret) = action.secret_mut()
                && !secret.is_empty() && !readable(secret) {
                    secret.clear();
                    lost += 1;
                }
        });
    }
    lost
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Action;

    #[test]
    fn andata_e_ritorno_con_immagini_e_senza_password() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-bundle-{}", std::process::id()));
        let (from, to) = (dir.join("a"), dir.join("b"));
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(8, 8).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let name = crate::import::import(&from, png.get_ref()).unwrap();

        let mut profile = crate::example::library().profiles.remove(0);
        profile.image = Some(name);
        let key = profile.pages[0].keys[1].get_or_insert_with(Default::default);
        key.action = Action::Password { secret: "AQID".into(), enter: false };
        let text = export(std::slice::from_ref(&profile), &profile.id, &from).unwrap();
        assert!(!text.contains("AQID"));

        let read = |text: &str, to: &Path| parse(text, None).map(|p| {
            p.save_images(to).unwrap();
            p.profiles
        });
        // lo sfondo unico viaggia con il file; quello incluso resta tale
        let mut walled = profile.clone();
        walled.pages[0].wall = walled.image.clone();
        walled.pages[1].wall = Some(WALL_EMBLEM.into());
        let parsed = parse(&export(std::slice::from_ref(&walled), "", &from).unwrap(), None).unwrap();
        assert!(parsed.profiles[0].pages[0].wall.is_some());
        assert_eq!(parsed.profiles[0].pages[1].wall.as_deref(), Some(WALL_EMBLEM));
        // le pagine di una cartella viaggiano tutte, con le immagini e senza le password
        let mut deep = profile.clone();
        deep.image = None;
        deep.pages.iter_mut().for_each(|p| p.keys = Default::default());
        let folder = deep.folders.values_mut().next().unwrap();
        folder.pages.push(Default::default());
        folder.pages[1].keys[2] = Some(Key { image: profile.image.clone(), action: Action::Password { secret: "AQID".into(), enter: false }, ..Default::default() });
        let text_deep = export(std::slice::from_ref(&deep), "", &from).unwrap();
        assert!(!text_deep.contains("AQID"));
        let parsed = parse(&text_deep, None).unwrap();
        let key = parsed.profiles[0].folders.values().next().unwrap().pages[1].keys[2].clone().unwrap();
        assert_eq!(key.action, Action::Password { secret: String::new(), enter: false });
        let kept = dir.join("c");
        parsed.save_images(&kept).unwrap();
        assert!(kept.join(key.image.unwrap()).exists());
        // leggere non scrive niente
        assert_eq!(parse(&text, None).unwrap().default, profile.id);
        assert!(!to.exists());
        // esportato senza password: è comunque lo stesso profilo
        assert_eq!(status(std::slice::from_ref(&profile), &parse(&text, None).unwrap().profiles[0]), Status::Same);
        let back = read(&text, &to).unwrap();
        assert_eq!(back[0].name, profile.name);
        assert!(to.join(back[0].image.as_ref().unwrap()).exists());
        assert_eq!(back[0].pages[0].keys[1].as_ref().unwrap().action, Action::Password { secret: String::new(), enter: false });

        // un nome scelto per uscire dalla cartella non viene usato
        let nasty = text.replace(profile.image.as_deref().unwrap(), "../../fuori.png");
        let back = read(&nasty, &to).unwrap();
        assert!(!back[0].image.as_ref().unwrap().contains('/'));
        assert!(parse("{}", None).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_small_file_with_a_huge_picture_is_refused() {
        let png = |side: u32| {
            let mut png = Cursor::new(Vec::new());
            image::DynamicImage::new_luma8(side, side).write_to(&mut png, image::ImageFormat::Png).unwrap();
            png.into_inner()
        };
        let text = |png: &[u8]| {
            let images = BTreeMap::from([("a.png".to_string(), STANDARD.encode(png))]);
            let profiles = crate::example::library().profiles;
            serde_json::to_string(&Bundle { format: FORMAT.into(), version: 1, profiles, default: String::new(), images }).unwrap()
        };
        assert!(parse(&text(&png(MAX_IMAGE_SIDE)), None).is_ok());
        let huge = png(MAX_IMAGE_SIDE + 1);
        assert!(huge.len() < MAX_IMAGE);
        assert!(parse(&text(&huge), None).is_err());
    }

    #[test]
    fn l_intestazione_di_una_richiesta_web_viaggia_come_una_password() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-intestazione-{}", std::process::id()));
        let mut lib = crate::example::library();
        lib.profiles[0].pages[0].keys[0] = Some(crate::model::Key {
            action: Action::WebRequest { method: Default::default(), url: "https://example.com".into(), body: String::new(), auth: "QmVhcmVyMQ==".into() },
            ..Default::default()
        });
        lib.profiles[0].pages[0].keys[1] = Some(crate::model::Key { action: Action::ServerStatus { url: "https://example.com".into(), auth: "QmVhcmVyMg==".into() }, ..Default::default() });
        assert_eq!(count_secrets(&lib.profiles), 2);
        let plain = export(&lib.profiles, "", &dir).unwrap();
        assert!(!plain.contains("QmVhcmVy"), "senza password del file restano fuori");
        let mut profiles = lib.profiles.clone();
        assert_eq!(drop_unreadable(&mut profiles, |_| false), 2);
        assert_eq!(count_secrets(&profiles), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn le_password_viaggiano_solo_con_la_password_del_file() {
        let dir = std::env::temp_dir().join(format!("opendocky-test-segreti-{}", std::process::id()));
        let mut lib = crate::example::library();
        let password = |secret: &str| Action::Password { secret: secret.into(), enter: false };
        lib.profiles[0].pages[0].keys[0] = Some(crate::model::Key {
            action: Action::Toggle {
                turn_on: Box::new(password("c2VncmV0bzE=")),
                turn_off: Box::new(Action::Flow { steps: vec![password("c2VncmV0bzI=")] }),
                title: String::new(),
                icon: None,
                color: None,
            },
            hold: Some(Action::Flow { steps: vec![Action::Wait { ms: 10 }, password("c2VncmV0bzM=")] }),
            ..Default::default()
        });
        assert_eq!(count_secrets(&lib.profiles), 3);
        let plain = export(&lib.profiles, "", &dir).unwrap();
        assert!(!plain.contains("c2VncmV0"), "senza password del file restano fuori");

        // `unseal` e `seal` finti: aggiungono e tolgono un prefisso
        let unseal = |s: &str| Ok(format!("chiaro-{s}"));
        let seal = |s: &str| Ok(s.trim_start_matches("chiaro-").to_string());
        assert!(export_locked(&lib.profiles, "", &dir, "corta", unseal).is_err());
        let locked = export_locked(&lib.profiles, "", &dir, "password lunga", unseal).unwrap();
        assert!(is_locked(&locked) && !is_locked(&plain));
        assert!(!locked.contains("chiaro") && !locked.contains("c2VncmV0") && !locked.contains(&lib.profiles[0].name));
        assert!(parse(&locked, None).is_err());
        assert_eq!(parse(&locked, Some("password sbaglia")).err(), Some(vault::wrong_password().into()));
        let mut back = parse(&locked, Some("password lunga")).unwrap().profiles;
        map_secrets(&mut back, seal).unwrap();
        assert_eq!(back[0].pages[0].keys[0], lib.profiles[0].pages[0].keys[0]);

        // il confronto con quello che c'è: uguale, diverso per una password, nuovo
        assert_eq!(status(&lib.profiles, &back[0]), Status::Same);
        let mut other = back[0].clone();
        other.pages[0].keys[1] = Some(crate::model::Key { action: password("YWx0cmE="), ..Default::default() });
        assert_eq!(status(&lib.profiles, &other), Status::Changed);
        other.name = "Altro".into();
        assert_eq!(status(&lib.profiles, &other), Status::New);
        assert!(untouched(&crate::example::library().profiles));
        assert!(!untouched(&lib.profiles) && !untouched(&crate::example::library().profiles[..1]));

        // i file di prima, con le password cifrate da Windows dentro: si svuotano quelle illeggibili
        let mut old = lib.profiles.clone();
        assert_eq!(drop_unreadable(&mut old, |s| s == "c2VncmV0bzI="), 2);
        assert_eq!(count_secrets(&old), 1);
    }
}
