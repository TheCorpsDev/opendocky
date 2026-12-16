// Il necessario per guidare l'app vera, compilata: la avvia senza dispositivo e con dati usa e getta,
// poi la comanda dalla porta di debug di WebView2. Solo Windows. Lo usano `smoke.mjs` e `screenshots.mjs`.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

export const exe = resolve(process.argv[2] ?? join(import.meta.dirname, "../../target/release/opendocky-app.exe"));
assert.ok(existsSync(exe), `non trovo ${exe}: compila prima l'app (npx tauri build)`);
export const folder = mkdtempSync(join(tmpdir(), "opendocky-prova-"));
export const data = join(folder, "dati");
const PORT = 9333;
export const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Riprova finché `look` non restituisce qualcosa di vero. */
export async function until(what, look, seconds = 30) {
  for (let i = 0; i < seconds * 5; i++) {
    const found = await look().catch(() => null);
    if (found) return found;
    await sleep(200);
  }
  throw new Error(`dopo ${seconds} secondi ancora niente: ${what}`);
}

export async function withApp(job) {
  const child = spawn(exe, ["--senza-dispositivo", "--dati", data, "--ridotto"], {
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`, WEBVIEW2_USER_DATA_FOLDER: join(folder, "webview") },
  });
  try {
    const page = await until("la finestra", async () => (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).find((t) => t.type === "page"), 90).catch((problem) => {
      // per capire dal registro di GitHub se l'app si è chiusa o se è solo la porta a mancare
      const log = join(data, "opendocky.log");
      console.error(`app chiusa con codice ${child.exitCode}; registro:\n${existsSync(log) ? readFileSync(log, "utf8") : "nessuno"}`);
      throw problem;
    });
    const socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((open, fail) => ((socket.onopen = open), (socket.onerror = fail)));
    const waiting = new Map();
    const errors = [];
    let id = 0;
    socket.onmessage = ({ data: text }) => {
      const message = JSON.parse(text);
      if (message.method === "Runtime.exceptionThrown") errors.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
      waiting.get(message.id)?.(message.result);
    };
    const call = (method, params = {}) => new Promise((done) => (waiting.set(++id, done), socket.send(JSON.stringify({ id, method, params }))));
    const run = async (expression) => {
      const { result, exceptionDetails } = await call("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      return result.value;
    };
    await call("Runtime.enable");
    const invoke = (name, args = {}) => run(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)}, ${JSON.stringify(args)})`);
    const screen = async () => (await invoke("snapshot")).screen;
    const command = (value) => invoke("command", { command: value });
    const see = (what, check) => until(what, async () => check(await screen()));
    const click = (selector, text = "") =>
      until(`un pulsante «${text || selector}»`, () => run(`(() => { const found = [...document.querySelectorAll(${JSON.stringify(selector)})].find(e => e.textContent.trim().startsWith(${JSON.stringify(text)})); found?.click(); return !!found; })()`));
    const shown = (text) => until(`a schermo «${text}»`, () => run(`document.body.innerText.toLowerCase().includes(${JSON.stringify(text.toLowerCase())})`));
    await until("la prima schermata", screen);
    await job({ run, invoke, screen, command, see, click, shown, call });
    assert.deepEqual(errors, [], "errori nella finestra");
    socket.close();
  } finally {
    execFileSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
    await sleep(1500);
  }
}

