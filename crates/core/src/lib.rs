//! Cuore di OpenDocky: modello dei profili, salvataggio, navigazione, gesti, decodifica degli
//! ingressi dell'AKP03E e disegno dei tasti. Non dipende dal dispositivo, quindi si prova
//! ovunque con `cargo test -p opendocky-core`.

pub mod bundle;
pub mod claude;
pub mod conflict;
pub mod controller;
pub mod devices;
pub mod edit;
pub mod example;
pub mod gesture;
pub mod icons;
pub mod import;
pub mod input;
pub mod lang;
pub mod model;
pub mod nav;
pub mod orbital;
pub mod plugins;
pub mod popup;
pub mod render;
pub mod spotify;
pub mod store;
pub mod tapo;
pub mod pcstats;
pub mod timer;
pub mod web;
pub mod vault;
pub mod view;
