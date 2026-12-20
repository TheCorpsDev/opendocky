//! Le integrazioni con altri programmi, che si accendono e spengono nella sezione «Plugin». Spento un
//! plugin le sue azioni non partono e al suo programma non si chiede più niente; i tasti restano dove
//! sono, disegnati spenti.

use crate::lang::tr;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::Action;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plugin {
    Spotify,
    Discord,
    Orbital,
    Claude,
    Tapo,
    /// Le pagine delle Impostazioni di Windows e il mixer del volume.
    Windows,
}

/// Le cose di Discord che si possono fare con un tasto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscordOp {
    #[default]
    Mute,
    Deafen,
    Camera,
}

impl DiscordOp {
    /// La scorciatoia che Discord ha già di suo (Windows); la webcam non ne ha.
    pub fn default_keys(self) -> &'static [&'static str] {
        match self {
            DiscordOp::Mute => &["Ctrl", "Shift", "M"],
            DiscordOp::Deafen => &["Ctrl", "Shift", "D"],
            DiscordOp::Camera => &[],
        }
    }
}

impl Plugin {
    /// Come si scrive nelle impostazioni.
    pub fn id(self) -> &'static str {
        match self {
            Plugin::Spotify => "spotify",
            Plugin::Discord => "discord",
            Plugin::Orbital => "orbital",
            Plugin::Claude => "claude",
            Plugin::Tapo => "tapo",
            Plugin::Windows => "windows",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Plugin::Spotify => "Spotify",
            Plugin::Discord => "Discord",
            Plugin::Orbital => "Orbital",
            Plugin::Claude => "Claude Code",
            Plugin::Tapo => "Tapo",
            Plugin::Windows => tr("Impostazioni di Windows", "Windows settings"),
        }
    }

    /// Il plugin a cui appartiene un'azione; `None` = è di OpenDocky.
    pub fn of(action: &Action) -> Option<Plugin> {
        match action {
            Action::Spotify { .. } => Some(Plugin::Spotify),
            Action::Discord { .. } => Some(Plugin::Discord),
            Action::Orbital { .. } => Some(Plugin::Orbital),
            Action::Claude => Some(Plugin::Claude),
            Action::Tapo { .. } => Some(Plugin::Tapo),
            Action::OpenSettings { .. } | Action::OpenMixer | Action::OpenTaskManager => Some(Plugin::Windows),
            _ => None,
        }
    }

    /// Sono tutti accesi, tranne quelli scritti in `off`.
    pub fn on(self, off: &BTreeSet<String>) -> bool {
        !off.contains(self.id())
    }
}

/// Il plugin spento che impedisce a `action` di partire.
pub fn switched_off(action: &Action, off: &BTreeSet<String>) -> Option<Plugin> {
    Plugin::of(action).filter(|plugin| !plugin.on(off))
}
