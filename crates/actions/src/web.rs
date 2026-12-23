//! Le richieste web dei tasti: HTTPS con il client di Windows, ognuna in un thread suo (le attese
//! non devono fermare le altre azioni). Niente cookie, copie o reindirizzamenti: l'intestazione
//! Authorization va solo all'indirizzo scritto nel tasto.

use std::{
    sync::mpsc::{Sender, channel},
    thread,
    time::{Duration, Instant},
};

use opendocky_core::lang::tr;
use opendocky_core::web::{Method, PATIENCE_MS, Reply};
use windows::{
    Foundation::Uri,
    Storage::Streams::UnicodeEncoding,
    Web::Http::{
        Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCookieUsageBehavior},
        HttpClient, HttpCompletionOption, HttpMethod, HttpRequestMessage, HttpStringContent,
    },
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    core::HSTRING,
};

pub struct Request {
    pub url: String,
    pub method: Method,
    pub body: String,
    /// L'intestazione Authorization cifrata, com'è nel tasto; vuota se non c'è.
    pub auth: String,
    /// Il tasto mostra l'esito per un attimo (richiesta) oppure lo tiene (stato).
    pub flash: bool,
}

pub fn spawn(report: Sender<super::Report>) -> Sender<Request> {
    let (requests, waiting) = channel::<Request>();
    thread::spawn(move || {
        while let Ok(request) = waiting.recv() {
            let report = report.clone();
            thread::spawn(move || {
                let reply = send(request.method, &request.url, &request.body, &request.auth);
                let _ = report.send(super::Report::Web { url: request.url, flash: request.flash, reply });
            });
        }
    });
    requests
}

/// Fa la richiesta e aspetta la risposta. Da chiamare in un thread che può aspettare.
pub fn send(method: Method, url: &str, body: &str, auth: &str) -> Reply {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let auth = if auth.is_empty() {
        String::new()
    } else {
        match super::unseal_secret(auth) {
            Ok(value) => value,
            Err(_) => return Reply::failed(tr("chiave illeggibile", "unreadable key")),
        }
    };
    match ask(method, url, body, &auth) {
        Ok(reply) => reply,
        Err(error) => Reply::failed(short(&error.message())),
    }
}

/// Come `send`, per chi è già in un thread dei flussi: un thread a parte, così Windows non si
/// confonde con quello che c'è già inizializzato.
pub fn send_blocking(method: Method, url: String, body: String, auth: String) -> Reply {
    thread::spawn(move || send(method, &url, &body, &auth)).join().unwrap_or_else(|_| Reply::failed(tr("richiesta non riuscita", "request failed")))
}

fn short(message: &str) -> String {
    message.trim().chars().take(60).collect()
}

