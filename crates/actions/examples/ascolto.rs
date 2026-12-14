//! Prova di sola lettura del brano in ascolto, come la fa l'app: stampa cosa c'è senza scriverne i nomi.

fn main() {
    let runner = opendocky_actions::Runner::default();
    // una lettura dell'audio prima, come nell'app
    runner.microphone();
    runner.now_playing();
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(10) {
        for report in runner.reports() {
            if let opendocky_actions::Report::NowPlaying(found) = report {
                match found {
                    Some(f) => println!(
                        "in ascolto: titolo di {} caratteri, artista di {}, sta suonando: {}, copertina: {} byte",
                        f.title.chars().count(),
                        f.artist.chars().count(),
                        f.playing,
                        f.cover.map_or(0, |c| c.len())
                    ),
                    None => println!("niente in ascolto"),
                }
                println!("letto in {} ms", started.elapsed().as_millis());
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    println!("nessuna risposta in 10 secondi");
}
