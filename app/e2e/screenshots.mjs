// Rifà gli screenshot del README (docs/img) dall'app vera, compilata, con i profili di esempio e
// senza dispositivo. Solo Windows. Non preme mai un tasto del dispositivo.
//
// node app/e2e/screenshots.mjs <opendocky-app.exe> <cartella dove scrivere i png> [it|en]
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { rmSync } from "node:fs";
import { data, folder, sleep, until, withApp } from "./harness.mjs";

const out = resolve(process.argv[3] ?? "docs/img");
mkdirSync(out, { recursive: true });
const lang = process.argv[4] ?? "it";
const words = {
  it: { close: "Chiudi", look: "Aspetto", device: "Dispositivo", info: "Informazioni", meeting: "Riunione" },
  en: { close: "Close", look: "Appearance", device: "Device", info: "Information", meeting: "Meeting" },
}[lang];

/** I profili di esempio nascono nella lingua di Windows: su un PC in italiano i loro nomi si traducono qui,
 *  con le stesse parole che l'app usa su un PC in inglese. */
async function englishExamples() {
  await withApp(async () => sleep(500));
  const source = readFileSync(join(import.meta.dirname, "../../crates/core/src/example.rs"), "utf8");
  const table = new Map([...source.split("const ENGLISH")[1].split("];")[0].matchAll(/\("(.+?)", "(.+?)"\)/g)].map((m) => [m[1], m[2]]));
  for (const file of readdirSync(join(data, "profiles"))) {
    const path = join(data, "profiles", file);
    const text = readFileSync(path, "utf8").replace(/"(title|name)":(\s*)"([^"]+)"/g, (all, field, space, name) => (table.has(name) ? `"${field}":${space}"${table.get(name)}"` : all));
    writeFileSync(path, text);
  }
}

try {
  if (lang === "en") await englishExamples();
  await withApp(async ({ run, screen, command, see, call }) => {
    // 1280×820 a 1,25: png da 1600×1025, come quelli già nel README
    await call("Emulation.setDeviceMetricsOverride", { width: 1280, height: 820, deviceScaleFactor: 1.25, mobile: false });
    const shot = async (name) => {
      await sleep(900);
      const { data } = await call("Page.captureScreenshot", { format: "png" });
      writeFileSync(join(out, `${name}.png`), Buffer.from(data, "base64"));
      console.log(`ok  ${name}.png`);
    };
    const js = (code) => run(`(() => { ${code} })()`);
    const press = (selector, nth = 0) => js(`const e = document.querySelectorAll(${JSON.stringify(selector)})[${nth}]; e?.click(); return !!e;`);
    const text = (selector, words) => js(`const e = [...document.querySelectorAll(${JSON.stringify(selector)})].find(n => n.textContent.trim().startsWith(${JSON.stringify(words)})); e?.click(); return !!e;`);
    const there = (what, selector) => until(what, () => run(`document.querySelector(${JSON.stringify(selector)}) !== null`));
    const gone = (what, selector) => until(what, () => run(`document.querySelector(${JSON.stringify(selector)}) === null`));
    const closePopover = async () => {
      await js(`document.querySelector('.pop .x, .pop button[aria-label=${words.close}]')?.click();`);
      await sleep(300);
    };

    let now = await screen();
    await command({ type: "set_language", language: lang });
    await command({ type: "set_tour_seen", on: true });
    await gone("la guida chiusa", ".tour");
    await command({ type: "set_wall", at: now.location, wall: null });

    // «Prova senza dispositivo», nella scheda dello Store, sembrerebbe una versione di prova
    await js(`document.querySelector('[role=status].status').style.visibility = 'hidden';`);

    // le azioni: il catalogo aperto, fatto scorrere fino ai plugin
    await press(".side-handle");
    await gone("la colonna aperta", ".side-handle");
    await js(`document.querySelector('section.cat')?.scrollIntoView({ block: 'end' }); for (let n = document.querySelector('section.cat'); n; n = n.parentElement) n.scrollTop = 0;`);
    await js(`document.querySelector('section.cat[aria-label=Discord]')?.scrollIntoView({ block: 'start' });`);
    await shot("actions");
    await js(`document.querySelector('section.cat')?.scrollIntoView({ block: 'end' }); for (let n = document.querySelector('section.cat'); n; n = n.parentElement) n.scrollTop = 0;`);

    // il tasto Spotify, con il suo menu aperto
    await press(".path .btn.edit");
    await press(".ctl.key", 3);
    await there("il menu del tasto", ".pop .slots");
    await shot("configure");
    await text(".pop button, .pop [role=tab]", words.look);
    await sleep(500);
    await shot("appearance");
    await closePopover();

    // la manopola di Spotify
    await press(".ctl.knob", 1);
    await there("il menu della manopola", ".pop");
    await shot("knobs");
    await closePopover();

    // un flusso di quattro passi, su un tasto libero della terza pagina
    await command({ type: "goto", profile: now.profile, page: 2, folders: [] });
    await see("la terza pagina", (s) => s.page === 2);
    now = await screen();
    const flow = [
      { type: "open_app", path: "discord", name: "" },
      { type: "wait", ms: 3000 },
      { type: "hotkey", keys: ["Ctrl", "Shift", "M"] },
      { type: "hotkey", keys: ["Ctrl", "Shift", "V"] },
    ];
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 1 }, change: { field: "dressed", value: { trigger: "tap", action: { type: "flow", steps: flow }, icon: "flow", color: "#6B3FA0" } } });
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 1 }, change: { field: "title", value: words.meeting } });
    await sleep(500);
    await press(".ctl.key", 1);
    await there("il menu del tasto", ".pop .slots");
    await press(".pop .slots button");
    await sleep(500);
    await shot("flow");
    await closePopover();

    // dentro una cartella con due pagine, sulla prima
    await command({ type: "add_page", profile: now.profile, folder: "discord" });
    await command({ type: "goto", profile: now.profile, page: 0, folders: [{ id: "discord", page: 0 }] });
    await see("la cartella", (s) => s.folders.length === 1 && s.folders[0].page === 0 && s.page_colors.length === 2);
    // muto, audio e webcam come arrivano trascinandoli dal plugin Discord: con la loro immagine
    now = await screen();
    for (const [index, op, file] of [[2, "camera", "camera"], [3, "mute", "mute"], [4, "deafen", "deafen"]]) {
      const bytes = [...readFileSync(join(import.meta.dirname, `../src/assets/discord-${file}.png`))];
      const image = await run(`window.__TAURI_INTERNALS__.invoke("import_image", new Uint8Array(${JSON.stringify(bytes)}))`);
      const target = { kind: "key", index };
      await command({ type: "edit", at: now.location, target, change: { field: "assign", value: { trigger: "tap", action: { type: "discord", op }, title: null, image } } });
      await command({ type: "edit", at: now.location, target, change: { field: "title", value: "" } });
    }
    await shot("folder");
    await command({ type: "goto", profile: now.profile, page: 0, folders: [] });
    await see("la pagina", (s) => s.folders.length === 0);

    // lo sfondo unico, visto sui tasti
    now = await screen();
    await command({ type: "set_wall", at: now.location, wall: "emblem" });
    await press(".path .btn.edit");
    await shot("wallpaper");

    // la pagina Dispositivo
    await press(`.rail button[aria-label=${words.device}]`);
    await there("la vista Dispositivo", ".device-view");
    await text(".device-view .menu button", words.info);
    await sleep(500);
    await shot("device");
  });
} finally {
  rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
}
