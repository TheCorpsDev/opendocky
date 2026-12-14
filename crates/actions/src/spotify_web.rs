//! Nome e copertina di una playlist, chiesti a Spotify con il suo link. Non serve accedere: è quello
//! che Spotify dà a chiunque per le anteprime. Si chiede una volta, quando si mette il link.

use std::{
    thread,
    time::{Duration, Instant},
};

use opendocky_core::spotify;
use windows::{
    Foundation::Uri,
    Storage::Streams::DataReader,
    Web::Http::{Filters::HttpBaseProtocolFilter, HttpClient, HttpMethod, HttpRequestMessage},
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    core::HSTRING,
};

const PATIENCE: Duration = Duration::from_secs(8);
const MAX_BYTES: u32 = 5 * 1024 * 1024;
const NOTHING: &str = "Spotify non dà nome e copertina di questo link (forse la playlist è privata)";

/// Il nome e, quando c'è, la copertina.
pub fn cover(link: &str) -> Result<(String, Option<Vec<u8>>), String> {
    let uri = spotify::uri(link).ok_or("questo non è il link di una playlist, un album o un artista di Spotify")?;
    // i «Brani che ti piacciono» sono tuoi: non c'è niente da chiedere
    let Some(address) = spotify::preview_address(&uri) else { return Ok(("Preferiti".into(), None)) };
    super::keep_com();
    thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (title, picture) = spotify::preview(&get(&address)?).ok_or(NOTHING)?;
        let picture = picture.and_then(|address| get(&address).ok());
        Ok((title, picture))
    })
    .join()
    .map_err(|_| "la richiesta a Spotify non è riuscita".to_string())?
}

/// Una lettura semplice: niente cookie né reindirizzamenti, e non oltre qualche secondo.
fn get(address: &str) -> Result<Vec<u8>, String> {
    let unreachable = |e: windows::core::Error| format!("Spotify non risponde: {}", e.message().trim());
    let send = || -> windows::core::Result<_> {
        let filter = HttpBaseProtocolFilter::new()?;
        filter.SetAllowAutoRedirect(false)?;
        let client = HttpClient::Create(&filter)?;
        let message = HttpRequestMessage::Create(&HttpMethod::Get()?, &Uri::CreateUri(&HSTRING::from(address))?)?;
        client.SendRequestAsync(&message)
    };
    let operation = send().map_err(unreachable)?;
    let started = Instant::now();
    // 0 = ancora in corso
    while operation.Status().map_err(unreachable)?.0 == 0 {
        if started.elapsed() > PATIENCE {
            let _ = operation.Cancel();
            return Err("Spotify è troppo lento a rispondere".into());
        }
        thread::sleep(Duration::from_millis(20));
    }
    let response = operation.GetResults().map_err(unreachable)?;
    if !response.IsSuccessStatusCode().map_err(unreachable)? {
        return Err(NOTHING.into());
    }
    let read = || -> windows::core::Result<Option<Vec<u8>>> {
        let buffer = response.Content()?.ReadAsBufferAsync()?.join()?;
        if buffer.Length()? > MAX_BYTES {
            return Ok(None);
        }
        let mut bytes = vec![0; buffer.Length()? as usize];
        DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
        Ok(Some(bytes))
    };
    read().map_err(unreachable)?.ok_or_else(|| "la risposta di Spotify è troppo grande".into())
}
