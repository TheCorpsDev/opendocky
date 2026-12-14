//! Dice se il microfono è silenziato. Legge soltanto, non cambia niente.
//!
//! `microfono.exe`

fn main() {
    match opendocky_actions::microphone_muted() {
        Some(muted) => println!("microfono muto: {muted}"),
        None => println!("nessun microfono da leggere (o non è Windows)"),
    }
}
