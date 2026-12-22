import { describe, expect, test } from "vitest";

import { CATALOGUE, choice, entryOf, entryValue, fresh, SCROLL, TURNABLE, catalogue, pluginOf } from "./actions";
import type { PluginId } from "./types";
import { canPut, cardId, natural, plain, search } from "./components/Library";
import type { Screen, Target } from "./types";
import { setLang } from "./i18n";

const screen = { profile: "a", profiles: [{ id: "a" }, { id: "b" }], folder_list: [{ id: "dev", name: "Dev" }] } as unknown as Screen;
const entries = CATALOGUE.flatMap((group) => group.entries);
const pickable = entries.filter((e) => e.type);
const KEY: Target = { kind: "key", index: 0 };
const BUTTON: Target = { kind: "button", index: 0 };
const KNOB: Target = { kind: "knob", index: 0 };

describe("catalogo", () => {
  test("ogni scheda ha un identificativo suo", () => {
    const ids = entries.map(cardId);
    expect(new Set(ids).size).toBe(ids.length);
  });

  test.each(pickable.map((e) => [entryValue(e), e] as const))("%s: l'azione nuova corrisponde alla sua voce", (value) => {
    const action = fresh(value, screen);
    expect(choice(action)).toBe(value);
    expect(entryValue(entryOf(action)!)).toBe(value);
  });

  test("le azioni nuove partono da valori validi", () => {
    expect(fresh("switch_profile", screen)).toEqual({ type: "switch_profile", profile: "b" });
    expect(fresh("open_folder", screen)).toEqual({ type: "open_folder", folder: "dev" });
    expect(fresh("page_goto", screen)).toEqual({ type: "page_goto", page: 1 });
  });

  test("girare la manopola per scorrere usa azioni ripetibili", () => {
    expect(SCROLL.type).toBe("actions");
    expect(TURNABLE).toContain("mouse");
  });
});

test("ogni gruppo ha il suo logo, anche nei risultati di una ricerca", () => {
  for (const group of [...CATALOGUE, ...search("a")]) expect(group.plugin ?? group.icon, group.group).toBeTruthy();
});

describe("dove si può mettere un'azione", () => {
  const entry = (id: string) => entries.find((e) => cardId(e) === id)!;

  test("la rotazione è solo delle manopole", () => {
    expect(canPut(entry("rotate:volume_app"), KNOB, "rotate")).toBe(true);
    expect(canPut(entry("rotate:volume_app"), KEY, "rotate")).toBe(false);
    expect(canPut(entry("rotate:volume_app"), KEY, "tap")).toBe(false);
  });

  test("le manopole non hanno il doppio tocco", () => {
    expect(canPut(entry("hotkey"), KNOB, "double")).toBe(false);
    expect(canPut(entry("hotkey"), BUTTON, "double")).toBe(true);
  });

  test("quello che si vede sul display va solo sul tocco di un tasto LCD", () => {
    expect(canPut(entry("clock"), KEY, "tap")).toBe(true);
    expect(canPut(entry("clock"), KEY, "hold")).toBe(false);
    expect(canPut(entry("clock"), BUTTON, "tap")).toBe(false);
  });

  test("trascinando senza scegliere la riga", () => {
    expect(natural(entry("brightness"), KNOB)).toBe("rotate");
    expect(natural(entry("brightness"), KEY)).toBe("tap");
  });
});

describe("ricerca", () => {
  test("non bada a maiuscole e accenti", () => {
    expect(plain("Luminosità")).toBe("luminosita");
    expect(search("LUMINOSITA").flatMap((g) => g.entries).map((e) => e.label)).toContain("Display brightness");
    // si cerca nella lingua che si legge
    setLang("en");
    expect(search("BRIGHTNESS").flatMap((g) => g.entries).map((e) => e.label)).toContain("Display brightness");
    expect(search("luminosita").flatMap((g) => g.entries)).toHaveLength(0);
    setLang("it");
  });

  test("vuole tutte le parole, e senza risultati non lascia gruppi vuoti", () => {
    expect(search("clic destro").flatMap((g) => g.entries)).toHaveLength(1);
    expect(search("parolacheNonEsiste")).toEqual([]);
    expect(search("")).toHaveLength(CATALOGUE.length);
  });

  test("il nome del gruppo trova tutte le sue azioni, anche senza cercare nelle descrizioni", () => {
    for (const group of ["Tapo", "Spotify", "Claude Code", "Discord"]) {
      const all = CATALOGUE.find((g) => g.group === group)!.entries;
      const found = search(group.toLowerCase(), [], false).flatMap((g) => g.entries);
      expect(found.length, group).toBeGreaterThanOrEqual(all.length);
      for (const entry of all) expect(found, `${group}: ${entry.label}`).toContain(entry);
    }
    // il gruppo si può unire a una parola del titolo
    expect(search("spotify pausa", [], false).every((g) => g.group === "Spotify")).toBe(true);
  });
});

test("le azioni di un plugin spento escono dal catalogo, tranne quella già scelta", () => {
  const groups = (off: PluginId[], keep?: string) => catalogue(off, keep).map((g) => g.group);
  expect(groups([])).toHaveLength(CATALOGUE.length);
  expect(groups(["orbital", "discord"])).not.toContain("Orbital");
  expect(groups(["orbital"], "orbital:checks")).toContain("Orbital");
  expect(search("casuale", ["spotify"])).toEqual([]);
  expect(pluginOf({ type: "discord", op: "mute" })).toBe("discord");
  expect(pluginOf({ type: "mute" })).toBeUndefined();
  expect(choice({ type: "discord", op: "deafen" })).toBe("discord:deafen");
});
