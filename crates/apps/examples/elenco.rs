//! Prova: stampa quante app trova, quanto ci mette, e salva l'icona di quelle richieste.
//! `elenco.exe <cartella> [parte del nome…]`

use std::time::Instant;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().ok_or("serve una cartella")?;
    let wanted: Vec<String> = args.map(|a| a.to_lowercase()).collect();
    let start = Instant::now();
    let apps = opendocky_apps::list()?;
    println!("{} app in {:?}", apps.len(), start.elapsed());
    let start = Instant::now();
    let icons = apps.iter().filter(|a| opendocky_apps::icon(&format!("{}{}", opendocky_apps::PREFIX, a.id), 48).is_ok()).count();
    println!("{icons} icone piccole in {:?}", start.elapsed());
    // un file qualsiasi, come con "Altro file…"
    let file = opendocky_apps::icon(r"C:\Windows\notepad.exe", 256)?;
    println!("notepad.exe: {}x{}", file.width(), file.height());
    for word in wanted {
        let Some(app) = apps.iter().find(|a| a.name.to_lowercase().contains(&word)) else {
            println!("- {word}: non trovata");
            continue;
        };
        let start = Instant::now();
        let icon = opendocky_apps::icon(&format!("{}{}", opendocky_apps::PREFIX, app.id), 256)?;
        println!("- {}: {}x{} in {:?}", app.name, icon.width(), icon.height(), start.elapsed());
        icon.save(format!("{dir}/{word}.png")).map_err(|e| e.to_string())?;
    }
    Ok(())
}
