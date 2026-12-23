//! Le richieste a Orbital: HTTPS con il client di Windows, in un thread suo (le attese di Windows
//! non devono stare in quello delle azioni).

use opendocky_core::lang::tr;
use opendocky_core::tf;
use std::{
    sync::{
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
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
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
        return Err(tr("salva prima l'indirizzo e la chiave", "save the address and the key first").into());
    }
    let (url, key) = (url.to_string(), key.to_string());
    super::keep_com();
    let answer = thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        ask(&url, &key, &[Count::Tasks])
    });
    match answer.join() {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(Problem::KeyRefused)) => Err(tr("Orbital ha rifiutato la chiave", "Orbital refused the key").into()),
        Ok(Err(Problem::NotConnected)) => Err(tr("la chiave salvata non si rilegge: rimettila", "the saved key cannot be read: type it again").into()),
        Ok(Err(Problem::Unreachable(why))) => Err(tf!("Orbital non risponde: {why}", "Orbital does not answer: {why}")),
        Err(_) => Err(tr("la prova non è riuscita", "the test failed").into()),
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
    filter.SetAllowUI(false)?;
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
            return Err(Problem::Unreachable(tr("troppo lento a rispondere", "too slow to answer").into()));
        }
        thread::sleep(Duration::from_millis(20));
    }
    let response = operation.GetResults().map_err(unreachable)?;
    let code = response.StatusCode().map_err(unreachable)?.0;
    match code {
        200..300 => Ok(response.Content().and_then(|c| c.ReadAsStringAsync()?.join()).map_err(unreachable)?.to_string()),
        401 | 403 => Err(Problem::KeyRefused),
        _ => Err(Problem::Unreachable(tf!("errore {code}", "error {code}"))),
    }
}
