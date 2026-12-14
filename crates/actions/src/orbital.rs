//! Le richieste a Orbital: HTTPS con il client di Windows, in un thread suo (le attese di Windows
//! non devono stare in quello delle azioni).

use std::{
    sync::{
        Once,
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use opendocky_core::orbital::{self, Count, Problem, Status};
use windows::{
    Foundation::Uri,
    Storage::Streams::UnicodeEncoding,
    Web::Http::{
        Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCookieUsageBehavior},
        HttpClient, HttpMethod, HttpRequestMessage, HttpStringContent,
    },
    Win32::System::Com::{COINIT_MULTITHREADED, CoIncrementMTAUsage, CoInitializeEx},
    core::HSTRING,
};

/// Oltre questo si lascia perdere.
const PATIENCE: Duration = Duration::from_secs(15);

pub struct Request {
    pub url: String,
    /// La chiave cifrata, com'è nelle impostazioni.
    pub key: String,
    pub wanted: Vec<Count>,
}

pub fn spawn(report: Sender<super::Report>) -> Sender<Request> {
    let (requests, waiting) = channel::<Request>();
    thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        while let Ok(mut request) = waiting.recv() {
            // di quelle accumulate conta l'ultima
            while let Ok(next) = waiting.try_recv() {
                request = next;
            }
            let status = ask(&request.url, &request.key, &request.wanted);
            if report.send(super::Report::Orbital(status)).is_err() {
                break;
            }
        }
    });
    requests
}

/// Prova indirizzo e chiave, per il pulsante nella finestra.
pub fn check(url: &str, key: &str) -> Result<(), String> {
    if url.is_empty() || key.is_empty() {
        return Err("salva prima l'indirizzo e la chiave".into());
    }
    let (url, key) = (url.to_string(), key.to_string());
    // il thread della prova finisce subito: senza questo, con lui sparirebbe quello che Windows ha
    // preparato (e che il programma tiene da parte), e la volta dopo si chiuderebbe di colpo
    static KEEP: Once = Once::new();
    KEEP.call_once(|| {
        let _ = unsafe { CoIncrementMTAUsage() };
    });
    let answer = thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        ask(&url, &key, &[Count::Tasks])
    });
    match answer.join() {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(Problem::KeyRefused)) => Err("Orbital ha rifiutato la chiave".into()),
        Ok(Err(Problem::NotConnected)) => Err("la chiave salvata non si rilegge: rimettila".into()),
        Ok(Err(Problem::Unreachable(why))) => Err(format!("Orbital non risponde: {why}")),
        Err(_) => Err("la prova non è riuscita".into()),
    }
}

fn ask(url: &str, key: &str, wanted: &[Count]) -> Status {
    let key = super::unseal_secret(key).map_err(|_| Problem::NotConnected)?;
    let client = client().map_err(unreachable)?;
    let address = format!("{url}/api/mcp");
    orbital::read(wanted, |body| post(&client, &address, &key, &body))
}

fn unreachable(error: windows::core::Error) -> Problem {
    Problem::Unreachable(error.message().trim().to_string())
}

/// Niente copie, cookie o reindirizzamenti: la chiave va solo all'indirizzo scritto.
fn client() -> windows::core::Result<HttpClient> {
    let filter = HttpBaseProtocolFilter::new()?;
    filter.SetAllowAutoRedirect(false)?;
    filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
    filter.CacheControl()?.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
    HttpClient::Create(&filter)
}

fn post(client: &HttpClient, address: &str, key: &str, body: &str) -> Result<String, Problem> {
    let send = || -> windows::core::Result<_> {
        let message = HttpRequestMessage::Create(&HttpMethod::Post()?, &Uri::CreateUri(&HSTRING::from(address))?)?;
        let headers = message.Headers()?;
        headers.TryAppendWithoutValidation(&HSTRING::from("Authorization"), &HSTRING::from(format!("Bearer {key}")))?;
        headers.TryAppendWithoutValidation(&HSTRING::from("Accept"), &HSTRING::from("application/json, text/event-stream"))?;
        let content = HttpStringContent::CreateFromStringWithEncodingAndMediaType(&HSTRING::from(body), UnicodeEncoding::Utf8, &HSTRING::from("application/json"))?;
        message.SetContent(&content)?;
        client.SendRequestAsync(&message)
    };
    let operation = send().map_err(unreachable)?;
    let started = Instant::now();
    // 0 = ancora in corso
    while operation.Status().map_err(unreachable)?.0 == 0 {
        if started.elapsed() > PATIENCE {
            let _ = operation.Cancel();
            return Err(Problem::Unreachable("troppo lento a rispondere".into()));
        }
        thread::sleep(Duration::from_millis(20));
    }
    let response = operation.GetResults().map_err(unreachable)?;
    let code = response.StatusCode().map_err(unreachable)?.0;
    match code {
        200..300 => Ok(response.Content().and_then(|c| c.ReadAsStringAsync()?.join()).map_err(unreachable)?.to_string()),
        401 | 403 => Err(Problem::KeyRefused),
        _ => Err(Problem::Unreachable(format!("errore {code}"))),
    }
}
