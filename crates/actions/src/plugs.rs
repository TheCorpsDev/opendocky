//! Le prese Tapo, in rete locale, con la libreria `tapo` (non ufficiale). Stanno in un thread loro,
//! con il suo motore asincrono: una presa che non risponde non ferma il dispositivo.
//!
//! Dopo pochi accessi sbagliati una presa si blocca: un account rifiutato non si riprova da solo,
//! solo quando l'utente cambia la password o cerca di nuovo le prese.

use std::{
    collections::HashMap,
    net::Ipv4Addr,
    sync::{
        Mutex,
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use ::tapo::{ApiClient, Error, PlugEnergyMonitoringHandler, PlugHandler, TapoResponseError};
use opendocky_core::lang::tr;
use opendocky_core::tapo::{self, Plug, PlugState, Problem, Reading, TapoOp};
use opendocky_core::tf;
use tokio::{runtime::Runtime, task::JoinSet};
use tokio_stream::StreamExt;

use super::Report;

/// Oltre questo la presa non risponde.
const PATIENCE: Duration = Duration::from_secs(5);
/// Quanto si ascoltano le risposte di una ricerca. La richiesta si ripete ogni 3 secondi: una risposta
/// in rete locale a volte si perde.
const SEARCH_SECONDS: u64 = 7;
/// Per le prese che non rispondono non si ricerca in rete più spesso di così.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    pub email: String,
    /// La password cifrata, com'è nelle impostazioni.
    pub secret: String,
}

pub enum Request {
    /// Come sono le prese dei tasti in vista; `true` = anche il consumo.
    Read { account: Account, plugs: Vec<(Plug, bool)> },
    Set { account: Account, plug: Plug, op: TapoOp },
}

/// L'account che una presa ha rifiutato, e se si è bloccata.
static REFUSED: Mutex<Option<(Account, bool)>> = Mutex::new(None);

fn refused(account: &Account) -> Option<Problem> {
    let refused = REFUSED.lock().unwrap_or_else(|e| e.into_inner());
    refused.as_ref().filter(|(known, _)| known == account).map(|(_, locked)| Problem::Refused { locked: *locked })
}

fn forget_refusal() {
    *REFUSED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Cosa è andato storto; un rifiuto dell'accesso viene segnato.
fn problem(account: &Account, error: &Error) -> Problem {
    if let Error::Tapo(TapoResponseError::Unauthorized { kind, .. }) = error {
        let locked = *kind == "TPAP_AUTH_ATTEMPTS_LIMIT";
        if locked || matches!(*kind, "HASH_MISMATCH" | "TPAP_CREDENTIALS" | "TPAP_HASH_MISMATCH" | "FORBIDDEN") {
            *REFUSED.lock().unwrap_or_else(|e| e.into_inner()) = Some((account.clone(), locked));
            return Problem::Refused { locked };
        }
    }
    Problem::Unreachable(error.to_string())
}

/// Il problema in parole, per il registro e la finestra.
pub fn explain(problem: &Problem) -> String {
    match problem {
        Problem::NotConnected => tr("Tapo non è collegato", "Tapo is not connected").into(),
        Problem::Refused { locked: false } => tr(
            "la presa ha rifiutato l'accesso: controlla email e password dell'account TP-Link",
            "the plug refused the login: check the email and password of the TP-Link account",
        )
        .into(),
        Problem::Refused { locked: true } => tr(
            "la presa si è bloccata per i troppi tentativi: aspetta un po' prima di riprovare",
            "the plug locked itself after too many attempts: wait a while before trying again",
        )
        .into(),
        Problem::Unreachable(why) => tf!("la presa non risponde: {why}", "the plug does not answer: {why}"),
    }
}

enum Handler {
    Plain(PlugHandler),
    Metered(PlugEnergyMonitoringHandler),
}

impl Handler {
    async fn connect(account: &Account, password: &str, plug: &Plug) -> Result<Self, Error> {
        let client = ApiClient::new(account.email.clone(), password.to_string()).with_timeout(PATIENCE);
        Ok(if tapo::measures_power(&plug.model) {
            Handler::Metered(client.p115(plug.ip.clone()).await?)
        } else {
            Handler::Plain(client.p100(plug.ip.clone()).await?)
        })
    }

    /// Se è accesa, e il nome dato nell'app Tapo.
    async fn info(&self) -> Result<(bool, String), Error> {
        Ok(match self {
            Handler::Plain(plug) => {
                let info = plug.get_device_info().await?;
                (info.device_on, info.nickname)
            }
            Handler::Metered(plug) => {
                let info = plug.get_device_info().await?;
                (info.device_on, info.nickname)
            }
        })
    }

    async fn switch(&self, on: bool) -> Result<(), Error> {
        match (self, on) {
            (Handler::Plain(plug), true) => plug.on().await,
            (Handler::Plain(plug), false) => plug.off().await,
            (Handler::Metered(plug), true) => plug.on().await,
            (Handler::Metered(plug), false) => plug.off().await,
        }
    }

    /// Legge com'è e, per un interruttore, la porta allo stato voluto: `target` lo ricorda, così
    /// rifare la richiesta non inverte due volte.
    async fn talk(&self, job: Job, target: &mut Option<bool>) -> Result<PlugState, Error> {
        let (mut on, _) = self.info().await?;
        let mut milliwatts = None;
        match job {
            Job::Switch(op) => {
                let wanted = *target.get_or_insert(match op {
                    TapoOp::Toggle => !on,
                    TapoOp::On => true,
                    TapoOp::Off => false,
                });
                self.switch(wanted).await?;
                on = wanted;
            }
            Job::Read { watts: true } if on => milliwatts = self.milliwatts().await,
            Job::Read { .. } => {}
        }
        Ok(PlugState { on, milliwatts })
    }

    /// Il consumo in millesimi di watt. La lettura in watt interi serve solo se l'altra manca.
    async fn milliwatts(&self) -> Option<u64> {
        let Handler::Metered(plug) = self else { return None };
        match plug.get_energy_usage().await.ok().and_then(|usage| usage.current_power) {
            Some(milliwatts) => Some(milliwatts),
            None => plug.get_current_power().await.ok().map(|power| power.current_power * 1000),
        }
    }
}

#[derive(Default)]
struct Plugs {
    /// Un solo accesso per presa: la sessione si tiene.
    open: HashMap<String, (Account, Handler)>,
    /// L'ultima ricerca: vale per tutte le prese che non rispondono.
    seen: Option<(Instant, Vec<Plug>)>,
    /// Gli indirizzi ritrovati, da usare finché le impostazioni non li hanno.
    moved: HashMap<String, String>,
}

/// Cosa fare di una presa.
#[derive(Clone, Copy)]
enum Job {
    Read { watts: bool },
    Switch(TapoOp),
}

impl Plugs {
    /// Un tentativo sull'indirizzo scritto in `plug`. Per un interruttore `target` ricorda lo stato
    /// voluto: ripetendo il tentativo non si inverte due volte.
    async fn attempt(&mut self, account: &Account, plug: &Plug, job: Job, target: &mut Option<bool>) -> Result<PlugState, Problem> {
        if let Some(problem) = refused(account) {
            return Err(problem);
        }
        if self.open.get(&plug.id).is_none_or(|(known, _)| known != account) {
            let password = super::unseal_secret(&account.secret).map_err(|_| Problem::NotConnected)?;
            let handler = Handler::connect(account, &password, plug).await.map_err(|e| problem(account, &e))?;
            self.open.insert(plug.id.clone(), (account.clone(), handler));
        }
        let handler = &self.open[&plug.id].1;
        let mut result = handler.talk(job, target).await;
        // la presa chiude la connessione rimasta ferma: la richiesta dopo fallisce e, rifatta, passa
        if result.as_ref().is_err_and(|error| !matches!(error, Error::Tapo(_))) {
            result = handler.talk(job, target).await;
        }
        result.map_err(|e| {
            // sessione scaduta o collegamento caduto: la prossima volta si rientra
            self.open.remove(&plug.id);
            problem(account, &e)
        })
    }

    /// Come `attempt`, riprovando una volta (sessione scaduta) e, se la presa ha cambiato indirizzo,
    /// ritrovandola in rete.
    async fn run(&mut self, account: &Account, mut plug: Plug, job: Job, report: &Sender<Report>) -> Result<PlugState, Problem> {
        if let Some(ip) = self.moved.get(&plug.id) {
            plug.ip = ip.clone();
        }
        let mut target = None;
        let cached = self.open.contains_key(&plug.id);
        let mut result = self.attempt(account, &plug, job, &mut target).await;
        if cached && matches!(result, Err(Problem::Unreachable(_))) {
            result = self.attempt(account, &plug, job, &mut target).await;
        }
        if matches!(result, Err(Problem::Unreachable(_))) {
            if self.seen.as_ref().is_none_or(|(at, _)| at.elapsed() >= LOOK_AGAIN) {
                let found = scan().await;
                self.seen = Some((Instant::now(), found));
            }
            let found = self.seen.iter().flat_map(|(_, found)| found).find(|found| found.id == plug.id && found.ip != plug.ip);
            if let Some(ip) = found.map(|found| found.ip.clone()) {
                let _ = report.send(Report::TapoMoved(plug.id.clone(), ip.clone()));
                self.moved.insert(plug.id.clone(), ip.clone());
                plug.ip = ip;
                result = self.attempt(account, &plug, job, &mut target).await;
            }
        }
        result
    }
}

/// Gli indirizzi di diffusione delle reti a cui il computer è collegato.
fn broadcasts() -> Vec<Ipv4Addr> {
    use windows::Win32::NetworkManagement::IpHelper::{GetIpAddrTable, MIB_IPADDRTABLE};
    let mut size = 0u32;
    unsafe { GetIpAddrTable(None, &mut size, false) };
    // di `u32`, così il blocco è allineato come la tabella
    let mut buffer = vec![0u32; (size as usize).div_ceil(4) + 64];
    size = (buffer.len() * 4) as u32;
    let table = buffer.as_mut_ptr().cast::<MIB_IPADDRTABLE>();
    let mut found = Vec::new();
    if unsafe { GetIpAddrTable(Some(table), &mut size, false) } == 0 {
        let rows = unsafe { std::slice::from_raw_parts((*table).table.as_ptr(), (*table).dwNumEntries as usize) };
        for row in rows {
            let address = Ipv4Addr::from(row.dwAddr.to_ne_bytes());
            let mask = u32::from_ne_bytes(row.dwMask.to_ne_bytes());
            if address.is_loopback() || address.is_link_local() || address.is_unspecified() || mask == 0 {
                continue;
            }
            let broadcast = u32::from_ne_bytes(address.octets()) | !mask;
            found.push(Ipv4Addr::from(broadcast.to_ne_bytes()));
        }
    }
    if found.is_empty() {
        found.push(Ipv4Addr::BROADCAST);
    }
    found
}

/// Chiede alle prese di presentarsi, senza accesso: indirizzo, MAC e modello.
async fn scan() -> Vec<Plug> {
    let mut networks = JoinSet::new();
    for broadcast in broadcasts() {
        networks.spawn(async move {
            let mut found = Vec::new();
            let Ok(mut answers) = ApiClient::discover_devices_raw(broadcast.to_string(), SEARCH_SECONDS).await else { return found };
            while let Some(answer) = answers.next().await {
                let Ok(answer) = answer else { continue };
                let field = |name: &str| answer.message["result"][name].as_str().unwrap_or_default().to_string();
                let (id, model) = (field("mac"), field("device_model"));
                if !id.is_empty() && tapo::supported(&model) {
                    found.push(Plug { id, name: String::new(), model, ip: answer.ip.to_string() });
                }
            }
            found
        });
    }
    let mut all: Vec<Plug> = Vec::new();
    while let Some(found) = networks.join_next().await {
        for plug in found.unwrap_or_default() {
            if all.iter().all(|known| known.id != plug.id) {
                all.push(plug);
            }
        }
    }
    all
}

fn runtime() -> Option<Runtime> {
    tokio::runtime::Builder::new_current_thread().enable_all().build().ok()
}

pub fn spawn(report: Sender<Report>) -> Sender<Request> {
    let (requests, waiting) = channel::<Request>();
    thread::spawn(move || {
        let Some(runtime) = runtime() else { return };
        let mut plugs = Plugs::default();
        while let Ok(first) = waiting.recv() {
            // gli accumulati: i comandi tutti e in ordine, delle letture solo l'ultima
            let mut switches = Vec::new();
            let mut read = None;
            for request in std::iter::once(first).chain(waiting.try_iter()) {
                match request {
                    Request::Set { account, plug, op } => switches.push((account, plug, op)),
                    Request::Read { account, plugs } => read = Some((account, plugs)),
                }
            }
            for (account, plug, op) in switches {
                let (id, name) = (plug.id.clone(), plug.name.clone());
                let result = runtime.block_on(plugs.run(&account, plug, Job::Switch(op), &report));
                let _ = report.send(Report::TapoSwitched(name, result.as_ref().map(|state| state.on).map_err(Problem::clone)));
                let _ = report.send(Report::Tapo(id, result));
            }
            if let Some((account, wanted)) = read {
                for (plug, watts) in wanted {
                    let id = plug.id.clone();
                    let result: Reading = runtime.block_on(plugs.run(&account, plug, Job::Read { watts }, &report));
                    if report.send(Report::Tapo(id, result)).is_err() {
                        return;
                    }
                }
            }
        }
    });
    requests
}

/// Cerca le prese in rete ed entra in ognuna per saperne il nome. È un gesto dell'utente, quindi un
/// account rifiutato prima si riprova; al primo rifiuto ci si ferma, per non bloccare le prese.
/// `known`: quelle già trovate, da provare anche se la ricerca non le vede.
pub fn search(email: &str, secret: &str, known: &[Plug]) -> Result<Vec<Plug>, String> {
    if email.is_empty() || secret.is_empty() {
        return Err(tr("salva prima email e password", "save the email and password first").into());
    }
    let account = Account { email: email.to_string(), secret: secret.to_string() };
    let known = known.to_vec();
    let answer = thread::spawn(move || {
        let password = super::unseal_secret(&account.secret)?;
        let runtime = runtime().ok_or_else(|| tr("la ricerca non parte", "the search does not start").to_string())?;
        forget_refusal();
        runtime.block_on(async {
            let mut candidates = scan().await;
            let unseen: Vec<Plug> = known.into_iter().filter(|old| candidates.iter().all(|new| new.id != old.id)).collect();
            candidates.extend(unseen);
            if candidates.is_empty() {
                return Err(tr("nessuna presa Tapo trovata in questa rete", "no Tapo plug found on this network").to_string());
            }
            let mut plugs = Vec::new();
            let mut last = None;
            for mut plug in candidates {
                let entered = async { Handler::connect(&account, &password, &plug).await?.info().await }.await;
                match entered {
                    Ok((_, name)) => {
                        plug.name = name.trim().to_string();
                        plugs.push(plug);
                    }
                    Err(e) => match problem(&account, &e) {
                        refused @ Problem::Refused { .. } => return Err(explain(&refused)),
                        other => last = Some(explain(&other)),
                    },
                }
            }
            match last {
                Some(why) if plugs.is_empty() => Err(why),
                _ => Ok(plugs),
            }
        })
    });
    answer.join().unwrap_or_else(|_| Err(tr("la ricerca non è riuscita", "the search failed").into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cerca le prese della rete vera, senza accesso: `cargo test -p opendocky-actions scan -- --ignored --nocapture`.
    #[test]
    #[ignore = "serve una presa nella rete"]
    fn scan_finds_the_plugs_on_this_network() {
        let found = runtime().unwrap().block_on(scan());
        for plug in &found {
            println!("{} {} {}", plug.model, plug.ip, plug.id);
        }
        assert!(!found.is_empty(), "nessuna presa trovata");
    }
}
