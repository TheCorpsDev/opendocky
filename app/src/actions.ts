import cameraPicture from "./assets/discord-camera.png";
import deafenPicture from "./assets/discord-deafen.png";
import mutePicture from "./assets/discord-mute.png";
import type { Msg } from "./i18n";
import type { Action, DiscordOp, MouseOp, OrbitalCount, PcMetric, PluginId, Rotate, Screen, SettingsPage, SpotifyOp, TimerOp, WindowOp } from "./types";

export type ActionType = Action["type"];

export interface Entry {
  /** Assente per le voci che si possono solo girare (volume sulle manopole). */
  type?: ActionType;
  /** Per le azioni sulle finestre, sul mouse, di Spotify, di Discord e di Orbital: ognuna ha la sua voce. */
  op?: WindowOp | MouseOp | SpotifyOp | DiscordOp | OrbitalCount | TimerOp | PcMetric;
  /** La finestra in primo piano invece di quella dell'app del controllo. */
  front?: boolean;
  /** Per le Impostazioni di Windows: ogni pagina ha la sua voce. */
  page?: SettingsPage;
  /** Un tasto multimediale preciso. */
  key?: string;
  /** Su una manopola va sulla rotazione. */
  rotate?: Rotate["type"];
  /** Solo tra le schede: nei menu a tendina si sceglie da un'altra voce. */
  cardOnly?: boolean;
  /** Solo per i tasti con il display. */
  lcd?: boolean;
  /** L'immagine che un tasto senza un aspetto suo prende insieme all'azione. */
  picture?: string;
  label: Msg;
  /** Il nome sulla scheda, se diverso da quello nel menu. */
  name?: Msg;
  desc?: Msg;
  icon: string;
  color: string;
  /** Si può impostare, ma l'esecuzione arriva con le fasi successive. */
  soon?: boolean;
}

const GREY = "#2B3140";
const RED = "#5A2328";
const BLUE = "#1E4D7A";

/** Girando la manopola si scorre come con la rotella del mouse. */
export const SCROLL: Rotate = {
  type: "actions",
  left: { type: "mouse", op: "wheel_up", amount: 1, x: 0, y: 0 },
  right: { type: "mouse", op: "wheel_down", amount: 1, x: 0, y: 0 },
};

/** Le azioni che ha senso ripetere a ogni scatto di una manopola. */
export const TURNABLE: ActionType[] = ["mouse", "hotkey", "media", "page_next", "page_previous", "page_goto", "back", "switch_profile", "brightness", "spotify"];

/** Di Spotify, su una manopola ha senso solo saltare nel brano. */
export const turnable = (e: Entry) => e.type !== "spotify" || e.op === "forward" || e.op === "back";

export interface Group {
  group: Msg;
  /** Il plugin che porta queste azioni: spento, escono dal catalogo. Il suo logo va nel titolo. */
  plugin?: PluginId;
  /** Senza plugin, l'icona del titolo. */
  icon?: string;
  entries: Entry[];
}

