// Prova l'app vera, compilata: la avvia senza dispositivo e con dati usa e getta, poi la guida dalla
// porta di debug di WebView2. Solo Windows. Preme solo i tasti che non toccano il PC (un timer).
//
// node app/e2e/smoke.mjs [percorso di opendocky-app.exe]
// Si lancia a mano, da un terminale non di amministratore: non fa parte dei controlli su GitHub.
import assert from "node:assert/strict";
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createServer } from "node:http";
import { data, folder, sleep, until, withApp } from "./harness.mjs";

const step = (text) => console.log(`ok  ${text}`);
const key = { kind: "key", index: 0 };
let exported;

// un finto server locale: /su risponde, /giu dà errore, /invia prende la richiesta di un tasto
const requests = [];
const fake = createServer((request, answer) => {
  let body = "";
  request.on("data", (chunk) => (body += chunk));
  request.on("end", () => {
    requests.push({ url: request.url, method: request.method, auth: request.headers.authorization ?? "", body });
    answer.writeHead(request.url === "/giu" ? 503 : 200).end();
  });
});
await new Promise((done) => fake.listen(0, "127.0.0.1", done));
const { port } = fake.address();

try {
  await withApp(async ({ invoke, screen, command, see, click, shown, run, call }) => {
    let now = await screen();
    assert.deepEqual([now.keys.length, now.buttons.length, now.knobs.length], [6, 3, 3]);
    assert.ok(now.keys[0].image.startsWith("data:image/png;base64,"), "i tasti sono disegnati");
    await shown("OpenDocky");
    step("parte, crea i profili di esempio e disegna il dispositivo");

    // la prova è in italiano anche su un Windows in un'altra lingua
    await command({ type: "set_language", language: "it" });
    await see("l'italiano", (s) => s.lang === "it");

    // al primo avvio c'è la guida: si percorre tutta (illumina i pezzi giusti) e a fine corsa non torna
    assert.equal(now.tour_seen, false, "la guida non è ancora stata vista");
    await shown("Benvenuto in OpenDocky");
    await click(".tour .btn.primary", "Avanti");
    await until("il riflettore sui tasti", () => run("document.querySelector('.tour-hole') !== null"));
    await click(".tour .btn.primary", "Avanti");
    await shown("Qui ci sono le azioni");
    await until("la colonna aperta dalla guida", () => run("document.querySelector('.side-handle') === null"));
    await click(".tour .btn.primary", "Avanti");
    await shown("Modifica");
    await click(".tour .btn.primary", "Avanti");
    await click(".tour .btn.primary", "Avanti");
    await click(".tour .btn.primary", "Avanti");
    await shown("Rivedi la guida");
    await click(".tour .btn.primary", "Fine");
    await until("la guida chiusa", () => run("document.querySelector('.tour') === null"));
    await see("la guida segnata come vista", (s) => s.tour_seen === true);
    await until("la colonna di nuovo ridotta", () => run("document.querySelector('.side-handle') !== null"));
    step("la guida al primo avvio si percorre e non torna");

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
    await command({ type: "goto", profile: now.profile, page: 0, folders: [{ id: "dev", page: 0 }] });
    await see("la cartella aperta", (s) => s.folders.length === 1);
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("la pagina", (s) => s.folders.length === 0);
    step("pagine e cartelle");

    // il catalogo sta a destra; cliccando un tasto si apre il suo menu, con le righe dei gesti
    await click(".side-handle");
    await shown("Flusso di azioni");
    // con «Modifica» spenta (com'è all'avvio) un clic sul tasto lo preme davvero: si accende prima
    await click(".path .btn.edit");
    await until("la scritta di Modifica", () => run("document.querySelector('.edit-flag') !== null"));
    assert.ok(await run("document.querySelector('.path .anchor [aria-label=Profili]') !== null"), "il profilo si sceglie in cima al palco");
    const pencil = () => run("Math.round(document.querySelector('.path .btn.edit').getBoundingClientRect().right)");
    await sleep(900); // la colonna appena aperta finisce di muoversi
    const where = await pencil();
    await click(".ctl.key");
    await until("il menu del tasto", () => run("document.querySelector('.pop .slots') !== null"));
    await sleep(900); // il dispositivo si sposta per far posto al menu
    assert.equal(await pencil(), where, "la matita resta in alto a destra");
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
    // premendo la notifica di una versione nuova si arriva agli aggiornamenti; poi Dispositivo riparte dall'inizio
    await invoke("plugin:event|emit", { event: "show-updates" });
    await shown("Controlla da solo");
    await click("button[aria-label=Configura]");
    await click("button[data-view=device]");
    await shown("Vale per tutti e 6 i display");
    await click("button[aria-label=Configura]");
    step("le viste si aprono senza errori");

    // in inglese cambiano la finestra, il registro e le descrizioni; poi si torna all'italiano
    await click("button[data-view=device]");
    await click(".menu-view .pick", "Lingua");
    await click(".menu-view .seg button", "English");
    await see("l'inglese", (s) => s.lang === "en" && s.language === "en");
    await shown("The language of the window");
    await click(".menu-view .pick", "Information");
    await shown("Replay the guide");
    await click("button[data-view=plugins]");
    await shown("They add actions to the catalogue");
    await click("button[data-view=configure]");
    await until("il catalogo in inglese", () => run("document.querySelector('section.cat[aria-label=Navigation]') !== null || document.querySelector('.side-handle') !== null"));
    await click("button[data-view=device]");
    await click(".menu-view .pick", "Language");
    await click(".menu-view .seg button", "Italiano");
    await see("di nuovo l'italiano", (s) => s.lang === "it");
    await click("button[data-view=configure]");
    step("passa all'inglese e torna all'italiano");

    // la colonna delle azioni si riapre e si riduce di nuovo
    await click(".side-toggle");
    await until("la maniglia", () => run("document.querySelector('.side-handle') !== null"));
    await click(".side-handle");
    await until("la colonna aperta", () => run("document.querySelector('.side-handle') === null"));
    step("colonna delle azioni aperta e ridotta");

    // trascinando una scheda, la sua copia segue il puntatore; rilasciata nel vuoto non cambia niente
    await sleep(600);
    const card = await run("(() => { const r = document.querySelector('aside .item').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()");
    const mouse = (type, x, y) => call("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1 });
    await mouse("mousePressed", card.x, card.y);
    await mouse("mouseMoved", card.x - 120, card.y + 60);
    await mouse("mouseMoved", card.x - 200, card.y + 90);
    const floating = await until("la copia della scheda", () => run("(() => { const g = document.querySelector('.item.ghost'); if (!g) return null; const r = g.getBoundingClientRect(); return { left: r.left, top: r.top }; })()"));
    assert.ok(Math.abs(floating.left - (card.x - 200)) < 150 && Math.abs(floating.top - (card.y + 90)) < 100, `la copia è lontana dal puntatore: ${JSON.stringify(floating)}`);
    await mouse("mouseReleased", card.x - 200, card.y + 90);
    step("la scheda trascinata segue il puntatore");

    // un tasto lasciato sopra una cartella ci entra: nella stessa pagina e portato da un'altra
    now = await screen();
    const dragging = (type, x, y) => call("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1 });
    const centre = (selector, [gx, gy] = [0.5, 0.5]) => run(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return { x: r.left + r.width * ${gx}, y: r.top + r.height * ${gy} }; })()`);
    // `grip`: il punto da cui si prende il tasto, che arriva con quel punto nello stesso posto della destinazione
    const carry = async (from, to, wait = 0, grip, thumb = pages) => {
      const rest = thumb === "fuori" ? "[data-leave]" : `[data-page-drop='${thumb}']`;
      let t = null;
      const a = await centre(from, grip);
      await dragging("mousePressed", a.x, a.y);
      await dragging("mouseMoved", a.x + 6, a.y + 6);
      if (wait) {
        // ferma su una miniatura: si apre quella pagina e il tasto la segue
        t = await centre(rest);
        for (let i = 1; i <= 8; i++) await dragging("mouseMoved", a.x + ((t.x - a.x) * i) / 8, a.y + ((t.y - a.y) * i) / 8);
        await sleep(wait);
        await until("la pagina nuova", () => run("document.querySelector('.carried') !== null"));
      }
      const b = await centre(to, grip);
      const from2 = t ?? a;
      for (let i = 1; i <= 10; i++) await dragging("mouseMoved", from2.x + ((b.x - from2.x) * i) / 10, from2.y + ((b.y - from2.y) * i) / 10);
      return { b, release: () => dragging("mouseReleased", b.x, b.y) };
    };
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 1 }, change: { field: "title", value: "Da mettere" } });
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 1 }, change: { field: "action", value: { trigger: "tap", action: { type: "mute" } } } });
    await command({ type: "new_folder", at: now.location, target: { kind: "key", index: 5 }, trigger: "tap" });
    await see("la cartella nuova", (s) => !!s.keys[5].folder && s.keys[1].title === "Da mettere");
    const newFolder = (await screen()).keys[5].folder;
    const held = await carry("[data-control='key:1']", "[data-control='key:5']");
    await until("la cartella che si accende", () => run("document.querySelector(\"[data-control='key:5']\").hasAttribute('data-into')"));
    await held.release();
    await see("il tasto uscito dalla pagina", (s) => s.keys[1].title !== "Da mettere" && s.keys[1].press.type === "none");
    await command({ type: "goto", profile: now.profile, page: 0, folders: [{ id: newFolder, page: 0 }] });
    await see("il tasto dentro la cartella", (s) => s.keys.some((k) => k.title === "Da mettere"));
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("la pagina", (s) => s.folders.length === 0);
    await command({ type: "undo" });
    await see("il tasto di nuovo in pagina", (s) => s.keys[1].title === "Da mettere");
    step("un tasto lasciato su una cartella ci entra");

    // preso da un angolo conta dov'è il tasto, non solo il mouse; e la cartella non deve scappare
    const still = await centre("[data-control='key:5']");
    for (const grip of [[0.05, 0.05], [0.95, 0.05], [0.05, 0.95], [0.95, 0.95]]) {
      const corner = await carry("[data-control='key:1']", "[data-control='key:5']", 0, grip);
      await until(`la cartella accesa prendendo il tasto in ${grip}`, () => run("document.querySelector(\"[data-control='key:5']\").dataset.into === 'yes'"));
      const now = await centre("[data-control='key:5']");
      assert.ok(Math.hypot(now.x - still.x, now.y - still.y) < 2, "la cartella si è spostata");
      await corner.release();
      await see("il tasto uscito dalla pagina", (s) => s.keys[1].press.type === "none");
      await command({ type: "undo" });
      await see("il tasto di nuovo in pagina", (s) => s.keys[1].title === "Da mettere");
      await sleep(350);
    }
    step("ci entra anche preso da un angolo, e la cartella resta ferma");

    // due trascinamenti di fila: il secondo parte subito, mentre il primo si sta ancora adagiando
    const lay = { type: "page_goto", page: 1 };
    for (const [index, title] of [[3, "Primo"], [4, "Secondo"]]) {
      await command({ type: "edit", at: now.location, target: { kind: "key", index }, change: { field: "title", value: title } });
      await command({ type: "edit", at: now.location, target: { kind: "key", index }, change: { field: "action", value: { trigger: "tap", action: lay } } });
    }
    await see("i due tasti", (s) => s.keys[3].title === "Primo" && s.keys[4].title === "Secondo");
    await (await carry("[data-control='key:3']", "[data-control='key:5']")).release();
    await (await carry("[data-control='key:4']", "[data-control='key:5']")).release();
    await see("tutti e due nella cartella", (s) => s.keys[3].title === "" && s.keys[4].title === "");
    await command({ type: "undo" });
    await command({ type: "undo" });
    await see("tutti e due di nuovo in pagina", (s) => s.keys[3].title === "Primo" && s.keys[4].title === "Secondo");
    await sleep(350);
    step("due trascinamenti uno dietro l'altro");

    // annullato con Esc e lasciato su sé stesso, con «Modifica» spenta il tasto non si deve premere
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 3 }, change: { field: "action", value: { trigger: "tap", action: { type: "page_goto", page: 2 } } } });
    await see("il tasto che porta alla seconda pagina", (s) => s.keys[3].press.page === 2);
    await click(".path .btn.edit");
    await until("Modifica spenta", () => run("document.querySelector('.edit-flag') === null"));
    const spot = await centre("[data-control='key:3']");
    await dragging("mousePressed", spot.x, spot.y);
    await dragging("mouseMoved", spot.x + 12, spot.y + 12);
    await until("il tasto sollevato", () => run("document.querySelector(\"[data-control='key:3']\").dataset.lifted === 'held'"));
    for (const type of ["keyDown", "keyUp"]) await call("Input.dispatchKeyEvent", { type, key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    await sleep(350);
    await dragging("mouseReleased", spot.x, spot.y);
    await sleep(500);
    assert.equal((await screen()).page, 0, "annullando con Esc il tasto è stato premuto");
    await click(".path .btn.edit");
    await until("Modifica accesa", () => run("document.querySelector('.edit-flag') !== null"));
    step("annullare con Esc non preme il tasto");

    // il menu si apre col clic, senza aspettare; il doppio clic vale anche se intanto il tasto si è spostato
    const tap = async ({ x, y }) => (await dragging("mousePressed", x, y), await dragging("mouseReleased", x, y));
    const fourth = await centre("[data-control='key:4']");
    await tap(fourth);
    await sleep(300);
    assert.equal(await run("Number(getComputedStyle(document.querySelector('.pop')).opacity)"), 1, "il menu ci mette troppo ad aprirsi");
    await run("(document.querySelector('.pop').dataset.same = '', 0)");
    await tap(await centre("[data-control='key:3']"));
    await until("il menu dell'altro tasto", () => run("document.querySelector('.pop h3').textContent === 'Tasto 4'"));
    assert.ok(await run("'same' in document.querySelector('.pop').dataset"), "cambiando tasto il menu si chiude e si riapre");
    await click(".pop .editor-head .btn.ico");
    await sleep(400);
    const third = await centre("[data-control='key:3']");
    await tap(third);
    await sleep(150);
    assert.notEqual(await run(`document.elementFromPoint(${third.x}, ${third.y})?.closest("[data-control]")?.dataset.control ?? ""`), "key:3", "il tasto doveva essersi già spostato");
    await tap(third);
    await see("il doppio clic che esegue il tasto", (s) => s.page === 1);
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("la prima pagina", (s) => s.page === 0);
    await sleep(400);
    step("il menu si apre subito e il doppio clic esegue il tasto");

    // una cartella si scambia con un tasto trascinando lei
    await (await carry("[data-control='key:5']", "[data-control='key:4']")).release();
    await see("la cartella al posto del tasto", (s) => s.keys[4].folder === newFolder && s.keys[5].title === "Secondo");
    await command({ type: "undo" });
    await see("la cartella dov'era", (s) => s.keys[5].folder === newFolder);
    await sleep(350);

    // piena: il tasto entra lo stesso, in una pagina nuova, e prima di lasciarlo lo si sa
    for (let index = 0; index < 6; index++) await command({ type: "edit", at: { ...now.location, folder: { id: newFolder, page: 0 } }, target: { kind: "key", index }, change: { field: "title", value: `Dentro ${index}` } });
    await see("la cartella piena", (s) => s.keys[5].folder_room === "new_page");
    const hint = () => run("[...document.querySelectorAll('.key .hint')].filter((e) => e.getClientRects().length).map((e) => e.textContent).join()");
    assert.equal(await hint(), "", "l'avviso si vede solo trascinando");
    const extra = await carry("[data-control='key:1']", "[data-control='key:5']");
    await until("l'avviso della pagina nuova", async () => (await run("document.querySelector(\"[data-control='key:5']\").dataset.into")) === "yes" && (await hint()) === "In una pagina nuova");
    await extra.release();
    await see("il tasto entrato", (s) => s.keys[1].title === "" && s.keys[5].folder_room === "free");
    await command({ type: "goto", profile: now.profile, page: 0, folders: [{ id: newFolder, page: 1 }] });
    await see("la pagina nata per lui", (s) => s.folders[0]?.page === 1 && s.page_colors.length === 2 && s.keys[0].press.type === "page_previous" && s.keys[1].title === "Da mettere");
    await command({ type: "undo" });
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("un solo Ctrl+Z riporta tutto", (s) => s.folders.length === 0 && s.page === 0 && s.keys[1].title === "Da mettere" && s.keys[5].folder_room === "new_page");
    await sleep(500);
    assert.equal(await run("document.querySelectorAll('[data-lifted], [data-into]').length"), 0, "finito il trascinamento non resta niente di sollevato");
    step("la cartella si scambia trascinando lei, e piena prende una pagina nuova");

    // di una manopola si porta il centro, che deve passare sopra quella dove lo si lascia
    for (const [index, title] of [[0, "Grande"], [1, "Piccola"]]) await command({ type: "edit", at: now.location, target: { kind: "knob", index }, change: { field: "title", value: title } });
    await see("le due manopole", (s) => s.knobs[0].title === "Grande" && s.knobs[1].title === "Piccola");
    const knob = await carry("[data-control='knob:0'] .grip", "[data-control='knob:1'] .grip");
    const over = await centre("[data-control='knob:0'] .grip");
    assert.equal(await run(`document.elementFromPoint(${over.x}, ${over.y}).closest("[data-control]").dataset.control`), "knob:0", "il centro trasportato finisce sotto l'altra manopola");
    await knob.release();
    await see("le manopole scambiate", (s) => s.knobs[0].title === "Piccola" && s.knobs[1].title === "Grande");
    await sleep(400);
    step("due manopole si scambiano trascinando il centro");

    // con «Modifica» accesa girarla ne apre il menu: ogni scatto deve valere per lei, anche se il dispositivo si sposta
    for (const [index, type] of [[1, "brightness"], [2, "none"]]) await command({ type: "edit", at: now.location, target: { kind: "knob", index }, change: { field: "rotate", value: { type } } });
    await command({ type: "brightness", value: 40 });
    await see("la manopola della luminosità", (s) => s.brightness === 40 && s.knobs[1].rotate.type === "brightness" && s.knobs[2].rotate.type === "none");
    const small1 = await centre("[data-control='knob:1']");
    const notch = async () => (await call("Input.dispatchMouseEvent", { type: "mouseWheel", x: small1.x, y: small1.y, deltaX: 0, deltaY: -100 }), await sleep(110));
    const each = (await screen()).knobs[1].step ?? 2;
    await dragging("mouseMoved", small1.x, small1.y);
    for (let i = 0; i < 5; i++) await notch();
    await until("il menu della manopola", () => run("!!document.querySelector('.pop')"));
    await sleep(400);
    for (let i = 0; i < 3; i++) await notch();
    await see("otto scatti di luminosità", (s) => s.brightness === 40 + 8 * each);
    await click(".pop .editor-head .btn.ico");
    await sleep(400);
    step("girando una manopola nessuno scatto va perso o su un'altra");

    // con menu e colonna aperti, lasciando il tasto il dispositivo cresce: il tasto deve arrivare al suo posto, non scattarci
    const narrow = await run("!!document.querySelector('.side-handle')");
    if (narrow) await click(".side-handle");
    await sleep(500);
    await click("[data-control='key:3']");
    await until("il menu del tasto", () => run("!!document.querySelector('.pop')"));
    await sleep(700);
    const small = await run("document.querySelector('main .device').clientWidth");
    const inside = (selector) => `(() => { const d = document.querySelector("main .device").getBoundingClientRect(), r = document.querySelector("${selector}")?.getBoundingClientRect(); return r && [(r.left + r.width / 2 - d.left) / d.width, (r.top + r.height / 2 - d.top) / d.width]; })()`;
    const dropped = await carry("[data-control='key:3']", "[data-control='key:4']");
    await run(`window.__last = null; (function look() { const now = ${inside("main .device [data-lifted='landing']")}; if (now) window.__last = now; window.__look = requestAnimationFrame(look); })()`);
    await dropped.release();
    await see("i tasti scambiati", (s) => s.keys[3].title === "Secondo" && s.keys[4].title === "Primo");
    await sleep(700);
    const [last, end, big] = await run(`(cancelAnimationFrame(window.__look), [window.__last, ${inside("[data-control='key:4']")}, document.querySelector("main .device").clientWidth])`);
    assert.ok(big > small * 1.2, `il dispositivo doveva crescere (${small} -> ${big})`);
    assert.ok(Math.hypot(last[0] - end[0], last[1] - end[1]) * big < 4, "il tasto scatta al suo posto alla fine");
    await command({ type: "undo" });
    await see("i tasti dov'erano", (s) => s.keys[3].title === "Primo" && s.keys[4].title === "Secondo");
    if (narrow) await click(".side-toggle");
    await sleep(400);
    step("un tasto si adagia al suo posto anche se il dispositivo cambia grandezza");

    // lo stesso portando il tasto su un'altra pagina, dove c'è la cartella
    await command({ type: "add_page", profile: now.profile });
    await see("una pagina in più", (s) => s.pages === pages + 1);
    await command({ type: "new_folder", at: { ...now.location, page: pages }, target: { kind: "key", index: 3 }, trigger: "tap" });
    // aggiungere una pagina la apre: si torna alla prima, da dove si porta il tasto
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("la prima pagina", (s) => s.page === 0 && s.keys[1].title === "Da mettere");
    await sleep(300);
    const carrying = await carry("[data-control='key:1']", "[data-control='key:3']", 1000);
    await until("la cartella dell'altra pagina che si accende", () => run("document.querySelector(\"[data-control='key:3']\")?.dataset.over === 'yes'"));
    await carrying.release();
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("il tasto uscito dalla prima pagina", (s) => s.page === 0 && s.keys[1].press.type === "none");
    await command({ type: "remove_page", profile: now.profile, page: pages });
    await sleep(300);
    step("un tasto portato su un'altra pagina entra nella sua cartella");

    // dentro una cartella le miniature sono le sue pagine; la prima è quella piena di prima
    const inFolder = (page) => (s) => s.folders.length === 1 && s.folders[0].id === newFolder && s.folders[0].page === page;
    const openFolder = async (page) => {
      await command({ type: "goto", profile: now.profile, page: 0, folders: [{ id: newFolder, page }] });
      await see(`la pagina ${page + 1} della cartella`, inFolder(page));
      await sleep(400);
    };
    const thumbs = () => run("[...document.querySelectorAll('.pages .page .thumb')].map((e) => e.getAttribute('aria-current') ?? '')");
    await openFolder(0);
    assert.deepEqual(await thumbs(), ["page"], "una pagina sola");
    await click(".pages .thumb.add");
    await see("la seconda pagina, con «Pagina precedente»", (s) => inFolder(1)(s) && s.pages === pages && s.keys[0].press.type === "page_previous" && s.keys.slice(1).every((k) => k.press.type === "none"));
    assert.deepEqual(await thumbs(), ["", "page"]);
    assert.ok(await run("document.querySelector('.pages .leave') !== null"), "si può ancora uscire dalla cartella");

    // un tasto si lascia sulla miniatura, o ci si ferma sopra per scegliere il posto
    await click(".pages [data-page-drop='0']");
    await see("la prima pagina della cartella", (s) => inFolder(0)(s) && s.keys[1].title === "Dentro 1");
    await sleep(400);
    await (await carry("[data-control='key:1']", "[data-page-drop='1']")).release();
    await see("il tasto uscito dalla prima pagina", (s) => inFolder(0)(s) && s.keys[1].title === "");
    await sleep(400);
    await (await carry("[data-control='key:2']", "[data-control='key:4']", 1000, undefined, 1)).release();
    await see("i due tasti nella seconda", (s) => inFolder(1)(s) && s.keys[0].press.type === "page_previous" && s.keys[1].title === "Dentro 1" && s.keys[4].title === "Dentro 2");
    await sleep(400);

    // «Pagina successiva» gira le pagine della cartella, in cerchio, e così «Pagina precedente»
    now = await screen();
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 5 }, change: { field: "action", value: { trigger: "tap", action: { type: "page_next" } } } });
    await see("il tasto che gira pagina", (s) => s.keys[5].press.type === "page_next");
    await command({ type: "press", target: { kind: "key", index: 5 } });
    await see("di nuovo la prima", (s) => inFolder(0)(s) && s.keys[0].title === "Dentro 0");
    await openFolder(1);
    await command({ type: "press", target: { kind: "key", index: 0 } });
    await see("«Pagina precedente» riporta alla prima", (s) => inFolder(0)(s) && s.keys[0].title === "Dentro 0");
    await sleep(400);

    // si riordinano trascinandole, si eliminano con la × e Ctrl+Z le riporta
    await (await carry("[data-page-drop='0']", "[data-page-drop='1']")).release();
    await see("la prima spostata in fondo, ancora in vista", (s) => inFolder(1)(s) && s.keys[0].title === "Dentro 0");
    await sleep(400);
    await click(".pages .page:has([data-page-drop='0']) .del");
    await see("una pagina sola", (s) => inFolder(0)(s) && s.page_colors.length === 1 && s.keys[0].title === "Dentro 0");
    await command({ type: "undo" });
    await see("la pagina tornata", (s) => inFolder(0)(s) && s.page_colors.length === 2 && s.keys[4].title === "Dentro 2");
    // «Indietro» esce dalla cartella, da qualsiasi pagina
    await openFolder(1);
    await command({ type: "press", target: { kind: "key", index: 0 } });
    await see("fuori dalla cartella", (s) => s.folders.length === 0 && s.page === 0 && s.page_colors.length === s.pages);
    await command({ type: "remove_page", profile: now.profile, folder: newFolder, page: 0 });
    await sleep(300);
    now = await screen();
    step("le cartelle hanno le loro pagine");

    // un tasto esce dalla cartella: lasciato su «Esci dalla cartella» va nel primo posto libero della pagina
    const free = now.keys.findIndex((k) => k.press.type === "none" && !k.title && !k.folder);
    const title = (index, text) => (s) => s.keys[index].title === text;
    const outside = (index, text) => (s) => s.folders.length === 0 && s.page === 0 && title(index, text)(s);
    assert.ok(free >= 0, "serve un posto libero in pagina");
    await openFolder(0);
    assert.ok(title(3, "Dentro 3")(await screen()), "serve un tasto da portare fuori");
    const onLeave = await carry("[data-control='key:3']", "[data-leave]");
    await until("«Esci dalla cartella» che si accende", () => run("document.querySelector('[data-leave]').dataset.over === 'yes'"));
    await onLeave.release();
    await see("il tasto uscito, restando nella cartella", (s) => inFolder(0)(s) && title(3, "")(s));
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("il tasto in pagina", (s) => s.folders.length === 0 && s.keys.some((k) => k.title === "Dentro 3"));
    await command({ type: "undo" });
    await see("il tasto di nuovo nella cartella", (s) => inFolder(0)(s) && title(3, "Dentro 3")(s));
    await sleep(400);

    // fermandosi si esce col tasto in mano e si sceglie dove
    const chosen = await carry("[data-control='key:3']", `[data-control='key:${free}']`, 1000, undefined, "fuori");
    await see("la pagina, col tasto in mano", (s) => s.folders.length === 0 && s.page === 0);
    await chosen.release();
    await see("il tasto nel posto scelto", outside(free, "Dentro 3"));
    await command({ type: "undo" });
    await see("il posto di nuovo libero", outside(free, ""));
    await openFolder(0);
    assert.ok(title(3, "Dentro 3")(await screen()), "annullando torna nella cartella");

    // lasciato lì dov'è, senza spostarsi, va nel primo posto libero e non sulla miniatura comparsa sotto
    const here = await carry("[data-control='key:3']", "[data-control='key:3']", 1000, undefined, "fuori").then(async () => {
      await call("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
      await see("Esc riporta nella cartella", (s) => inFolder(0)(s) && title(3, "Dentro 3")(s));
      await dragging("mouseReleased", 5, 5);
      await sleep(400);
      const [a, b] = [await centre("[data-control='key:3']"), await centre("[data-leave]")];
      await dragging("mousePressed", a.x, a.y);
      for (let i = 1; i <= 8; i++) await dragging("mouseMoved", a.x + ((b.x - a.x) * i) / 8, a.y + ((b.y - a.y) * i) / 8);
      return b;
    });
    await see("uscito fermandosi", (s) => s.folders.length === 0);
    await sleep(900);
    await dragging("mouseMoved", here.x + 2, here.y + 1);
    await sleep(900);
    assert.equal((await screen()).page, 0, "la miniatura sotto il puntatore non si apre da sola");
    await dragging("mouseReleased", here.x + 2, here.y + 1);
    await see("il tasto nella pagina in cui si è usciti", (s) => s.folders.length === 0 && s.page === 0 && s.keys.some((k) => k.title === "Dentro 3"));
    await command({ type: "undo" });
    await openFolder(0);
    assert.ok(title(3, "Dentro 3")(await screen()));

    // «Indietro» non esce
    const back = await carry("[data-control='key:0']", "[data-leave]");
    await until("il rifiuto", () => run("document.querySelector('[data-leave]').dataset.over === 'full'"));
    await sleep(900);
    await back.release();
    await sleep(600);
    assert.ok(inFolder(0)(await screen()) && title(0, "Dentro 0")(await screen()), "«Indietro» resta nella cartella");
    assert.equal(await run("document.querySelectorAll('.carried, [data-lifted], [data-into], [data-over], [data-wait]').length"), 0, "finito il trascinamento non resta niente di acceso");
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("la pagina", (s) => s.folders.length === 0);
    now = await screen();
    step("un tasto esce dalla sua cartella");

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

    // Tapo con un account e una presa finti, su un indirizzo di questo computer: nessuna presa vera
    // riceve l'accesso, e il tasto non deve far cadere l'app
    const fake = await invoke("seal_secret", { plain: "password-finta" });
    await command({ type: "set_tapo", email: "prova@esempio.it", password: fake });
    await command({ type: "set_tapo_plugs", plugs: [{ id: "00-00-00-00-00-00", name: "Finta", model: "P115", ip: "127.0.0.1" }] });
    await see("Tapo collegato", (s) => s.tapo_connected && s.tapo_plugs.length === 1);
    now = await screen();
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 2 }, change: { field: "action", value: { trigger: "tap", action: { type: "tapo", op: "toggle", plug: "00-00-00-00-00-00", name: "Finta", watts: true } } } });
    await see("il tasto della presa", (s) => s.keys[2].press.type === "tapo");
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 2 }, change: { field: "icon", value: "tapo-coffee" } });
    await see("il disegno della macchina del caffè", (s) => s.keys[2].icon === "tapo-coffee");
    assert.ok((await invoke("icon_list")).some(([name]) => name === "tapo-coffee"), "il disegno arriva alla finestra");
    await sleep(8000);
    await command({ type: "set_tapo", email: "", password: null });
    await see("Tapo scollegato", (s) => !s.tapo_connected && !s.tapo_plugs.length);
    step("un tasto Tapo con una presa che non c'è");

    // un timer: va avanti da solo, si ferma e si riprende; la pressione lunga che lo azzera è già al suo posto
    now = await screen();
    const timer = { kind: "key", index: 4 };
    const action = { type: "timer", op: "toggle", mode: "countdown", minutes: 2, pause: 5 };
    await command({ type: "edit", at: now.location, target: timer, change: { field: "action", value: { trigger: "tap", action } } });
    await see("il tasto del timer", (s) => s.keys[4].press.type === "timer");
    await see("la pressione lunga che lo azzera", (s) => s.keys[4].hold?.type === "timer" && s.keys[4].hold.op === "reset");
    const picture = async () => (await screen()).keys[4].image;
    const idle = await picture();
    await command({ type: "press", target: timer });
    await until("il tasto in corso", async () => (await picture()) !== idle);
    const running = await picture();
    await until("un secondo in meno", async () => (await picture()) !== running);
    await command({ type: "press", target: timer });
    await sleep(500);
    const paused = await picture();
    await sleep(2200);
    assert.equal(await picture(), paused, "in pausa non scorre");
    await command({ type: "press", target: timer });
    await until("di nuovo in corso", async () => (await picture()) !== paused);
    step("un timer parte, scorre, si ferma e riprende");

    // lo stato del PC e i tasti web, contro un finto server locale (mai un indirizzo vero)
    now = await screen();
    const look = async (index) => (await screen()).keys[index].image;
    const edit = (index, action) => command({ type: "edit", at: now.location, target: { kind: "key", index }, change: { field: "action", value: { trigger: "tap", action } } });
    const pcBefore = await look(5);
    await edit(5, { type: "pc_status", metric: "ram" });
    await see("il tasto dello stato del PC", (s) => s.keys[5].press.type === "pc_status");
    await until("la prima lettura sul tasto", async () => (await look(5)) !== pcBefore);
    // l'indirizzo appena messo dalla scheda ("https://") non si rifiuta: il tasto resta e dice cosa manca
    await edit(2, { type: "server_status", url: "https://" });
    await see("il tasto di stato ancora senza indirizzo", (s) => s.keys[2].press.type === "server_status");
    await edit(2, { type: "web_request", method: "get", url: "https://" });
    await see("la richiesta web ancora senza indirizzo", (s) => s.keys[2].press.type === "web_request");
    const secret = await invoke("seal_secret", { plain: "Bearer chiave-di-prova" });
    await edit(3, { type: "server_status", url: `http://127.0.0.1:${port}/su`, auth: secret });
    await until("la richiesta di controllo arrivata al server", async () => requests.some((r) => r.url === "/su"));
    await sleep(1500);
    const online = await look(3);
    await edit(3, { type: "server_status", url: `http://127.0.0.1:${port}/giu`, auth: "" });
    await until("il controllo dell'indirizzo che dà errore", async () => requests.some((r) => r.url === "/giu"));
    await sleep(1500);
    assert.notEqual(await look(3), online, "in linea e fuori linea si vedono diversi");
    assert.ok(requests.some((r) => r.url === "/su" && r.auth === "Bearer chiave-di-prova"), "l'intestazione arriva solo all'indirizzo del tasto");
    // scrivendo un altro indirizzo, quello a metà non si salva: verrebbe contattato, e con la chiave del tasto
    await edit(3, { type: "server_status", url: `http://127.0.0.1:${port}/su`, auth: secret });
    if (!(await run("document.querySelector('.edit-flag') !== null"))) await click(".path .btn.edit");
    await until("la scritta di Modifica", () => run("document.querySelector('.edit-flag') !== null"));
    await click("[data-control='key:3']");
    await until("il menu del tasto di stato", () => run("document.querySelector('.pop .slots') !== null"));
    const address = "document.querySelector(\".pop .settings input[placeholder='https://esempio.it']\")";
    if (!(await run(`${address} !== null`))) await click(".pop [data-slot='tap'] .slot-pick");
    await until("il campo dell'indirizzo", () => run(`${address} !== null`));
    const write = (text) => run(`(() => { const field = ${address}; field.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(field, ${JSON.stringify(text)}); field.dispatchEvent(new Event("input", { bubbles: true })); })()`);
    await write(`http://127.0.0.1:${port}/a-meta`);
    await sleep(1200);
    assert.ok(!requests.some((r) => r.url === "/a-meta"), "un indirizzo a metà è stato contattato");
    await write(`http://127.0.0.1:${port}/intero`);
    await run(`${address}.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))`);
    await until("l'indirizzo finito, controllato", async () => requests.some((r) => r.url === "/intero"));
    assert.ok(!requests.some((r) => r.url === "/a-meta"), "un indirizzo a metà è stato contattato");
    await edit(3, { type: "server_status", url: `http://127.0.0.1:${port}/giu`, auth: "" });
    await edit(4, { type: "web_request", method: "post", url: `http://127.0.0.1:${port}/invia`, body: "{\"acceso\":true}", auth: "" });
    await command({ type: "press", target: { kind: "key", index: 4 } });
    await until("la richiesta arrivata al server", async () => requests.some((r) => r.url === "/invia" && r.method === "POST" && r.body === "{\"acceso\":true}"));
    step("stato del PC, indirizzo in linea e fuori linea, richiesta web");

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

  const visible = (invoke) => invoke("plugin:window|is_visible", { label: "main" });
  await withApp(async ({ invoke, screen }) => {
    const now = await screen();
    assert.deepEqual([now.keys[0].title, now.keys[1].press.type, now.brightness, now.check_updates], ["Prova CI", "password", 35, false]);
    step("chiusa e riaperta, ritrova tutto");
    assert.equal(await visible(invoke), false, "avviata con Windows deve restare nascosta");
  });

  // come la lascia l'installer: versione nuova, con le stesse opzioni di prima
  writeFileSync(join(data, "version.txt"), "1.0.0");
  await withApp(({ invoke }) => until("la finestra riaperta dopo l'aggiornamento", () => visible(invoke), 5));
  step("con Windows parte nascosta, dopo un aggiornamento riapre la finestra");

  assert.ok(!/ERRORE|ERROR:/.test(readFileSync(join(data, "opendocky.log"), "utf8")), "errori nel registro");
  step("nessun errore nel registro");
} finally {
  fake.close();
  rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
}
