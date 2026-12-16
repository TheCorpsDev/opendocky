//! Suoni dai tasti: si riproduce un file e si può fermare tutto. Passa dal lettore multimediale di
//! Windows (`MediaPlayer`), che legge wav, mp3, m4a, wma, flac e simili, suona più file insieme e
//! permette di scegliere volume, uscita e ripetizione.

use opendocky_core::lang::tr;
use opendocky_core::tf;
use std::{path::Path, sync::Mutex};

use windows::{
    Devices::Enumeration::DeviceInformation,
    Media::{
        Core::MediaSource,
        Playback::{MediaPlaybackState, MediaPlayer},
    },
    Storage::StorageFile,
    core::HSTRING,
};

/// Un suono avviato: il file e il lettore che lo suona.
struct Playing {
    file: String,
    player: MediaPlayer,
}

/// Arrivato in fondo, il lettore resta fermo in pausa. L'avviso di fine di Windows non arriva a un
/// thread senza ciclo dei messaggi, quindi si guarda lo stato.
fn finished(player: &MediaPlayer) -> bool {
    let Ok(session) = player.PlaybackSession() else { return true };
    session.PlaybackState().is_ok_and(|state| state == MediaPlaybackState::Paused)
        && session.Position().is_ok_and(|at| at.Duration > 0)
}

static OPEN: Mutex<Vec<Playing>> = Mutex::new(Vec::new());

/// Chiude i suoni già finiti.
fn prune(open: &mut Vec<Playing>) {
    open.retain(|sound| {
        let done = finished(&sound.player);
        if done {
            let _ = sound.player.Close();
        }
        !done
    });
}

/// L'uscita scelta, dal suo id di Windows. `None` se non è collegata.
fn device(id: &str) -> Option<DeviceInformation> {
    // l'id delle uscite, nella forma che vuole il lettore
    let path = format!(r"\\?\SWD#MMDEVAPI#{id}#{{e6327cad-dcec-4949-ae8a-991e976a79d2}}");
    DeviceInformation::CreateFromIdAsync(&HSTRING::from(path)).ok()?.join().ok()
}

/// Fa partire il file, senza aspettare che finisca. `volume` va da 0 a 100; `output` è l'id di
/// un'uscita (vuoto = quella di Windows; se non è collegata, quella di Windows). Con `stop_again`,
/// se lo stesso file sta già suonando lo si ferma invece di farne partire un altro.
pub fn play(file: &str, volume: u8, output: &str, repeat: bool, stop_again: bool) -> Result<(), String> {
    let file = file.trim();
    if file.is_empty() {
        return Err(tr("non è stato scelto nessun suono", "no sound has been chosen").into());
    }
    if !Path::new(file).is_file() {
        return Err(tf!("il file «{file}» non esiste", "the file «{file}» does not exist"));
    }
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    prune(&mut open);
    if stop_again && open.iter().any(|sound| sound.file == file) {
        open.retain(|sound| {
            if sound.file == file {
                let _ = sound.player.Close();
            }
            sound.file != file
        });
        return Ok(());
    }
    let sound = start(file, volume, output, repeat).map_err(|e| tf!("non riesco a riprodurre «{file}»: {}", "I cannot play «{file}»: {}", e.message()))?;
    open.push(sound);
    Ok(())
}

fn start(file: &str, volume: u8, output: &str, repeat: bool) -> windows::core::Result<Playing> {
    let storage = StorageFile::GetFileFromPathAsync(&HSTRING::from(file.replace('/', "\\")))?.join()?;
    let source = MediaSource::CreateFromStorageFile(&storage)?;
    // si apre subito, così un file che Windows non sa leggere si segnala adesso
    source.OpenAsync()?.join()?;
    let player = MediaPlayer::new()?;
    // i tasti multimediali restano alla musica, non a questi suoni
    player.CommandManager()?.SetIsEnabled(false)?;
    if !output.is_empty()
        && let Some(device) = device(output)
    {
        player.SetAudioDevice(&device)?;
    }
    player.SetVolume(f64::from(volume.min(100)) / 100.0)?;
    player.SetIsLoopingEnabled(repeat)?;
    player.SetSource(&source)?;
    player.Play()?;
    Ok(Playing { file: file.into(), player })
}

/// Ferma tutti i suoni che stanno suonando.
pub fn stop_all() {
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    for sound in open.drain(..) {
        let _ = sound.player.Close();
    }
}

/// Quanti suoni stanno ancora suonando.
pub fn playing() -> usize {
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    prune(&mut open);
    open.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread::sleep, time::Duration};

    /// Mezzo secondo di silenzio, mono a 8 kHz.
    fn silence() -> String {
        let data = vec![128u8; 4000];
        let mut wav = Vec::from(*b"RIFF");
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(8000u32.to_le_bytes());
        wav.extend(8000u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(8u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        let path = std::env::temp_dir().join(format!("opendocky-silenzio-{}.wav", std::process::id()));
        std::fs::write(&path, wav).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn plays_repeats_and_stops() {
        crate::windows_impl::prepare();
        // senza un'uscita audio (le macchine di GitHub) un suono non avanza: non c'è niente da provare
        if crate::output::outputs().map_or(true, |found| found.is_empty()) {
            eprintln!("nessuna uscita audio: prova saltata");
            return;
        }
        let file = silence();
        play(&file, 0, "", false, false).unwrap();
        assert_eq!(playing(), 1);
        sleep(Duration::from_millis(2000));
        assert_eq!(playing(), 0, "finito il file, il suono si chiude");
        play(&file, 0, "", true, true).unwrap();
        sleep(Duration::from_millis(1500));
        assert_eq!(playing(), 1, "in ripetizione continua");
        play(&file, 0, "", true, true).unwrap();
        assert_eq!(playing(), 0, "la seconda pressione lo ferma");
        for output in crate::output::outputs().unwrap() {
            assert!(device(&output.id).is_some(), "uscita {} non riconosciuta", output.name);
            play(&file, 0, &output.id, false, false).unwrap();
        }
        stop_all();
        assert_eq!(playing(), 0);
        let broken = std::env::temp_dir().join(format!("opendocky-rotto-{}.mp3", std::process::id()));
        std::fs::write(&broken, "non è un suono").unwrap();
        assert!(play(&broken.to_string_lossy(), 0, "", false, false).is_err());
        let _ = std::fs::remove_file(broken);
        let _ = std::fs::remove_file(file);
    }
}
