//! Prova su Windows delle uscite audio, senza cambiare niente: le elenca e riassegna come predefinita
//! quella che lo è già. Il passaggio alla successiva, che sposterebbe l'audio, qui non si esegue.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use opendocky_actions::{outputs, set_output};

    let all = outputs().unwrap();
    for o in &all {
        println!("{} {} · icona {} ({})", if o.current { "▶" } else { " " }, o.name, o.icon, o.id);
    }
    // con --elenco si guarda soltanto
    if std::env::args().any(|a| a == "--elenco") {
        return;
    }
    let Some(current) = all.iter().find(|o| o.current) else {
        println!("nessuna uscita predefinita");
        return;
    };
    println!("riassegno la stessa: {:?}", set_output(&current.id));
    let after = outputs().unwrap();
    println!("ancora in uso: {}", after.iter().find(|o| o.current).map(|o| o.name.as_str()).unwrap_or("-"));
    println!("id sbagliato: {:?}", set_output("{0.0.0.00000000}.{non-esiste}"));
}
