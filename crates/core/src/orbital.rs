//! Orbital (la dashboard personale dei repository): cosa si conta sui tasti e come si leggono le
//! risposte del suo server MCP. Qui solo testo e JSON: la rete sta in `opendocky-actions`.

use crate::lang::tr;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Il massimo che Orbital manda in un elenco.
const LIMIT: u32 = 200;

/// Cosa conta un tasto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Count {
    /// Le pull request aperte, senza quelle di Dependabot.
    #[default]
    PullRequests,
    /// I workflow il cui ultimo giro su `main` è fallito, più le pull request con i controlli falliti.
    Checks,
    Dependabot,
    /// I task da fare e in corso.
    Tasks,
}

impl Count {
    /// La pagina di Orbital che mostra quello che si è contato.
    pub fn page(self) -> &'static str {
        match self {
            Self::PullRequests => "/panoramica",
            Self::Checks => "/actions",
            Self::Dependabot => "/dependabot",
            Self::Tasks => "/board",
        }
    }
}

/// I conteggi arrivati: solo quelli chiesti.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts(HashMap<Count, u32>);

impl Counts {
    pub fn get(&self, what: Count) -> Option<u32> {
        self.0.get(&what).copied()
    }
}

impl FromIterator<(Count, u32)> for Counts {
    fn from_iter<T: IntoIterator<Item = (Count, u32)>>(items: T) -> Self {
        Self(items.into_iter().collect())
    }
}

/// Perché i conteggi non ci sono.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Indirizzo o chiave non ancora messi.
    NotConnected,
    KeyRefused,
    /// Orbital non risponde, o risponde qualcosa che non si capisce.
    Unreachable(String),
}

/// Quello che i tasti di Orbital devono mostrare.
pub type Status = Result<Counts, Problem>;

/// L'indirizzo di Orbital com'è da usare. La chiave viaggia solo cifrata: `http` vale per il
/// computer stesso.
pub fn base_url(text: &str) -> Result<String, String> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://").unwrap_or(("https", text));
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix("/api/mcp").unwrap_or(rest);
    let host = rest.split(['/', ':']).next().unwrap_or("");
    // con «@» l'host vero potrebbe non essere quello che si legge
    if host.is_empty() || rest.contains(|c: char| c.is_whitespace() || c == '@') {
        return Err(tr("scrivi l'indirizzo di Orbital", "type the Orbital address").into());
    }
    if scheme == "https" || scheme == "http" && matches!(host, "localhost" | "127.0.0.1") {
        Ok(format!("{scheme}://{rest}"))
    } else {
        Err(tr("l'indirizzo deve cominciare con https://", "the address must start with https://").into())
    }
}

fn request(tool: &str, arguments: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments } }).to_string()
}

/// L'elenco dentro la risposta di uno strumento: un testo JSON dentro `result.content`.
fn list(body: &str) -> Result<Vec<Value>, Problem> {
    let unreadable = || Problem::Unreachable(tr("risposta non riconosciuta", "answer not recognised").into());
    let body = body.trim();
    let reply: Value = serde_json::from_str(body.strip_prefix("data:").unwrap_or(body).trim()).map_err(|_| unreadable())?;
    if let Some(message) = reply["error"]["message"].as_str() {
        return Err(Problem::Unreachable(message.to_string()));
    }
    let text = reply["result"]["content"][0]["text"].as_str().ok_or_else(unreadable)?;
    if reply["result"]["isError"] == true {
        return Err(Problem::Unreachable(text.to_string()));
    }
    serde_json::from_str(text).map_err(|_| unreadable())
}

