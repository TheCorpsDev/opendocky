//! Il contratto con l'interfaccia: gli esempi scritti da `app/src/contract.test.ts` devono essere
//! capiti dal motore senza perdere campi, e le schermate devono avere i campi che la finestra legge.

use opendocky_core::{
    edit::{Change, Command},
    example, icons,
    model::{Action, Rotate},
    nav::Nav,
    render::Renderer,
    view,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

fn contract() -> Value {
    serde_json::from_str(include_str!("fixtures/interfaccia.json")).unwrap()
}

/// I campi mandati dall'interfaccia che il motore non ha tenuto. Uno vuoto può mancare: il motore
/// non lo riscrive.
fn lost(sent: &Value, kept: &Value, at: &str, out: &mut Vec<String>) {
    match (sent, kept) {
        (Value::Object(sent), Value::Object(kept)) => {
            for (name, value) in sent {
                let empty = matches!(value, Value::Null | Value::Bool(false)) || value == "" || value == &serde_json::json!([]) || value == &serde_json::json!({});
                match kept.get(name) {
                    Some(other) => lost(value, other, &format!("{at}.{name}"), out),
                    None if empty => {}
                    None => out.push(format!("{at}.{name}")),
                }
            }
        }
        (Value::Array(sent), Value::Array(kept)) if sent.len() == kept.len() => {
            for (i, (a, b)) in sent.iter().zip(kept).enumerate() {
                lost(a, b, &format!("{at}[{i}]"), out);
            }
        }
        (a, b) if a == b => {}
        _ => out.push(format!("{at}: mandato {sent}, tenuto {kept}")),
    }
}

fn understood<T: DeserializeOwned + Serialize>(list: &str) {
    let mut problems = Vec::new();
    for (i, sent) in contract()[list].as_array().unwrap().iter().enumerate() {
        match serde_json::from_value::<T>(sent.clone()) {
            Ok(value) => lost(sent, &serde_json::to_value(value).unwrap(), &format!("{list}[{i}]"), &mut problems),
            Err(error) => problems.push(format!("{list}[{i}] {sent}: {error}")),
        }
    }
    assert!(problems.is_empty(), "il motore non capisce l'interfaccia:\n{}", problems.join("\n"));
}

#[test]
fn the_engine_understands_every_action_change_and_command() {
    understood::<Action>("actions");
    understood::<Rotate>("rotates");
    understood::<Change>("changes");
    understood::<Command>("commands");
}

#[test]
fn every_icon_of_the_catalogue_exists() {
    let missing: Vec<String> = contract()["icons"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).filter(|n| !icons::NAMES.contains(&n.as_str()) || icons::markup(n).is_none()).collect();
    assert!(missing.is_empty(), "icone del catalogo che non ci sono: {missing:?}");
}

#[test]
fn the_screen_has_the_fields_the_window_reads() {
    let library = example::library();
    let screen = view::screen(&library, &Nav::new(&library), &Renderer::new("images"), false, Default::default(), &Default::default());
    let screen = serde_json::to_value(screen).unwrap();
    let contract = contract();
    for (list, object) in [("screen", &screen), ("key", &screen["keys"][0]), ("control", &screen["buttons"][0]), ("control", &screen["knobs"][0]), ("profile", &screen["profiles"][0])] {
        let mut sent: Vec<&str> = object.as_object().unwrap().keys().map(String::as_str).collect();
        sent.sort_unstable();
        let read: Vec<&str> = contract[list].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
        assert_eq!(sent, read, "campi di «{list}»: a sinistra quelli del motore, a destra quelli dell'interfaccia");
    }
}

/// Il numero di versione è scritto in più posti: l'installer, l'app e il registro devono dire lo stesso.
#[test]
fn the_version_is_the_same_everywhere() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |file: &str| std::fs::read_to_string(root.join(file)).unwrap();
    let json = |file: &str| serde_json::from_str::<Value>(&read(file)).unwrap()["version"].as_str().unwrap().to_string();
    let toml = |file: &str| read(file).lines().find_map(|l| l.strip_prefix("version = \"").map(|v| v.trim_end_matches('"').to_string())).unwrap();
    let release = json("app/src-tauri/tauri.conf.json");
    assert_eq!(json("app/package.json"), release);
    assert_eq!(toml("app/src-tauri/Cargo.toml"), release);
    assert_eq!(toml("crates/engine/Cargo.toml"), release);
}
