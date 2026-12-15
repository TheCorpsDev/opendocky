// Prova l'app vera, compilata: la avvia senza dispositivo e con dati usa e getta, poi la guida dalla
// porta di debug di WebView2. Solo Windows. Non preme mai un tasto: nessuna azione viene eseguita.
//
// node app/e2e/smoke.mjs [percorso di opendocky-app.exe]
// Si lancia a mano, da un terminale non di amministratore: non fa parte dei controlli su GitHub.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const exe = resolve(process.argv[2] ?? join(import.meta.dirname, "../../target/release/opendocky-app.exe"));
assert.ok(existsSync(exe), `non trovo ${exe}: compila prima l'app (npx tauri build)`);
const folder = mkdtempSync(join(tmpdir(), "opendocky-prova-"));
const data = join(folder, "dati");
const PORT = 9333;
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Riprova finché `look` non restituisce qualcosa di vero. */
async function until(what, look, seconds = 30) {
  for (let i = 0; i < seconds * 5; i++) {
    const found = await look().catch(() => null);
    if (found) return found;
    await sleep(200);
  }
  throw new Error(`dopo ${seconds} secondi ancora niente: ${what}`);
}

async function withApp(job) {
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
    await job({ run, invoke, screen, command, see, click, shown });
    assert.deepEqual(errors, [], "errori nella finestra");
    socket.close();
  } finally {
    execFileSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
    await sleep(1500);
  }
}

const step = (text) => console.log(`ok  ${text}`);
const key = { kind: "key", index: 0 };
let exported;

try {
  await withApp(async ({ invoke, screen, command, see, click, shown, run }) => {
    let now = await screen();
    assert.deepEqual([now.keys.length, now.buttons.length, now.knobs.length], [6, 3, 3]);
    assert.ok(now.keys[0].image.startsWith("data:image/png;base64,"), "i tasti sono disegnati");
    await shown("OpenDocky");
    step("parte, crea i profili di esempio e disegna il dispositivo");

    const before = now.keys[0].title;
    await command({ type: "edit", at: now.location, target: key, change: { field: "title", value: "Prova CI" } });
    await see("il titolo nuovo", (s) => s.keys[0].title === "Prova CI");
    await command({ type: "undo" });
    await see("il titolo di prima", (s) => s.keys[0].title === before);
    await command({ type: "redo" });
    await see("di nuovo il titolo nuovo", (s) => s.keys[0].title === "Prova CI");
    step("modifica un tasto, annulla e ripristina");

    const pages = now.pages;
    await command({ type: "add_page", profile: now.profile });
    await see("una pagina in più", (s) => s.pages === pages + 1);
    await command({ type: "remove_page", profile: now.profile, page: pages });
    await see("le pagine di prima", (s) => s.pages === pages);
    await command({ type: "goto", profile: now.profile, page: 0, folders: ["dev"] });
    await see("la cartella aperta", (s) => s.folders.length === 1);
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("la pagina", (s) => s.folders.length === 0);
    step("pagine e cartelle");

    // il catalogo sta a destra; cliccando un tasto si apre il suo menu, con le righe dei gesti
    await shown("Flusso di azioni");
    // con «Modifica» spenta (com'è all'avvio) un clic sul tasto lo preme davvero: si accende prima
    await click("header .btn.edit");
    await click(".ctl.key");
    await until("il menu del tasto", () => run("document.querySelector('.pop .slots') !== null"));
    await click("button[aria-label=Dispositivo]");
    await click(".menu-view .pick", "Aggiornamenti");
    await shown("Controlla da solo");
    await click(".menu-view .pick", "Backup");
    await shown("Esporta tutti i profili");
    await click(".menu-view .pick", "Informazioni");
    await shown("AKP03E rev. 2");
    await click("button[aria-label=Plugin]");
    await shown("Aggiungono azioni al catalogo");
    await click("button[aria-label=Configura]");
    step("le viste si aprono senza errori");

    // la colonna delle azioni si riduce a una maniglia e si riapre; lo stato resta nelle impostazioni
    await click(".side-toggle");
    await until("la maniglia", () => run("document.querySelector('.side-handle') !== null"));
    await see("la colonna ridotta salvata", (s) => s.actions_open === false);
    await click(".side-handle");
    await until("la colonna aperta", () => run("document.querySelector('.side-handle') === null"));
    await see("la colonna aperta salvata", (s) => s.actions_open === true);
    await click(".side-toggle");
    await see("di nuovo ridotta", (s) => s.actions_open === false);
    step("colonna delle azioni ridotta e ricordata");

    // sfondo a tinta unita: il colore si salva e i tasti liberi lo prendono
    await command({ type: "set_wall", at: now.location, wall: "color:#1E5BD8" });
    await see("lo sfondo a tinta unita", (s) => s.wall === "color:#1E5BD8");
    // un colore scritto male non cambia lo sfondo
    await command({ type: "set_wall", at: now.location, wall: "color:blu" });
    await sleep(500);
    assert.equal((await screen()).wall, "color:#1E5BD8");
    await command({ type: "set_wall", at: now.location, wall: null });
    await see("senza sfondo", (s) => s.wall === null);
    step("sfondo a tinta unita");

    const sealed = await invoke("seal_secret", { plain: "segreto-di-prova" });
    assert.ok(sealed && !sealed.includes("segreto-di-prova"), "la password è cifrata");
    now = await screen();
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 1 }, change: { field: "action", value: { trigger: "tap", action: { type: "password", secret: sealed, enter: false } } } });
    await see("il tasto con la password", (s) => s.keys[1].press.type === "password");
    assert.equal(await invoke("export_secrets", { ids: [] }), 1);
    exported = join(folder, "copia.json");
    await invoke("export_profiles", { path: exported, ids: [], password: null });
    const copy = readFileSync(exported, "utf8");
    assert.ok(copy.includes("Prova CI") && !copy.includes(sealed) && !copy.includes("segreto-di-prova"), "la copia senza password non la contiene");
    await invoke("export_profiles", { path: exported, ids: [], password: "chiave della copia" });
    assert.ok(!readFileSync(exported, "utf8").includes("segreto-di-prova"), "la copia protetta è cifrata");
    assert.equal(await invoke("bundle_locked", { path: exported }), true);
    await assert.rejects(invoke("preview_profiles", { path: exported, password: "sbagliata" }));
    assert.ok((await invoke("preview_profiles", { path: exported, password: "chiave della copia" })).profiles.length > 0);
    step("password cifrata con Windows, esportazione e rilettura");

    await command({ type: "set_check_updates", on: false });
    await see("il controllo spento", (s) => s.check_updates === false);
    await command({ type: "brightness", value: 35 });
    await see("la luminosità", (s) => s.brightness === 35);
    assert.ok(await run("document.querySelector('.app') !== null"));
    await sleep(1500);
  });

  await withApp(async ({ screen }) => {
    const now = await screen();
    assert.deepEqual([now.keys[0].title, now.keys[1].press.type, now.brightness, now.check_updates], ["Prova CI", "password", 35, false]);
    assert.equal(now.actions_open, false, "la colonna ridotta si ricorda");
    step("chiusa e riaperta, ritrova tutto");
  });

  assert.ok(!readFileSync(join(data, "opendocky.log"), "utf8").includes("ERRORE"), "errori nel registro");
  step("nessun errore nel registro");
} finally {
  rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
}
