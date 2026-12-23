//! Le richieste web dei tasti: HTTPS con il client di Windows, ognuna in un thread suo (le attese
//! non devono fermare le altre azioni). Niente cookie, copie o reindirizzamenti: l'intestazione
//! Authorization va solo all'indirizzo scritto nel tasto.
//!
//! Si usa WinHTTP perché permette di spegnere l'accesso automatico: `HttpClient`, se un server della rete
//! interna chiede l'accesso di Windows, lo comincia da solo con l'utente del PC.

use std::{
    ffi::c_void,
    sync::mpsc::{Sender, channel},
    thread,
    time::{Duration, Instant},
};

use opendocky_core::lang::tr;
use opendocky_core::web::{Method, PATIENCE_MS, Reply};
use windows::{
    Foundation::Uri,
    Win32::{
        Networking::WinHttp::*,
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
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
    // a capo o altri caratteri di controllo aggiungerebbero intestazioni
    if auth.chars().any(char::is_control) {
        return Reply::failed(tr("chiave illeggibile", "unreadable key"));
    }
    // i limiti di WinHTTP valgono per ogni fase: quello complessivo si tiene qui, e intanto la richiesta finisce da sé
    let (done, answer) = channel();
    let (url, body) = (url.to_string(), body.to_string());
    thread::spawn(move || {
        let _ = done.send(ask(method, &url, &body, &auth));
    });
    match answer.recv_timeout(Duration::from_millis(PATIENCE_MS)) {
        Ok(Ok(reply)) => reply,
        Ok(Err(error)) => Reply::failed(problem(&error)),
        Err(_) => Reply::failed(tr("timeout", "timeout")),
    }
}

/// Come `send`, per chi è già in un thread dei flussi: un thread a parte, così Windows non si
/// confonde con quello che c'è già inizializzato.
pub fn send_blocking(method: Method, url: String, body: String, auth: String) -> Reply {
    thread::spawn(move || send(method, &url, &body, &auth)).join().unwrap_or_else(|_| Reply::failed(tr("richiesta non riuscita", "request failed")))
}

/// Perché non è arrivata una risposta: sul tasto si leggono le prime lettere.
fn problem(error: &Error) -> String {
    match error.code().0 as u32 & 0xffff {
        ERROR_WINHTTP_TIMEOUT => tr("timeout", "timeout").into(),
        ERROR_WINHTTP_NAME_NOT_RESOLVED => tr("ignoto: il nome non esiste", "not found: no such name").into(),
        ERROR_WINHTTP_CANNOT_CONNECT | ERROR_WINHTTP_CONNECTION_ERROR => tr("assente: non risponde nessuno", "no answer").into(),
        ERROR_WINHTTP_SECURE_FAILURE => tr("insicuro: certificato non valido", "not safe: invalid certificate").into(),
        code => match error.message().trim() {
            "" => format!("WinHTTP {code}"),
            message => message.chars().take(60).collect(),
        },
    }
}

/// Un handle di WinHTTP, chiuso quando non serve più.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() { Err(Error::from_thread()) } else { Ok(Self(raw)) }
    }

    fn set(&self, option: u32, value: u32) -> Result<()> {
        unsafe { WinHttpSetOption(Some(self.0), option, Some(&value.to_ne_bytes())) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn ask(method: Method, url: &str, body: &str, auth: &str) -> Result<Reply> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    // la forma canonica ha già i nomi accentati e gli spazi scritti come li vuole la rete
    let address = Uri::CreateUri(&Uri::CreateUri(&HSTRING::from(url))?.AbsoluteCanonicalUri()?)?;
    // `utente:password@` non si manda: meglio dirlo che far sembrare che funzioni
    if !address.UserName()?.is_empty() || !address.Password()?.is_empty() {
        return Ok(Reply::failed(tr("utente nell'indirizzo", "user name in the address")));
    }
    let host = address.Host()?.to_string();
    let host = if host.contains(':') { format!("[{host}]") } else { host };
    let object = HSTRING::from(format!("{}{}", address.Path()?, address.Query()?));
    let secure = if address.SchemeName()? == "https" { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
    let patience = PATIENCE_MS as i32;

    // ognuno serve al successivo e si chiudono al contrario
    let session = Handle::new(unsafe { WinHttpOpen(PCWSTR::null(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0) })?;
    unsafe { WinHttpSetTimeouts(session.0, patience, patience, patience, patience)? };
    session.set(WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, PATIENCE_MS as u32)?;
    // dove TLS 1.3 non c'è, restano le versioni scelte da Windows
    let _ = session.set(WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3);
    let connection = Handle::new(unsafe { WinHttpConnect(session.0, &HSTRING::from(host), address.Port()? as u16, 0) })?;
    let verb = if method == Method::Post { w!("POST") } else { w!("GET") };
    let request = Handle::new(unsafe {
        WinHttpOpenRequest(connection.0, verb, &object, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), secure | WINHTTP_FLAG_REFRESH)
    })?;
    // un server che chiede l'accesso riceve solo quello che c'è nel tasto, mai l'utente di Windows
    request.set(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES)?;

    let mut headers = Vec::new();
    if !auth.is_empty() {
        headers.push(format!("Authorization: {auth}"));
    }
    let body = if method == Method::Post { body.as_bytes() } else { &[] };
    if !body.is_empty() {
        let kind = if body.trim_ascii_start().starts_with(b"{") || body.trim_ascii_start().starts_with(b"[") { "application/json" } else { "text/plain" };
        headers.push(format!("Content-Type: {kind}; charset=UTF-8"));
    }
    let headers: Vec<u16> = headers.join("\r\n").encode_utf16().collect();

    let started = Instant::now();
    let length = body.len() as u32;
    unsafe {
        WinHttpSendRequest(
            request.0,
            (!headers.is_empty()).then_some(&headers[..]),
            (!body.is_empty()).then_some(body.as_ptr().cast()),
            length,
            length,
            0,
        )?;
        // bastano le intestazioni: del contenuto, che può essere grande, non si fa niente
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
    }
    let mut code = 0u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut code).cast()),
            &mut size,
            std::ptr::null_mut(),
        )?;
    }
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
    /// comparire una finestra che le chiede. Un nome senza punti per Windows può essere la rete interna, dove
    /// certi programmi accedono da soli.
    #[test]
    fn a_server_asking_for_the_windows_login_gets_nothing() {
        let schemes = ["NTLM", "Negotiate", "Basic realm=\"prova\""];
        for (host, scheme) in ["127.0.0.1", "localhost"].into_iter().flat_map(|host| schemes.map(|scheme| (host, scheme))) {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{host}:{}/", listener.local_addr().unwrap().port());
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
            assert_eq!(reply.code, Some(401), "{host}, {scheme}: {reply:?}");
            assert!(seen.starts_with("get /") && !seen.contains("authorization:"), "{host}, {scheme}: {seen}");
        }
    }

    #[test]
    fn only_the_header_of_the_key_is_sent() {
        let (url, server) = fake_server("200 OK");
        let sealed = crate::seal_secret("Bearer prova").unwrap();
        assert!(send(Method::Get, &format!("{url}?a=è b"), "", &sealed).up());
        let seen = server.join().unwrap();
        assert!(seen.starts_with("GET /prova?a=%C3%A8%20b HTTP") && seen.contains("Authorization: Bearer prova\r\n"), "{seen}");
        assert!(!seen.to_lowercase().contains("cookie") && !seen.to_lowercase().contains("user-agent"), "{seen}");

        let broken = crate::seal_secret("Bearer prova\r\nX-Altro: 1").unwrap();
        assert!(send(Method::Get, &url, "", &broken).code.is_none(), "un a capo aggiungerebbe un'intestazione");
        assert!(send(Method::Get, &url.replace("//", "//utente:password@"), "", "").code.is_none());
    }

    #[test]
    fn an_address_nobody_listens_on_fails_without_a_code() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let reply = send(Method::Get, &format!("http://127.0.0.1:{port}/"), "", "");
        assert!(reply.code.is_none() && !reply.problem.is_empty() && !reply.up(), "{reply:?}");
    }
}
