//! Lo stato del computer sul tasto: processore, memoria, disco e rete.

use serde::{Deserialize, Serialize};

use crate::lang::tr;

/// Cosa mostra il tasto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    #[default]
    Cpu,
    Ram,
    Disk,
    Network,
}

/// Una lettura: percentuali intere, velocità di rete in byte al secondo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub cpu: u8,
    pub ram: u8,
    pub disk: u8,
    pub down: u64,
    pub up: u64,
}

impl Stats {
    /// Le stesse cifre con la precisione che il tasto mostra: se due letture hanno lo stesso
    /// aspetto, non c'è niente da ridisegnare.
    pub fn coarse(self) -> Self {
        Self { down: rate_step(self.down), up: rate_step(self.up), ..self }
    }
}

/// Quanto è carico: sopra il 70% giallo, sopra il 90% rosso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Calm,
    Busy,
    Hot,
}

pub const BUSY_FROM: u8 = 70;
pub const HOT_FROM: u8 = 90;

pub fn load(percent: u8) -> Load {
    match percent {
        HOT_FROM.. => Load::Hot,
        BUSY_FROM.. => Load::Busy,
        _ => Load::Calm,
    }
}

/// Come si vede il tasto.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// Il valore grande: «37%», oppure la velocità in scarico per la rete.
    pub big: String,
    /// Sotto il valore: la velocità in invio per la rete, altrimenti vuoto.
    pub second: String,
    /// Cosa misura, se il tasto non ha un titolo suo.
    pub label: String,
    /// Quanto è pieno, 0..=100, per la barra; `None` per la rete.
    pub fill: Option<u8>,
    pub load: Load,
}

pub fn face(metric: Metric, stats: Option<Stats>) -> Face {
    let label = match metric {
        Metric::Cpu => "CPU",
        Metric::Ram => "RAM",
        Metric::Disk => tr("Disco", "Disk"),
        Metric::Network => tr("Rete", "Network"),
    }
    .to_string();
    let Some(stats) = stats else {
        return Face { big: "--".into(), second: String::new(), label, fill: None, load: Load::Calm };
    };
    let percent = match metric {
        Metric::Cpu => stats.cpu,
        Metric::Ram => stats.ram,
        Metric::Disk => stats.disk,
        Metric::Network => {
            return Face { big: format!("↓ {}", rate(stats.down)), second: format!("↑ {}", rate(stats.up)), label, fill: None, load: Load::Calm };
        }
    };
    Face { big: format!("{percent}%"), second: String::new(), label, fill: Some(percent.min(100)), load: load(percent) }
}

/// Arrotonda come `rate` mostra la velocità.
fn rate_step(bytes: u64) -> u64 {
    match bytes {
        10_000_000.. => bytes / 1_000_000 * 1_000_000,
        1_000_000.. => bytes / 100_000 * 100_000,
        1_000.. => bytes / 1_000 * 1_000,
        _ => 0,
    }
}

/// `1.2 MB/s`, `340 KB/s`, `0 KB/s`.
pub fn rate(bytes: u64) -> String {
    match bytes {
        10_000_000.. => format!("{} MB/s", bytes / 1_000_000),
        1_000_000.. => format!("{:.1} MB/s", bytes as f64 / 1_000_000.0),
        _ => format!("{} KB/s", bytes / 1_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colour_follows_the_load() {
        assert_eq!([load(0), load(69), load(70), load(89), load(90), load(100)], [Load::Calm, Load::Calm, Load::Busy, Load::Busy, Load::Hot, Load::Hot]);
    }

    #[test]
    fn speeds_read_in_kilobytes_then_megabytes() {
        assert_eq!([rate(0), rate(999), rate(340_000), rate(1_200_000), rate(25_400_000)], ["0 KB/s", "0 KB/s", "340 KB/s", "1.2 MB/s", "25 MB/s"]);
    }

    #[test]
    fn readings_that_look_the_same_compare_equal() {
        let a = Stats { cpu: 12, down: 340_100, up: 5_000, ..Default::default() };
        let b = Stats { down: 340_900, up: 5_400, ..a };
        assert_eq!(a.coarse(), b.coarse());
        assert_ne!(a.coarse(), Stats { cpu: 13, ..a }.coarse());
        assert_eq!(rate(a.coarse().down), rate(a.down));
    }

    #[test]
    fn the_network_key_shows_both_directions() {
        let face = face(Metric::Network, Some(Stats { down: 1_200_000, up: 30_000, ..Default::default() }));
        assert_eq!((face.big.as_str(), face.second.as_str(), face.fill), ("↓ 1.2 MB/s", "↑ 30 KB/s", None));
        assert_eq!(super::face(Metric::Cpu, None).big, "--");
        assert_eq!(super::face(Metric::Ram, Some(Stats { ram: 93, ..Default::default() })).load, Load::Hot);
    }
}