/// Chiede a Orbital quello che serve ai tasti in vista. `post` manda una richiesta e ne torna la
/// risposta.
pub fn read(wanted: &[Count], mut post: impl FnMut(String) -> Result<String, Problem>) -> Status {
    let mut ask = |tool: &str, arguments: Value| list(&post(request(tool, arguments))?);
    let needs = |what: Count| wanted.contains(&what);
    let mut counts = Counts::default();

    let pulls = if needs(Count::PullRequests) || needs(Count::Dependabot) || needs(Count::Checks) {
        ask("list_pull_requests", json!({ "limit": LIMIT }))?
    } else {
        Vec::new()
    };
    let how_many = |test: &dyn Fn(&Value) -> bool| pulls.iter().filter(|p| test(p)).count() as u32;
    if needs(Count::PullRequests) {
        counts.0.insert(Count::PullRequests, how_many(&|p| p["is_dependabot"] != true));
    }
    if needs(Count::Dependabot) {
        counts.0.insert(Count::Dependabot, how_many(&|p| p["is_dependabot"] == true));
    }
    if needs(Count::Checks) {
        let runs = ask("list_workflow_runs", json!({ "limit": LIMIT }))?;
        // di ogni workflow conta solo l'ultimo giro finito: un errore già corretto non resta acceso
        let mut latest: HashMap<(u64, &str), (u64, bool)> = HashMap::new();
        for run in &runs {
            let on_main = matches!(run["branch"].as_str(), Some("main" | "master"));
            if !on_main || run["event"] != "push" || run["status"] != "completed" {
                continue;
            }
            let workflow = (run["repository"]["id"].as_u64().unwrap_or(0), run["workflow"].as_str().unwrap_or(""));
            let id = run["github_id"].as_u64().unwrap_or(0);
            let kept = latest.entry(workflow).or_insert((id, false));
            if id >= kept.0 {
                *kept = (id, run["outcome"] == "fail");
            }
        }
        let broken = latest.values().filter(|(_, failed)| *failed).count() as u32;
        counts.0.insert(Count::Checks, broken + how_many(&|p| p["ci_status"] == "failure"));
    }
    if needs(Count::Tasks) {
        let tasks = ask("list_tasks", json!({ "statuses": ["todo", "in_progress"], "limit": LIMIT }))?;
        counts.0.insert(Count::Tasks, tasks.len() as u32);
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una risposta fatta come quelle di Orbital, con dati inventati.
    fn reply(items: Value) -> String {
        json!({ "jsonrpc": "2.0", "id": 1, "result": { "content": [{ "type": "text", "text": items.to_string() }], "isError": false } }).to_string()
    }

    fn server(request: String) -> Result<String, Problem> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let run = |id: u64, workflow: &str, branch: &str, outcome: &str| json!({ "github_id": id, "workflow": workflow, "branch": branch, "event": "push", "status": "completed", "outcome": outcome, "repository": { "id": 1 } });
        Ok(reply(match request["params"]["name"].as_str().unwrap() {
            "list_pull_requests" => json!([
                { "is_dependabot": false, "ci_status": "success" },
                { "is_dependabot": false, "ci_status": "failure" },
                { "is_dependabot": true, "ci_status": "pending" },
            ]),
            // prima.yml: fallito e poi corretto; altro.yml: ancora rotto; un ramo non conta
            "list_workflow_runs" => json!([run(3, "prima.yml", "main", "ok"), run(2, "altro.yml", "main", "fail"), run(1, "prima.yml", "main", "fail"), run(4, "prima.yml", "feat/x", "fail")]),
            "list_tasks" => {
                assert_eq!(request["params"]["arguments"]["statuses"], json!(["todo", "in_progress"]));
                json!([{}, {}, {}, {}])
            }
            other => panic!("{other}"),
        }))
    }

    #[test]
    fn counts_what_the_keys_ask_for() {
        let all = [Count::PullRequests, Count::Checks, Count::Dependabot, Count::Tasks];
        let counts = read(&all, server).unwrap();
        assert_eq!(all.map(|c| counts.get(c)), [Some(2), Some(2), Some(1), Some(4)]);
    }

    #[test]
    fn asks_only_for_what_is_shown_and_reports_problems() {
        let mut asked = 0;
        let counts = read(&[Count::Tasks], |r| {
            asked += 1;
            server(r)
        });
        assert_eq!((asked, counts.unwrap().get(Count::PullRequests)), (1, None));
        assert_eq!(read(&[Count::Tasks], |_| Err(Problem::KeyRefused)), Err(Problem::KeyRefused));
        for broken in ["<html>", r#"{"error":{"message":"no"}}"#, r#"{"result":{"content":[{"text":"boh"}]}}"#] {
            assert!(matches!(read(&[Count::Tasks], |_| Ok(broken.into())), Err(Problem::Unreachable(_))), "{broken}");
        }
    }

    #[test]
    fn the_address_is_tidied_and_must_be_encrypted() {
        assert_eq!(base_url(" orbital.esempio.it/ "), Ok("https://orbital.esempio.it".into()));
        assert_eq!(base_url("https://orbital.esempio.it/api/mcp"), Ok("https://orbital.esempio.it".into()));
        assert_eq!(base_url("http://localhost:8082"), Ok("http://localhost:8082".into()));
        for bad in ["", "http://orbital.esempio.it", "http://localhost.esempio.it", "ftp://x", "https://", "due parole", "http://localhost:1@esempio.it"] {
            assert!(base_url(bad).is_err(), "{bad}");
        }
    }
}
