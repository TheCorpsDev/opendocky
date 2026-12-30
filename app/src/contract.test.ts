// Il contratto con il motore in Rust. Qui ci sono esempi di tutto quello che l'interfaccia manda e
// l'elenco dei campi che si aspetta; finiscono in un file che `crates/core/tests/interfaccia.rs`
// fa leggere al motore. I tipi obbligano a tenerli completi: un'azione o un comando nuovo senza
// il suo esempio non compila. Se cambi qualcosa: `npx vitest run -u`.
import { expect, test } from "vitest";

import { CATALOGUE, entryValue, fresh } from "./actions";
import type { Action, Change, Command, Control, KeyView, Location, ProfileEntry, Rotate, Screen, Target } from "./types";

const at: Location = { profile: "a", page: 1, folder: { id: "dev", page: 2 } };
const target: Target = { kind: "knob", index: 2 };
const mute = { type: "mute" } as const;
const apps = [{ name: "Spotify", path: "C:\\app\\spotify.exe" }];

const ACTIONS: { [K in Action["type"]]: Action & { type: K } } = {
  none: { type: "none" },
  back: { type: "back" },
  page_previous: { type: "page_previous" },
  page_next: { type: "page_next" },
  screen_off: { type: "screen_off" },
  mute,
  microphone: { type: "microphone" },
  stop_sounds: { type: "stop_sounds" },
  open_folder: { type: "open_folder", folder: "dev" },
  page_goto: { type: "page_goto", page: 2 },
  page_indicator: { type: "page_indicator" },
  clock: { type: "clock" },
  web_request: { type: "web_request", method: "post", url: "https://example.com/on", body: "{\"on\":true}", auth: "AQID" },
  server_status: { type: "server_status", url: "https://example.com", auth: "AQID" },
  pc_status: { type: "pc_status", metric: "network" },
  timer: { type: "timer", op: "reset", mode: "pomodoro", minutes: 25, pause: 5, sound: "C:\\sounds\\end.mp3" },
  now_playing: { type: "now_playing", cover_only: true },
  orbital: { type: "orbital", show: "checks" },
  claude: { type: "claude" },
  tapo: { type: "tapo", op: "toggle", plug: "AA-BB-CC-DD-EE-FF", name: "Lampada", watts: true },
  discord: { type: "discord", op: "deafen" },
  spotify: { type: "spotify", op: "open", link: "spotify:collection:tracks" },
  flow: { type: "flow", steps: [mute, { type: "wait", ms: 500 }] },
  wait: { type: "wait", ms: 500 },
  toggle: { type: "toggle", turn_on: mute, turn_off: mute, title: "t", icon: "mic", color: "#000000" },
  switch_profile: { type: "switch_profile", profile: "b" },
  brightness: { type: "brightness", change: 20, value: 50 },
  open_app: { type: "open_app", path: "C:\\app\\a.exe", name: "A" },
  open_url: { type: "open_url", url: "https://example.com", new_window: true },
  window: { type: "window", op: "close_app", path: "C:\\app\\a.exe", name: "A", front: true },
  hotkey: { type: "hotkey", keys: ["ctrl", "k"] },
  mouse: { type: "mouse", op: "move", amount: 2, x: 3, y: 4 },
  text: { type: "text", text: "ciao", enter: true, paste: true },
  password: { type: "password", secret: "cifrato", enter: true },
  media: { type: "media", key: "next" },
  play_sound: { type: "play_sound", file: "a.mp3", volume: 40, output: "casse", repeat: true, stop_again: true },
  switch_audio_output: { type: "switch_audio_output", outputs: ["a", "b"], icons: { a: "mic" } },
  open_mixer: { type: "open_mixer" },
  open_task_manager: { type: "open_task_manager" },
  open_settings: { type: "open_settings", page: "sound" },
};

const ROTATES: { [K in Rotate["type"]]: Rotate & { type: K } } = {
  none: { type: "none" },
  volume_master: { type: "volume_master" },
  brightness: { type: "brightness" },
  volume_app: { type: "volume_app", apps },
  actions: { type: "actions", left: mute, right: mute },
};

const CHANGES: { [K in Change["field"]]: Change & { field: K } } = {
  title: { field: "title", value: "t" },
  title_position: { field: "title_position", value: "top" },
  hide_badge: { field: "hide_badge", value: true },
  icon: { field: "icon", value: "mic" },
  color: { field: "color", value: "#000000" },
  image: { field: "image", value: "a.png" },
  image_fit: { field: "image_fit", value: "fill" },
  image_size: { field: "image_size", value: 70 },
  clear: { field: "clear" },
  action: { field: "action", value: { trigger: "hold", action: mute } },
  assign: { field: "assign", value: { trigger: "double", action: mute, title: "t", image: "a.png" } },
  rotate: { field: "rotate", value: ROTATES.volume_app },
  dressed: { field: "dressed", value: { trigger: "tap", action: mute, icon: "mic", color: "#000000" } },
  app_volume: { field: "app_volume", value: { apps, title: "t", image: "a.png" } },
  step: { field: "step", value: 5 },
  acceleration: { field: "acceleration", value: true },
  popup: { field: "popup", value: true },
  local: { field: "local", value: true },
};