export const CATALOGUE: Group[] = [
  {
    group: "System",
    icon: "gear",
    entries: [
      { type: "open_app", label: "Open app or file", desc: "From the list of apps; if it is open it comes to the front", icon: "openapp", color: GREY },
      { type: "open_url", label: "Website", desc: "In the default browser", icon: "globe", color: BLUE },
      { type: "hotkey", label: "Shortcut", desc: "Record it by pressing it", icon: "shortcut", color: GREY },
      { type: "text", label: "Type a text", desc: "A saved text", icon: "pencil", color: GREY },
      { type: "password", label: "Type a password", desc: "Encrypted on the PC, never in the clear", icon: "password", color: "#3A2430" },
      { type: "toggle", label: "Toggle", desc: "Two alternating actions, with a look for when it is on", icon: "switch", color: GREY, lcd: true },
      { type: "flow", label: "Action flow", desc: "Several steps in order, with waits too", icon: "flow", color: GREY },
    ],
  },
  {
    group: "Audio",
    icon: "speaker",
    entries: [
      { rotate: "volume_master", cardOnly: true, label: "Master volume", desc: "Set by turning a knob", icon: "speaker", color: "#3B4256" },
      { rotate: "volume_app", cardOnly: true, label: "Volume of an app", desc: "One or more apps, in order of priority", icon: "sliders", color: "#1F6B45" },
      { type: "mute", label: "Mute", desc: "Turns the sound off and back on", icon: "speakerx", color: RED },
      { type: "microphone", label: "Microphone", desc: "Mute with the state always visible", icon: "mic", color: "#1E7A4E" },
      { type: "switch_audio_output", label: "Change audio output", name: "Change output", desc: "Headphones, speakers, monitor", icon: "outswitch", color: "#B5654F" },
      { type: "play_sound", label: "Play sound", desc: "An audio file on the computer", icon: "play", color: "#6B3FA0" },
      { type: "stop_sounds", label: "Stop sounds", desc: "The ones started by the keys", icon: "stopall", color: RED },
    ],
  },
  {
    group: "Media",
    icon: "playpause",
    entries: [
      { type: "now_playing", label: "Now playing", desc: "Cover and title of the track; press it to play/pause", icon: "music", color: "#14171D", lcd: true },
      { type: "media", key: "play_pause", cardOnly: true, label: "Play / Pause", desc: "Any player", icon: "playpause", color: GREY },
      { type: "media", key: "next", cardOnly: true, label: "Next^song", desc: "The following track", icon: "next", color: GREY },
      { type: "media", key: "previous", cardOnly: true, label: "Previous", desc: "The track before", icon: "prev", color: GREY },
      { type: "media", label: "Media key", desc: "Volume up and down, stop, mute", icon: "mediakey", color: GREY },
    ],
  },
  {
    group: "Spotify",
    plugin: "spotify",
    entries: [
      { type: "spotify", op: "shuffle", label: "Spotify shuffle", name: "Shuffle", desc: "Shuffle playback, with the state on the key", icon: "shuffle", color: "#14502A" },
      { type: "spotify", op: "repeat", label: "Spotify repeat", name: "Repeat", desc: "Off, all or this track, with the state on the key", icon: "rotate", color: "#14502A" },
      { type: "spotify", op: "like", label: "Like on Spotify", name: "Like", desc: "Saves the track playing (or removes it if it was already there)", icon: "heart", color: "#14502A" },
      { type: "spotify", op: "back", label: "Back 15 seconds", name: "-15 s", desc: "Inside the Spotify track; on a knob too", icon: "undo", color: "#14502A" },
      { type: "spotify", op: "forward", label: "Forward 15 seconds", name: "+15 s", desc: "Inside the Spotify track; on a knob too", icon: "redo", color: "#14502A" },
      { type: "spotify", op: "playlists", label: "My playlists", name: "My playlists^name", desc: "Opens Spotify on your playlists section", icon: "music", color: "#14502A" },
      { type: "spotify", op: "open", label: "Spotify playlist", name: "Playlist", desc: "Opens a playlist, an album or an artist", icon: "list", color: "#14502A" },
    ],
  },
  {
    group: "Discord",
    plugin: "discord",
    entries: [
      { type: "discord", op: "mute", label: "Discord mute", name: "Mute", desc: "Presses the Discord shortcut for the microphone", icon: "discordmic", color: "#5865F2", picture: mutePicture },
      { type: "discord", op: "deafen", label: "Discord deafen", name: "Deafen", desc: "You stop hearing everyone, and back", icon: "discorddeaf", color: "#5865F2", picture: deafenPicture },
      { type: "discord", op: "camera", label: "Discord webcam", name: "Webcam", desc: "Turns the webcam on or off, with the shortcut chosen in the plugin", icon: "discordcam", color: "#5865F2", picture: cameraPicture },
    ],
  },
  {
    group: "Claude Code",
    plugin: "claude",
    entries: [{ type: "claude", label: "Claude sessions", desc: "How many are working and how many are waiting for you; press it to mark them seen", icon: "claude", color: "#C2603C", lcd: true }],
  },
  {
    group: "Tapo",
    plugin: "tapo",
    entries: [{ type: "tapo", label: "Tapo plug", name: "Plug", desc: "Turns a Tapo smart plug on or off; the key shows how it is", icon: "plug", color: "#1D6B45", lcd: true }],
  },
  {
    group: "Orbital",
    plugin: "orbital",
    entries: [
      { type: "orbital", op: "pull_requests", label: "Orbital open PRs", name: "Open PRs", desc: "The open pull requests, without Dependabot's; pressing it opens Orbital", icon: "branch", color: "#2346D6", lcd: true },
      { type: "orbital", op: "checks", label: "Orbital failed checks", name: "Failed checks", desc: "Workflows failing on main and pull requests with red checks", icon: "shield", color: "#2346D6", lcd: true },
      { type: "orbital", op: "dependabot", label: "Orbital Dependabot", name: "Dependabot", desc: "The open Dependabot pull requests", icon: "box", color: "#2346D6", lcd: true },
      { type: "orbital", op: "tasks", label: "Orbital tasks", name: "Tasks", desc: "The tasks to do and in progress", icon: "list", color: "#2346D6", lcd: true },
    ],
  },
  {
    group: "PC status",
    icon: "monitor",
    entries: [
      { type: "pc_status", op: "cpu", label: "CPU", desc: "Processor load on the key; yellow above 70%, red above 90%. Pressed it opens Task Manager on Performance", icon: "cpu", color: "#14171D", lcd: true },
      { type: "pc_status", op: "ram", label: "RAM", desc: "Memory in use on the key; yellow above 70%, red above 90%. Pressed it opens Task Manager on Performance", icon: "memory", color: "#14171D", lcd: true },
      { type: "pc_status", op: "disk", label: "Disk", desc: "How busy the disk Windows is on is, like Task Manager; yellow above 70%, red above 90%. Pressed it opens Task Manager on Performance", icon: "disk", color: "#14171D", lcd: true },
      { type: "pc_status", op: "network", label: "Network", desc: "Download and upload speed on the key. Pressed it opens Task Manager on Performance", icon: "network", color: "#14171D", lcd: true },
    ],
  },
  {
    group: "Mouse",
    icon: "pointer",
    entries: [
      { rotate: "actions", cardOnly: true, label: "Scrolling", desc: "Turn a knob to scroll the page", icon: "scroll", color: GREY },
      { type: "mouse", op: "click", label: "Click", desc: "Where the pointer is", icon: "click", color: GREY },
      { type: "mouse", op: "right_click", label: "Right click", desc: "Opens the menu", icon: "rclick", color: GREY },
      { type: "mouse", op: "middle_click", label: "Middle click", desc: "The wheel one", icon: "mclick", color: GREY },
      { type: "mouse", op: "double_click", label: "Double click", desc: "Two clicks in a row", icon: "dclick", color: GREY },
      { type: "mouse", op: "wheel_up", label: "Wheel up", desc: "Scrolls up", icon: "wheelup", color: GREY },
      { type: "mouse", op: "wheel_down", label: "Wheel down", desc: "Scrolls down", icon: "wheeldown", color: GREY },
      { type: "mouse", op: "move", label: "Move the pointer", desc: "By as many points as you like", icon: "pointer", color: GREY },
    ],
  },
  {
    group: "Navigation",
    icon: "pages",
    entries: [
      { type: "open_folder", label: "Open folder", name: "New folder", desc: "6 more keys inside a key", icon: "folder", color: "#C99A2E" },
      { type: "back", label: "Go back", desc: "Leaves the folder", icon: "back", color: GREY },
      { type: "page_previous", label: "Previous page", icon: "pageprev", color: GREY },
      { type: "page_next", label: "Next page", icon: "pagenext", color: GREY },
      { type: "page_goto", label: "Go to page", desc: "Jumps to a given page", icon: "goto", color: GREY },
      { type: "page_indicator", label: "Page indicator", desc: "The key shows which page you are on, e.g. 2/3", icon: "pages", color: GREY, lcd: true },
      { type: "web_request", label: "Web request", desc: "Calls an address with a tap (GET or POST) and shows the answer code for two seconds", icon: "globe", color: "#14171D" },
      { type: "server_status", label: "Address status", desc: "Checks an address every 30 seconds: green with the milliseconds when it answers, red when it does not", icon: "server", color: "#14171D", lcd: true },
      { type: "clock", label: "Clock", desc: "Time and date on the key; a title takes the place of the date", icon: "clock", color: "#14171D", lcd: true },
      { type: "timer", label: "Timer", desc: "A countdown or a Pomodoro on the key; tap to start or stop, long press to reset", icon: "clock", color: "#14171D", lcd: true },
      { type: "timer", op: "reset", label: "Reset the timer", desc: "Of this key's timer: for a long press or a double tap", icon: "refresh", color: GREY },
      { type: "switch_profile", label: "Switch profile", desc: "Goes to another profile", icon: "profiles", color: GREY },
      { type: "brightness", rotate: "brightness", label: "Display brightness", desc: "Of the device keys", icon: "sun", color: "#8A6A1F" },
      { type: "screen_off", label: "Turn the displays off", desc: "They come back on at the first touch", icon: "power", color: "#14171D" },
    ],
  },
  {
    group: "App window",
    icon: "openapp",
    entries: [
      { type: "window", op: "minimize", label: "Minimise", name: "Minimise", desc: "Of the app the key opens", icon: "wmin", color: GREY },
      { type: "window", op: "toggle_maximize", label: "Maximise / restore", name: "Maximise / restore", desc: "Of the app the key opens", icon: "wmax", color: GREY },
      { type: "window", op: "close", label: "Close the window", name: "Close the window", desc: "Of the app the key opens", icon: "wclose", color: RED },
      { type: "window", op: "close_app", label: "Close all the app's windows", name: "Close all windows", desc: "Of the app the key opens", icon: "wcloseall", color: RED },
    ],
  },
  {
    group: "Foreground window",
    icon: "wmax",
    entries: [
      { type: "window", front: true, op: "minimize", label: "Minimise", desc: "Of the one you have in front", icon: "fmin", color: GREY },
      { type: "window", front: true, op: "toggle_maximize", label: "Maximise / restore", desc: "Of the one you have in front", icon: "fmax", color: GREY },
      { type: "window", front: true, op: "close", label: "Close the window", desc: "Of the one you have in front", icon: "fclose", color: RED },
      { type: "window", front: true, op: "close_app", label: "Close all windows", desc: "Of the one you have in front", icon: "fcloseall", color: RED },
    ],
  },
  {
    group: "Windows settings",
    plugin: "windows",
    entries: [
      { type: "open_settings", page: "home", label: "Home page", icon: "gear", color: BLUE },
      { type: "open_settings", page: "system", label: "System", icon: "laptop", color: BLUE },
      { type: "open_settings", page: "display", label: "Screen", icon: "monitor", color: BLUE },
      { type: "open_settings", page: "sound", label: "Audio", icon: "wave", color: BLUE },
      { type: "open_mixer", label: "Volume mixer", desc: "The volume of each app", icon: "mixer", color: BLUE },
      { type: "open_task_manager", label: "Task Manager", desc: "Opens Windows Task Manager; if it is already open it comes to the front", icon: "list", color: BLUE },
      { type: "open_settings", page: "bluetooth", label: "Bluetooth and devices", icon: "bluetooth", color: BLUE },
      { type: "open_settings", page: "network", label: "Network and Internet", icon: "wifi", color: BLUE },
      { type: "open_settings", page: "personalization", label: "Personalisation", icon: "brush", color: BLUE },
      { type: "open_settings", page: "apps", label: "Apps", icon: "apps", color: BLUE },
      { type: "open_settings", page: "accounts", label: "Accounts", icon: "user", color: BLUE },
      { type: "open_settings", page: "time", label: "Time and language", icon: "datetime", color: BLUE },
      { type: "open_settings", page: "gaming", label: "Gaming", icon: "gamepad", color: BLUE },
      { type: "open_settings", page: "accessibility", label: "Accessibility", icon: "accessibility", color: BLUE },
      { type: "open_settings", page: "privacy", label: "Privacy and security", icon: "shield", color: BLUE },
      { type: "open_settings", page: "update", label: "Windows Update", icon: "refresh", color: BLUE },
    ],
  },
];