fn ask(method: Method, url: &str, body: &str, auth: &str) -> windows::core::Result<Reply> {
    let filter = HttpBaseProtocolFilter::new()?;
    filter.SetAllowAutoRedirect(false)?;
    // un server che chiede le credenziali riceve solo quelle del tasto: niente finestre di Windows
    filter.SetAllowUI(false)?;
    filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
    filter.CacheControl()?.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
    let client = HttpClient::Create(&filter)?;
    let verb = if method == Method::Post { HttpMethod::Post()? } else { HttpMethod::Get()? };
    let message = HttpRequestMessage::Create(&verb, &Uri::CreateUri(&HSTRING::from(url))?)?;
    if !auth.is_empty() {
        message.Headers()?.TryAppendWithoutValidation(&HSTRING::from("Authorization"), &HSTRING::from(auth))?;
    }
    if method == Method::Post && !body.is_empty() {
        let kind = if body.trim_start().starts_with(['{', '[']) { "application/json" } else { "text/plain" };
        let content = HttpStringContent::CreateFromStringWithEncodingAndMediaType(&HSTRING::from(body), UnicodeEncoding::Utf8, &HSTRING::from(kind))?;
        message.SetContent(&content)?;
    }
    let started = Instant::now();
    // bastano le intestazioni: del contenuto, che può essere grande, non si fa niente
    let operation = client.SendRequestWithOptionAsync(&message, HttpCompletionOption::ResponseHeadersRead)?;
    // 0 = ancora in corso
    while operation.Status()?.0 == 0 {
        if started.elapsed() > Duration::from_millis(PATIENCE_MS) {
            let _ = operation.Cancel();
            return Ok(Reply::failed(tr("timeout", "timeout")));
        }
        thread::sleep(Duration::from_millis(20));
    }
    let response = operation.GetResults()?;
    let code = response.StatusCode()?.0;
    Ok(Reply::answered(code as u16, started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    /// Un finto server: risponde `status` a una richiesta e restituisce quello che ha letto.
    fn fake_server(status: &str) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/prova", listener.local_addr().unwrap());
        let status = status.to_string();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut seen = Vec::new();
            let mut chunk = [0u8; 2048];
            // si legge finché non è arrivata la richiesta intera (intestazioni e, se c'è, il corpo)
            loop {
                let n = stream.read(&mut chunk).unwrap_or(0);
                seen.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&seen).to_string();
                let complete = text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
                    let wanted = head
                        .lines()
                        .find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                        .unwrap_or(0);
                    body.len() >= wanted
                });
                if n == 0 || complete {
                    break;
                }
            }
            let _ = stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
            String::from_utf8_lossy(&seen).to_string()
        });
        (url, handle)
    }

    #[test]
    fn a_get_reaches_the_server_and_reports_its_code() {
        let (url, server) = fake_server("200 OK");
        let reply = send(Method::Get, &url, "", "");
        let seen = server.join().unwrap();
        assert_eq!(reply.code, Some(200), "{reply:?}");
        assert!(reply.up() && seen.starts_with("GET /prova"), "{seen}");
    }

    #[test]
    fn a_post_carries_its_body() {
        let (url, server) = fake_server("204 No Content");
        let reply = send(Method::Post, &url, "{\"on\":true}", "");
        let seen = server.join().unwrap();
        assert_eq!(reply.code, Some(204), "{reply:?}");
        assert!(seen.starts_with("POST /prova") && seen.ends_with("{\"on\":true}") && seen.to_lowercase().contains("application/json"), "{seen}");
    }

    #[test]
    fn an_error_code_means_down_and_a_redirect_is_not_followed() {
        let (url, server) = fake_server("503 Service Unavailable");
        assert!(!send(Method::Get, &url, "", "").up());
        server.join().unwrap();
        let (url, server) = fake_server("302 Found");
        let reply = send(Method::Get, &url, "", "");
        server.join().unwrap();
        assert_eq!(reply.code, Some(302));
    }

    /// Un indirizzo di stato si controlla ogni 30 secondi: scaricare ogni volta la pagina sarebbe uno spreco.
    #[test]
    fn the_answer_counts_before_its_content_arrives() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let (done, wait) = channel::<()>();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0u8; 2048]);
            // il contenuto promesso non arriva mai
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 50000000\r\n\r\n");
            let _ = wait.recv_timeout(Duration::from_secs(15));
        });
        let reply = send(Method::Get, &url, "", "");
        let _ = done.send(());
        server.join().unwrap();
        assert_eq!(reply.code, Some(200), "{reply:?}");
    }

    /// Un server che chiede l'accesso di Windows non deve ricevere le credenziali dell'utente, né far
    /// comparire una finestra che le chiede.
    #[test]
    fn a_server_asking_for_the_windows_login_gets_nothing() {
        for scheme in ["NTLM", "Negotiate", "Basic realm=\"prova\""] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/", listener.local_addr().unwrap());
            listener.set_nonblocking(true).unwrap();
            let (done, wait) = channel::<()>();
            let server = thread::spawn(move || {
                let mut seen = String::new();
                while wait.try_recv().is_err() {
                    let Ok((mut stream, _)) = listener.accept() else {
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    };
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(700)));
                    let mut chunk = [0u8; 4096];
                    // la stessa connessione può servire a un secondo tentativo
                    while let Ok(n @ 1..) = stream.read(&mut chunk) {
                        seen.push_str(&String::from_utf8_lossy(&chunk[..n]).to_lowercase());
                        let _ = stream.write_all(format!("HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: {scheme}\r\nContent-Length: 0\r\n\r\n").as_bytes());
                    }
                }
                seen
            });
            let reply = send(Method::Get, &url, "", "");
            thread::sleep(Duration::from_millis(300));
            let _ = done.send(());
            let seen = server.join().unwrap();
            assert_eq!(reply.code, Some(401), "{scheme}: {reply:?}");
            assert!(seen.starts_with("get /") && !seen.contains("authorization:"), "{scheme}: {seen}");
        }
    }

    #[test]
    fn an_address_nobody_listens_on_fails_without_a_code() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let reply = send(Method::Get, &format!("http://127.0.0.1:{port}/"), "", "");
        assert!(reply.code.is_none() && !reply.problem.is_empty() && !reply.up(), "{reply:?}");
    }
}
