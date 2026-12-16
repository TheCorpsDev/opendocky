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
    /// Consumo del momento in millesimi di watt, solo per le prese che lo misurano e se un tasto lo
    /// chiede.
    pub milliwatts: Option<u64>,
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

/// Il consumo da scrivere sul tasto. Sotto i 10 W con un decimale: un caricatore a vuoto non è «0 W».
pub fn power_text(milliwatts: u64) -> String {
    if milliwatts == 0 || milliwatts >= 9_950 {
        format!("{} W", (milliwatts + 500) / 1000)
    } else {
        let tenths = (milliwatts + 50) / 100;
        // meno di un decimo di watt si scrive come il minimo leggibile, non come zero
        let tenths = tenths.max(1);
        format!("{}{}{} W", tenths / 10, crate::lang::tr(",", "."), tenths % 10)
    }
}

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
    fn small_loads_keep_a_decimal() {
        let shown = |mw| power_text(mw).replace('.', ",");
        assert_eq!([0, 30, 400, 2_345, 9_949, 9_950, 12_400, 617_600].map(shown), ["0 W", "0,1 W", "0,4 W", "2,3 W", "9,9 W", "10 W", "12 W", "618 W"]);
    }

    #[test]
    fn knows_which_plugs_it_drives_and_which_measure() {
        for model in ["P115(EU)", "P110M", "p100", "TP10"] {
            assert!(supported(model), "{model}");
        }
        assert!(!supported("P300(EU)") && !supported("L530"));
        assert!(measures_power("P115(EU)") && !measures_power("P100(EU)"));
    }
}