const COMMANDS: { [K in Command["type"]]: Command & { type: K } } = {
  edit: { type: "edit", at, target, change: CHANGES.title },
  undo: { type: "undo" },
  redo: { type: "redo" },
  add_page: { type: "add_page", profile: "a", folder: "dev" },
  new_profile: { type: "new_profile", name: "n" },
  duplicate_profile: { type: "duplicate_profile", profile: "a" },
  rename_profile: { type: "rename_profile", profile: "a", name: "n" },
  set_profile_app: { type: "set_profile_app", profile: "a", app: "a.exe", name: "A" },
  set_profile_look: { type: "set_profile_look", profile: "a", icon: "mic", image: "a.png" },
  set_default_profile: { type: "set_default_profile", profile: "a" },
  move_profile: { type: "move_profile", profile: "a", to: 1 },
  swap: { type: "swap", at, a: target, b: { kind: "key", index: 1 } },
  move_key: { type: "move_key", at, key: 0, to: 1, slot: 2 },
  take_out: { type: "take_out", at, key: 0, folder: null, to: 1, slot: 2 },
  put_in_folder: { type: "put_in_folder", at, key: 0, folder: "cartella-1" },
  set_wall: { type: "set_wall", at, wall: "w.png" },
  set_popup_over_games: { type: "set_popup_over_games", on: true },
  set_actions_open: { type: "set_actions_open", on: false },
  set_tour_seen: { type: "set_tour_seen", on: true },
  set_check_updates: { type: "set_check_updates", on: true },
  set_language: { type: "set_language", language: "en" },
  set_screen_off_image: { type: "set_screen_off_image", image: "w.png" },
  set_screensaver: { type: "set_screensaver", screensaver: { kind: "image", image: "w.png" }, minutes: 5 },
  try_screensaver: { type: "try_screensaver" },
  set_orbital: { type: "set_orbital", url: "https://orbital.esempio.it", key: "cifrata" },
  set_tapo: { type: "set_tapo", email: "prova@esempio.it", password: "cifrata" },
  set_tapo_plugs: { type: "set_tapo_plugs", plugs: [{ id: "AA-BB-CC-DD-EE-FF", name: "Lampada", model: "P115(EU)", ip: "192.168.1.20" }] },
  set_plugin: { type: "set_plugin", plugin: "claude", on: false },
  set_discord: { type: "set_discord", op: "mute", keys: ["Ctrl", "Shift", "F9"] },
  remove_profile: { type: "remove_profile", profile: "a" },
  move_page: { type: "move_page", profile: "a", folder: "dev", from: 1, to: 2 },
  remove_page: { type: "remove_page", profile: "a", folder: "dev", page: 1 },
  set_profile_auto: { type: "set_profile_auto", profile: "a", on: true },
  try_flow: { type: "try_flow", steps: [mute] },
  set_sleep_when_locked: { type: "set_sleep_when_locked", on: true },
  new_folder: { type: "new_folder", at, target, trigger: "tap" },
  rename_folder: { type: "rename_folder", profile: "a", folder: "dev", name: "n" },
  remove_folder: { type: "remove_folder", profile: "a", folder: "dev" },
  brightness: { type: "brightness", value: 40 },
  goto: { type: "goto", profile: "a", page: 1, folders: [{ id: "dev", page: 2 }] },
  press: { type: "press", target },
  dial: { type: "dial", knob: 1, percent: 40 },
  turn: { type: "turn", knob: 1, direction: -1 },
};

// I campi che l'interfaccia legge da quello che manda il motore.
const SCREEN: Record<keyof Screen, true> = { lang: true, language: true, tour_seen: true, profile: true, profiles: true, default_profile: true, sleep_when_locked: true, popup_over_games: true, actions_open: true, check_updates: true, page: true, pages: true, page_colors: true, full_pages: true, outside_full: true, wall: true, folders: true, location: true, can_undo: true, can_redo: true, keys: true, buttons: true, knobs: true, folder_list: true, brightness: true, dark: true, picture: true, screen_off_image: true, off_preview: true, screensaver: true, screensaver_minutes: true, orbital_url: true, orbital_connected: true, tapo_email: true, tapo_connected: true, tapo_plugs: true, plugins_off: true, discord_mute: true, discord_deafen: true, discord_camera: true };
const KEY_VIEW: Record<keyof KeyView, true> = { title: true, image: true, title_position: true, hide_badge: true, icon: true, color: true, has_image: true, image_name: true, image_fit: true, image_size: true, press: true, double: true, hold: true, folder: true, folder_room: true, action: true, texts: true };
const CONTROL: Record<keyof Control, true> = { title: true, icon: true, color: true, color_name: true, image: true, image_tile: true, image_name: true, icon_name: true, press: true, double: true, hold: true, rotate: true, step: true, acceleration: true, popup: true, local: true, action: true, texts: true };
const PROFILE: Record<keyof ProfileEntry, true> = { id: true, name: true, app: true, app_name: true, auto: true, pages: true, icon: true, image: true };

test("il contratto con il motore è quello salvato", async () => {
  const screen = { profile: "a", profiles: [{ id: "a" }, { id: "b" }], folder_list: [{ id: "dev", name: "Dev" }] } as unknown as Screen;
  const entries = CATALOGUE.flatMap((group) => group.entries);
  const contract = {
    actions: [...Object.values(ACTIONS), ...entries.filter((e) => e.type).map((e) => fresh(entryValue(e), screen))],
    rotates: Object.values(ROTATES),
    changes: Object.values(CHANGES),
    commands: Object.values(COMMANDS),
    icons: [...new Set(entries.map((e) => e.icon))].sort(),
    screen: Object.keys(SCREEN).sort(),
    key: Object.keys(KEY_VIEW).sort(),
    control: Object.keys(CONTROL).sort(),
    profile: Object.keys(PROFILE).sort(),
  };
  await expect(`${JSON.stringify(contract, null, 1)}\n`).toMatchFileSnapshot("../../crates/core/tests/fixtures/interfaccia.json");
});
