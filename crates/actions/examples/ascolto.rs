//! Prova di sola lettura del brano in ascolto: stampa cosa c'è senza scriverne i nomi.

#[cfg(windows)]
fn main() {
    let mut player = opendocky_actions::Player::default();
    let started = std::time::Instant::now();
    match player.now() {
        Some(found) => println!(
            "in ascolto: titolo di {} caratteri, artista di {}, sta suonando: {}, copertina: {} byte",
            found.title.chars().count(),
            found.artist.chars().count(),
            found.playing,
            found.cover.map_or(0, |c| c.len())
        ),
        None => println!("niente in ascolto"),
    }
    println!("letto in {} ms", started.elapsed().as_millis());
    let started = std::time::Instant::now();
    let again = player.now().is_some();
    println!("seconda lettura ({again}) in {} ms", started.elapsed().as_millis());
}

#[cfg(not(windows))]
fn main() {}
