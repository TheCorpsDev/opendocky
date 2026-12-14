//! Il brano in ascolto: quello che Windows mostra nel suo riquadro dei contenuti multimediali
//! (Spotify, il browser, i lettori video...). Solo lettura, a parte play/pausa.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use opendocky_core::render::NowPlaying;
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::{DataReader, IRandomAccessStreamReference},
};

/// Appena cambia il brano la copertina può essere ancora quella di prima (o mancare): per un po'
/// la si rilegge.
const SETTLING: Duration = Duration::from_secs(4);
/// Oltre questa misura non è una copertina.
const MAX_COVER: u64 = 8 * 1024 * 1024;

/// Quello che si tiene tra una lettura e l'altra, per non rileggere la copertina ogni secondo.
#[derive(Default)]
pub struct Player {
    manager: Option<Manager>,
    track: Option<(String, String)>,
    cover: Option<Arc<Vec<u8>>>,
    since: Option<Instant>,
}

impl Player {
    fn session(&mut self) -> Option<Session> {
        if self.manager.is_none() {
            self.manager = Manager::RequestAsync().ok().and_then(|request| request.join().ok());
        }
        self.manager.as_ref()?.GetCurrentSession().ok()
    }

    /// `None`: nessun programma sta offrendo qualcosa da ascoltare.
    pub fn now(&mut self) -> Option<NowPlaying> {
        let session = self.session()?;
        let media = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = media.Title().ok()?.to_string();
        let artist = media.Artist().map(|a| a.to_string()).unwrap_or_default();
        if title.is_empty() && artist.is_empty() {
            return None;
        }
        let playing = session.GetPlaybackInfo().and_then(|info| info.PlaybackStatus()).is_ok_and(|s| s == Status::Playing);
        let track = (title.clone(), artist.clone());
        if self.track.as_ref() != Some(&track) {
            self.track = Some(track);
            self.cover = None;
            self.since = Some(Instant::now());
        }
        if (self.cover.is_none() || self.since.is_some_and(|since| since.elapsed() < SETTLING))
            && let Some(read) = media.Thumbnail().ok().and_then(|reference| bytes(&reference).ok()).flatten()
            && self.cover.as_deref() != Some(&read)
        {
            self.cover = Some(Arc::new(read));
        }
        Some(NowPlaying { title, artist, playing, cover: self.cover.clone() })
    }

    pub fn play_pause(&mut self) -> Result<(), String> {
        let session = self.session().ok_or("non c'è niente in ascolto")?;
        session.TryTogglePlayPauseAsync().and_then(|request| request.join()).map_err(|e| e.message())?;
        Ok(())
    }
}

fn bytes(reference: &IRandomAccessStreamReference) -> windows::core::Result<Option<Vec<u8>>> {
    let stream = reference.OpenReadAsync()?.join()?;
    let size = stream.Size()?;
    if size == 0 || size > MAX_COVER {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let loaded = reader.LoadAsync(size as u32)?.join()?;
    let mut data = vec![0; loaded as usize];
    reader.ReadBytes(&mut data)?;
    Ok(Some(data))
}
