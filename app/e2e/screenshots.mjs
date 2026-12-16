// Rifà gli screenshot del README (docs/img) dall'app vera, compilata, con i profili di esempio e
// senza dispositivo. Solo Windows. Non preme mai un tasto del dispositivo.
//
// node app/e2e/screenshots.mjs <opendocky-app.exe> <cartella dove scrivere i png>
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { rmSync } from "node:fs";
import { folder, sleep, until, withApp } from "./harness.mjs";

const out = resolve(process.argv[3] ?? "docs/img");
mkdirSync(out, { recursive: true });

try {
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
      await js(`document.querySelector('.pop .x, .pop button[aria-label=Chiudi]')?.click();`);
      await sleep(300);
    };

    let now = await screen();
    await command({ type: "set_language", language: "it" });
    await command({ type: "set_tour_seen", on: true });
    await gone("la guida chiusa", ".tour");
    await command({ type: "set_wall", at: now.location, wall: null });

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
    await text(".pop button, .pop [role=tab]", "Aspetto");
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
    await command({ type: "edit", at: now.location, target: { kind: "key", index: 1 }, change: { field: "title", value: "Riunione" } });
    await sleep(500);
    await press(".ctl.key", 1);
    await there("il menu del tasto", ".pop .slots");
    await press(".pop .slots button");
    await sleep(500);
    await shot("flow");
    await closePopover();

    // dentro una cartella
    await command({ type: "goto", profile: now.profile, page: 0, folders: ["discord"] });
    await see("la cartella", (s) => s.folders.length === 1);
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
    await press(".rail button[aria-label=Dispositivo]");
    await there("la vista Dispositivo", ".device-view");
    await text(".device-view .menu button", "Informazioni");
    await sleep(500);
    await shot("device");
  });
} finally {
  rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
}
