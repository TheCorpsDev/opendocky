//! Prova su Windows dei suoni con un file di silenzio: non si sente niente. Controlla che partano,
//! suonino insieme, si fermino e che quelli finiti vengano tolti.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    use std::{thread, time::Duration};

    use opendocky_actions::{execute, sounds_playing};
    use opendocky_core::model::Action;

    // WAV mono 8 kHz a 8 bit, tutto a metà scala: silenzio
    let silence = |seconds: u32| {
        let data = 8000 * seconds;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + data).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(8000u32.to_le_bytes());
        wav.extend(8000u32.to_le_bytes());
        wav.extend([1, 0, 8, 0]);
        wav.extend(b"data");
        wav.extend(data.to_le_bytes());
        wav.extend(std::iter::repeat_n(128u8, data as usize));
        wav
    };
    let dir = std::env::temp_dir();
    let long = dir.join("opendocky-silenzio-lungo.wav");
    let short = dir.join("opendocky-silenzio-breve.wav");
    std::fs::write(&long, silence(5)).unwrap();
    std::fs::write(&short, silence(1)).unwrap();
    let play = |p: &std::path::Path| execute(&Action::PlaySound { file: p.display().to_string(), volume: 100, output: String::new(), repeat: false, stop_again: false });
    let wait = |ms| thread::sleep(Duration::from_millis(ms));

    println!("parte il primo: {:?}", play(&long));
    println!("parte il secondo insieme: {:?}", play(&long));
    wait(400);
    println!("in riproduzione: {} (attesi 2)", sounds_playing());
    println!("ferma: {:?}", execute(&Action::StopSounds));
    println!("in riproduzione: {} (attesi 0)", sounds_playing());
    println!("breve: {:?}", play(&short));
    wait(300);
    println!("in riproduzione: {} (atteso 1)", sounds_playing());
    wait(1600);
    println!("a fine suono: {} (atteso 0)", sounds_playing());
    println!("file che non esiste: {:?}", execute(&Action::PlaySound { file: r"C:\niente\non-esiste.mp3".into(), volume: 100, output: String::new(), repeat: false, stop_again: false }));
    println!("nessun file: {:?}", execute(&Action::PlaySound { file: String::new(), volume: 100, output: String::new(), repeat: false, stop_again: false }));
    println!("file non audio: {:?}", play(&std::env::current_exe().unwrap()));
    println!("ferma senza suoni: {:?}", execute(&Action::StopSounds));
    let _ = (std::fs::remove_file(long), std::fs::remove_file(short));
}