/** Il catalogo senza i plugin spenti; `keep` tiene il gruppo della voce già scelta. */
export function catalogue(off: PluginId[], keep?: string): Group[] {
  return CATALOGUE.filter((g) => !g.plugin || !off.includes(g.plugin) || g.entries.some((e) => entryValue(e) === keep));
}

/** Il plugin di un'azione, se ne ha uno. */
export function pluginOf(action: Action): PluginId | undefined {
  return CATALOGUE.find((g) => g.plugin && g.entries.some((e) => e.type === action.type))?.plugin;
}

/** La voce del catalogo di un'azione già messa. */
export function entryOf(action: Action): Entry | undefined {
  const entries = CATALOGUE.flatMap((g) => g.entries).filter((e) => e.type && entryValue(e) === choice(action));
  return (action.type === "media" && entries.find((e) => e.key === action.key)) || entries.find((e) => !e.key) || entries[0];
}

/** Il valore della voce dell'elenco per una voce del catalogo. */
export function entryValue(e: { type?: string; op?: string; front?: boolean; page?: string | number }): string {
  if (e.type === "open_settings") return `${e.type}:${e.page}`;
  const type = e.front ? "front" : (e.type ?? "none");
  return e.op ? `${type}:${e.op}` : type;
}

/** Il valore della voce dell'elenco che corrisponde a un'azione. */
export function choice(action: Action): string {
  if (action.type === "window") return entryValue(action);
  if (action.type === "orbital") return `orbital:${action.show}`;
  if (action.type === "timer") return action.op === "reset" ? "timer:reset" : "timer";
  if (action.type === "pc_status") return `pc_status:${action.metric}`;
  return action.type === "mouse" || action.type === "open_settings" || action.type === "spotify" || action.type === "discord" ? entryValue(action) : action.type;
}

