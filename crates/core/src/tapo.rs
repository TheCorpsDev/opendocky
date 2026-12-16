//! Le prese smart Tapo: cosa sono per OpenDocky. Le richieste in rete stanno in `actions`; qui ci sono
//! le prese trovate, cosa fa un tasto e cosa si è saputo di ciascuna.

use serde::{Deserialize, Serialize};

/// Una presa trovata con la ricerca. L'indirizzo è l'ultimo visto: se cambia si ritrova dal `id`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plug {
    /// Il MAC: non cambia con l'indirizzo.
    pub id: String,
    /// Il nome dato nell'app Tapo.
    pub name: String,
    pub model: String,
    pub ip: String,
}

/// Cosa fa il tasto alla presa.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapoOp {
    #[default]
    Toggle,
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlugState {
    pub on: bool,
    /// Consumo del momento, solo per le prese che lo misurano e se un tasto lo chiede.
    pub watts: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Mancano email e password, o la presa del tasto non è tra quelle trovate.
    NotConnected,
    /// La presa ha rifiutato l'accesso; `locked` = dopo troppi tentativi non ne accetta per un po'.
    Refused { locked: bool },
    Unreachable(String),
}

pub type Reading = Result<PlugState, Problem>;

/// I modelli che misurano il consumo.
pub fn measures_power(model: &str) -> bool {
    model.to_uppercase().starts_with("P11")
}

/// Le prese singole che OpenDocky sa comandare (niente ciabatte).
pub fn supported(model: &str) -> bool {
    let model = model.to_uppercase();
    ["P100", "P105", "P110", "P115", "P125", "TP10"].iter().any(|known| model.starts_with(known))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_which_plugs_it_drives_and_which_measure() {
        for model in ["P115(EU)", "P110M", "p100", "TP10"] {
            assert!(supported(model), "{model}");
        }
        assert!(!supported("P300(EU)") && !supported("L530"));
        assert!(measures_power("P115(EU)") && !measures_power("P100(EU)"));
    }
}
