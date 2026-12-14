//! Prova su Windows: quanto costa chiedere l'elenco dei programmi e se contiene quelli noti.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    let start = std::time::Instant::now();
    for _ in 0..100 {
        std::hint::black_box(opendocky_actions::running_programs());
    }
    let each = start.elapsed() / 100;
    let names = opendocky_actions::running_programs();
    println!("{} programmi, {each:?} a lettura", names.len());
    println!("explorer.exe presente: {}", names.iter().any(|n| n.eq_ignore_ascii_case("explorer.exe")));
    println!("altri programmi per l'AKP03E: {:?}", opendocky_core::conflict::running_in(&names, "programmi.exe"));
}
