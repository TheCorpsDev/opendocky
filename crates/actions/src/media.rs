//! Il brano in ascolto: quello che Windows mostra nel suo riquadro dei contenuti multimediali
//! (Spotify, il browser, i lettori video...). Di comandi: play/pausa, e per Spotify casuale, ripeti e
//! il salto nel brano.

use opendocky_core::lang::tr;
use std::{
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use opendocky_core::{
    render::NowPlaying,
    spotify::{self, Op, Repeat},
};

use crate::spotify_button::Button;
use windows::{
    Media::MediaPlaybackAutoRepeatMode as Mode,
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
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

pub enum Request {
    Read,
    PlayPause,
    /// Casuale e ripeti di Spotify.
    Spotify,
    Command(Op),
}

/// Il brano ha un thread suo, ad «appartamento multiplo»: in quello delle azioni, che è ad
/// appartamento singolo, le attese di Windows sui contenuti multimediali non tornano mai. E se un
/// lettore non risponde si ferma solo il suo tasto.
pub fn spawn(report: Sender<super::Report>) -> Sender<Request> {
    let (requests, waiting) = channel::<Request>();
    thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut player = Player::default();
        while let Ok(first) = waiting.recv() {
            // le letture accumulate valgono per una e i salti si sommano; il resto si esegue tutto
            let (mut playing, mut state, mut seconds) = (false, false, 0);
            let mut done = Vec::new();
            for request in std::iter::once(first).chain(waiting.try_iter()) {
                match request {
                    Request::Read => playing = true,
                    Request::PlayPause => {
                        playing = true;
                        done.push(player.play_pause());
                    }
                    Request::Spotify => state = true,
                    Request::Command(Op::Forward) => seconds += spotify::SEEK_SECONDS,
                    Request::Command(Op::Back) => seconds -= spotify::SEEK_SECONDS,
                    Request::Command(op) => {
                        state = true;
                        done.push(player.toggle(op));
                    }
                }
            }
            if seconds != 0 {
                done.push(player.seek(seconds));
            }
            for error in done.into_iter().filter_map(Result::err) {
                let _ = report.send(super::Report::Failed(error));
            }
            if playing && report.send(super::Report::NowPlaying(player.now())).is_err() {
                break;
            }
            if state && report.send(super::Report::Spotify(player.spotify_state())).is_err() {
                break;
            }
        }
    });
    requests
}

/// Quello che si tiene tra una lettura e l'altra, per non rileggere la copertina ogni secondo.
#[derive(Default)]
struct Player {
    manager: Option<Manager>,
    track: Option<(String, String)>,
    cover: Option<Arc<Vec<u8>>>,
    since: Option<Instant>,
    /// L'ultimo salto: dove, quando, e con che posizione già letta. Spotify aggiorna la posizione con
    /// calma: senza, gli scatti veloci di una manopola partirebbero tutti dallo stesso punto.
    jumped: Option<(i64, Instant, i64)>,
    /// Il pulsante «casuale» di Spotify.
    button: Button,
}

impl Player {
    fn session(&mut self) -> Option<Session> {
        if self.manager.is_none() {
            self.manager = Manager::RequestAsync().ok().and_then(|request| request.join().ok());
        }
        self.manager.as_ref()?.GetCurrentSession().ok()
    }

    /// `None`: nessun programma sta offrendo qualcosa da ascoltare.
    fn now(&mut self) -> Option<NowPlaying> {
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

    /// La sessione di Spotify, anche quando il lettore «corrente» di Windows è un altro.
    fn spotify(&mut self) -> Option<Session> {
        self.session();
        let sessions = self.manager.as_ref()?.GetSessions().ok()?;
        sessions.into_iter().find(|s| s.SourceAppUserModelId().is_ok_and(|id| id.to_string().to_lowercase().contains("spotify")))
    }

    fn spotify_state(&mut self) -> Option<spotify::State> {
        let info = self.spotify()?.GetPlaybackInfo().ok()?;
        let windows = info.IsShuffleActive().and_then(|v| v.Value()).ok()?;
        let shuffle = spotify::shuffle_state(windows, windows.then(|| self.button.read()).flatten());
        let repeat = repeat_of(info.AutoRepeatMode().and_then(|v| v.Value()).ok()?);
        Some(spotify::State { shuffle, repeat })
    }

    fn toggle(&mut self, op: Op) -> Result<(), String> {
        let session = self.spotify().ok_or(tr("Spotify non è aperto", "Spotify is not open"))?;
        // il pulsante di Spotify fa da sé il suo giro: spenta, casuale, casuale intelligente
        if op == Op::Shuffle && self.button.press()? {
            return Ok(());
        }
        let now = self.spotify_state().ok_or(tr("Spotify non dice com'è messo", "Spotify does not say how it is set"))?;
        let accepted = match op {
            Op::Shuffle => session.TryChangeShuffleActiveAsync(now.shuffle == spotify::Shuffle::Off),
            _ => session.TryChangeAutoRepeatModeAsync(match now.repeat.next() {
                Repeat::Off => Mode::None,
                Repeat::All => Mode::List,
                Repeat::One => Mode::Track,
            }),
        }
        .and_then(|request| request.join())
        .map_err(|e| e.message())?;
        if !accepted {
            return Err(tr("Spotify non ha accettato il cambio", "Spotify did not accept the change").into());
        }
        // ci mette un attimo a dire com'è adesso
        thread::sleep(Duration::from_millis(150));
        Ok(())
    }

    fn seek(&mut self, seconds: i64) -> Result<(), String> {
        let session = self.spotify().ok_or(tr("Spotify non è aperto", "Spotify is not open"))?;
        let read = || -> windows::core::Result<_> {
            let timeline = session.GetTimelineProperties()?;
            let playing = session.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
            Ok((timeline.Position()?.Duration, timeline.LastUpdatedTime()?.UniversalTime, timeline.MinSeekTime()?.Duration, timeline.MaxSeekTime()?.Duration, playing))
        };
        let (mut position, updated, min, max, playing) = read().map_err(|e| e.message())?;
        let mut since = if playing { ticks_now() - updated } else { 0 };
        if let Some((target, at, seen)) = self.jumped
            && seen == updated
            && at.elapsed() < Duration::from_secs(3)
        {
            position = target;
            since = if playing { at.elapsed().as_nanos() as i64 / 100 } else { 0 };
        }
        let target = spotify::seek_target(position, since, seconds, min, max);
        if !session.TryChangePlaybackPositionAsync(target).and_then(|request| request.join()).map_err(|e| e.message())? {
            return Err(tr("Spotify non ha accettato il salto", "Spotify did not accept the jump").into());
        }
        self.jumped = Some((target, Instant::now(), updated));
        Ok(())
    }

    fn play_pause(&mut self) -> Result<(), String> {
        let session = self.session().ok_or(tr("non c'è niente in ascolto", "nothing is playing"))?;
        session.TryTogglePlayPauseAsync().and_then(|request| request.join()).map_err(|e| e.message())?;
        Ok(())
    }
}

fn repeat_of(mode: Mode) -> Repeat {
    match mode {
        Mode::List => Repeat::All,
        Mode::Track => Repeat::One,
        _ => Repeat::Off,
    }
}

/// Adesso, nelle unità di Windows: decimi di microsecondo dal 1601.
fn ticks_now() -> i64 {
    let since_1970 = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    since_1970.as_nanos() as i64 / 100 + 116_444_736_000_000_000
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