export const MEDIA: [string, Msg][] = [
  ["play_pause", "Play/Pause"],
  ["next", "Next track"],
  ["previous", "Previous track"],
  ["stop", "Stop"],
  ["volume_up", "Volume up"],
  ["volume_down", "Volume down"],
  ["mute", "Mute"],
];

/** L'azione appena scelta dall'elenco, con valori di partenza validi. */
export function fresh(value: string, screen: Screen): Action {
  if (value.startsWith("mouse:")) return { type: "mouse", op: value.slice(6) as MouseOp, amount: 1, x: 0, y: 0 };
  const [kind, op] = value.split(":");
  if (kind === "spotify") return { type: "spotify", op: op as SpotifyOp };
  if (kind === "discord") return { type: "discord", op: op as DiscordOp };
  if (kind === "orbital" && op) return { type: "orbital", show: op as OrbitalCount };
  if (kind === "timer") return { type: "timer", op: op === "reset" ? "reset" : "toggle", mode: "countdown", minutes: 25, pause: 5 };
  if (kind === "pc_status") return { type: "pc_status", metric: (op as PcMetric) ?? "cpu" };
  if (kind === "open_settings") return { type: "open_settings", page: op as SettingsPage };
  if (kind === "window" || kind === "front") return { type: "window", op: op as WindowOp, path: "", name: "", front: kind === "front" };
  const type = value as ActionType;
  switch (type) {
    case "spotify":
      return { type, op: "shuffle" };
    case "discord":
      return { type, op: "mute" };
    case "orbital":
      return { type, show: "pull_requests" };
    case "now_playing":
      return { type, cover_only: false };
    // la presa si sceglie: non se ne indovina una
    case "tapo":
      return { type, op: "toggle", plug: "", name: "", watts: false };
    case "open_folder":
      return { type, folder: screen.folder_list[0]?.id ?? "" };
    case "page_goto":
      return { type, page: 1 };
    case "switch_profile":
      return { type, profile: screen.profiles.find((p) => p.id !== screen.profile)?.id ?? screen.profile };
    case "brightness":
      return { type, change: 20 };
    case "open_app":
      return { type, path: "", name: "", show_running: true };
    case "open_url":
      return { type, url: "https://", new_window: false };
    case "window":
      return { type, op: "minimize", path: "", name: "", front: false };
    case "hotkey":
      return { type, keys: [] };
    case "mouse":
      return { type, op: "click", amount: 1, x: 0, y: 0 };
    case "text":
      return { type, text: "", enter: false, paste: false };
    case "password":
      return { type, secret: "", enter: false };
    case "media":
      return { type, key: "play_pause" };
    case "play_sound":
      return { type, file: "", volume: 100, output: "", repeat: false, stop_again: false };
    case "switch_audio_output":
      return { type, outputs: [] };
    case "flow":
      return { type, steps: [] };
    case "wait":
      return { type, ms: 1000 };
    case "toggle":
      return { type, turn_on: { type: "none" }, turn_off: { type: "none" }, title: "", icon: null, color: "#13502F" };
    case "open_settings":
      return { type, page: "home" };
    case "timer":
      return { type, op: "toggle", mode: "countdown", minutes: 25, pause: 5 };
    case "pc_status":
      return { type, metric: "cpu" };
    case "web_request":
      return { type, method: "get", url: "https://" };
    case "server_status":
      return { type, url: "https://" };
    default:
      return { type };
  }
}
