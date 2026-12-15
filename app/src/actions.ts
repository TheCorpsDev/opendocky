import cameraPicture from "./assets/discord-camera.png";
import deafenPicture from "./assets/discord-deafen.png";
import mutePicture from "./assets/discord-mute.png";
import type { Action, DiscordOp, MouseOp, OrbitalCount, PluginId, Rotate, Screen, SettingsPage, SpotifyOp, WindowOp } from "./types";

export type ActionType = Action["type"];

export interface Entry {
  /** Assente per le voci che si possono solo girare (volume sulle manopole). */
  type?: ActionType;
  /** Per le azioni sulle finestre, sul mouse, di Spotify, di Discord e di Orbital: ognuna ha la sua voce. */
  op?: WindowOp | MouseOp | SpotifyOp | DiscordOp | OrbitalCount;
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
  label: string;
  /** Il nome sulla scheda, se diverso da quello nel menu. */
  name?: string;
  desc?: string;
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
  group: string;
  /** Il plugin che porta queste azioni: spento, escono dal catalogo. */
  plugin?: PluginId;
  entries: Entry[];
}

export const CATALOGUE: Group[] = [
  {
    group: "Sistema",
    entries: [
      { type: "open_app", label: "Apri app o file", desc: "Dall'elenco delle app; se è aperta la porta avanti", icon: "openapp", color: GREY },
      { type: "open_url", label: "Sito web", desc: "Nel browser predefinito", icon: "globe", color: BLUE },
      { type: "hotkey", label: "Scorciatoia", desc: "Registrala premendola", icon: "shortcut", color: GREY },
      { type: "text", label: "Scrivi un testo", desc: "Un testo salvato", icon: "pencil", color: GREY },
      { type: "password", label: "Scrivi una password", desc: "Cifrata sul PC, mai in chiaro", icon: "password", color: "#3A2430" },
      { type: "toggle", label: "Interruttore", desc: "Due azioni alternate, con un aspetto da acceso", icon: "switch", color: GREY, lcd: true },
      { type: "flow", label: "Flusso di azioni", desc: "Più passaggi in ordine, anche con attese", icon: "flow", color: GREY },
    ],
  },
  {
    group: "Audio",
    entries: [
      { rotate: "volume_master", cardOnly: true, label: "Volume generale", desc: "Si regola girando una manopola", icon: "speaker", color: "#3B4256" },
      { rotate: "volume_app", cardOnly: true, label: "Volume di un'app", desc: "Una o più app, in ordine di priorità", icon: "sliders", color: "#1F6B45" },
      { type: "mute", label: "Muto", desc: "Toglie e rimette l'audio", icon: "speakerx", color: RED },
      { type: "microphone", label: "Microfono", desc: "Muto con lo stato sempre visibile", icon: "mic", color: "#1E7A4E" },
      { type: "switch_audio_output", label: "Cambia uscita audio", name: "Cambia uscita", desc: "Cuffie, casse, monitor", icon: "outswitch", color: "#B5654F" },
      { type: "play_sound", label: "Riproduci suono", desc: "Un file audio del computer", icon: "play", color: "#6B3FA0" },
      { type: "stop_sounds", label: "Ferma i suoni", desc: "Quelli avviati dai tasti", icon: "stopall", color: RED },
    ],
  },
  {
    group: "Media",
    entries: [
      { type: "now_playing", label: "In ascolto", desc: "Copertina e titolo del brano; premendolo, play/pausa", icon: "music", color: "#14171D", lcd: true },
      { type: "media", key: "play_pause", cardOnly: true, label: "Play / Pausa", desc: "Qualsiasi player", icon: "playpause", color: GREY },
      { type: "media", key: "next", cardOnly: true, label: "Successivo", desc: "Il brano dopo", icon: "next", color: GREY },
      { type: "media", key: "previous", cardOnly: true, label: "Precedente", desc: "Il brano prima", icon: "prev", color: GREY },
      { type: "media", label: "Tasto multimediale", desc: "Volume su e giù, stop, muto", icon: "mediakey", color: GREY },
    ],
  },
  {
    group: "Spotify",
    plugin: "spotify",
    entries: [
      { type: "spotify", op: "shuffle", label: "Casuale di Spotify", name: "Casuale", desc: "La riproduzione casuale, con lo stato sul tasto", icon: "shuffle", color: "#14502A" },
      { type: "spotify", op: "repeat", label: "Ripeti di Spotify", name: "Ripeti", desc: "Spento, tutto o questo brano, con lo stato sul tasto", icon: "rotate", color: "#14502A" },
      { type: "spotify", op: "like", label: "Mi piace su Spotify", name: "Mi piace", desc: "Salva il brano in ascolto (o lo toglie, se c'era già)", icon: "heart", color: "#14502A" },
      { type: "spotify", op: "back", label: "Indietro 15 secondi", name: "-15 s", desc: "Nel brano di Spotify; anche su una manopola", icon: "undo", color: "#14502A" },
      { type: "spotify", op: "forward", label: "Avanti 15 secondi", name: "+15 s", desc: "Nel brano di Spotify; anche su una manopola", icon: "redo", color: "#14502A" },
      { type: "spotify", op: "playlists", label: "Le mie playlist", name: "Mie playlist", desc: "Apre Spotify sulla tua sezione playlist", icon: "music", color: "#14502A" },
      { type: "spotify", op: "open", label: "Playlist di Spotify", name: "Playlist", desc: "Apre una playlist, un album o un artista", icon: "list", color: "#14502A" },
    ],
  },
  {
    group: "Discord",
    plugin: "discord",
    entries: [
      { type: "discord", op: "mute", label: "Muto di Discord", name: "Muto", desc: "Preme la scorciatoia di Discord per il microfono", icon: "discordmic", color: "#5865F2", picture: mutePicture },
      { type: "discord", op: "deafen", label: "Audio di Discord", name: "Audio", desc: "Non senti più nessuno, e viceversa", icon: "discorddeaf", color: "#5865F2", picture: deafenPicture },
      { type: "discord", op: "camera", label: "Webcam di Discord", name: "Webcam", desc: "Accende o spegne la webcam, con la scorciatoia scelta nel plugin", icon: "discordcam", color: "#5865F2", picture: cameraPicture },
    ],
  },
  {
    group: "Claude Code",
    plugin: "claude",
    entries: [{ type: "claude", label: "Sessioni di Claude", desc: "Quante lavorano e quante ti aspettano; premendolo le segni come viste", icon: "claude", color: "#C2603C", lcd: true }],
  },
  {
    group: "Orbital",
    plugin: "orbital",
    entries: [
      { type: "orbital", op: "pull_requests", label: "PR aperte di Orbital", name: "PR aperte", desc: "Le pull request aperte, senza quelle di Dependabot; premendolo apre Orbital", icon: "branch", color: "#2346D6", lcd: true },
      { type: "orbital", op: "checks", label: "Controlli falliti di Orbital", name: "Controlli falliti", desc: "Workflow falliti su main e pull request con i controlli rossi", icon: "shield", color: "#2346D6", lcd: true },
      { type: "orbital", op: "dependabot", label: "Dependabot di Orbital", name: "Dependabot", desc: "Le pull request di Dependabot aperte", icon: "box", color: "#2346D6", lcd: true },
      { type: "orbital", op: "tasks", label: "Task di Orbital", name: "Task", desc: "I task da fare e in corso", icon: "list", color: "#2346D6", lcd: true },
    ],
  },
  {
    group: "Mouse",
    entries: [
      { rotate: "actions", cardOnly: true, label: "Scorrimento", desc: "Girando una manopola scorri la pagina", icon: "scroll", color: GREY },
      { type: "mouse", op: "click", label: "Clic", desc: "Dove si trova il puntatore", icon: "click", color: GREY },
      { type: "mouse", op: "right_click", label: "Clic destro", desc: "Apre il menu", icon: "rclick", color: GREY },
      { type: "mouse", op: "middle_click", label: "Clic centrale", desc: "Quello della rotella", icon: "mclick", color: GREY },
      { type: "mouse", op: "double_click", label: "Doppio clic", desc: "Due clic di fila", icon: "dclick", color: GREY },
      { type: "mouse", op: "wheel_up", label: "Rotella su", desc: "Scorre in alto", icon: "wheelup", color: GREY },
      { type: "mouse", op: "wheel_down", label: "Rotella giù", desc: "Scorre in basso", icon: "wheeldown", color: GREY },
      { type: "mouse", op: "move", label: "Sposta il puntatore", desc: "Di quanti punti vuoi", icon: "pointer", color: GREY },
    ],
  },
  {
    group: "Navigazione",
    entries: [
      { type: "open_folder", label: "Apri cartella", name: "Nuova cartella", desc: "Altri 6 tasti dentro un tasto", icon: "folder", color: "#C99A2E" },
      { type: "back", label: "Torna indietro", desc: "Esce dalla cartella", icon: "back", color: GREY },
      { type: "page_previous", label: "Pagina precedente", icon: "pageprev", color: GREY },
      { type: "page_next", label: "Pagina successiva", icon: "pagenext", color: GREY },
      { type: "page_goto", label: "Vai alla pagina", desc: "Salta a una pagina precisa", icon: "goto", color: GREY },
      { type: "page_indicator", label: "Indicatore pagina", desc: "Il tasto mostra a che pagina sei, es. 2/3", icon: "pages", color: GREY, lcd: true },
      { type: "clock", label: "Orologio", desc: "Ora e data sul tasto; un titolo prende il posto della data", icon: "clock", color: "#14171D", lcd: true },
      { type: "switch_profile", label: "Cambia profilo", desc: "Passa a un altro profilo", icon: "profiles", color: GREY },
      { type: "brightness", rotate: "brightness", label: "Luminosità display", desc: "Dei tasti del dispositivo", icon: "sun", color: "#8A6A1F" },
      { type: "screen_off", label: "Spegni i display", desc: "Si riaccendono al primo tocco", icon: "power", color: "#14171D" },
    ],
  },
  {
    group: "Finestra dell'app",
    entries: [
      { type: "window", op: "minimize", label: "Riduci a icona", name: "Riduci a icona", desc: "Dell'app che il tasto apre", icon: "wmin", color: GREY },
      { type: "window", op: "toggle_maximize", label: "Ingrandisci / riduci", name: "Ingrandisci / riduci", desc: "Dell'app che il tasto apre", icon: "wmax", color: GREY },
      { type: "window", op: "close", label: "Chiudi la finestra", name: "Chiudi la finestra", desc: "Dell'app che il tasto apre", icon: "wclose", color: RED },
      { type: "window", op: "close_app", label: "Chiudi tutte le finestre dell'app", name: "Chiudi tutte le finestre", desc: "Dell'app che il tasto apre", icon: "wcloseall", color: RED },
    ],
  },
  {
    group: "Finestra in primo piano",
    entries: [
      { type: "window", front: true, op: "minimize", label: "Riduci a icona", desc: "Di quella che hai davanti", icon: "fmin", color: GREY },
      { type: "window", front: true, op: "toggle_maximize", label: "Ingrandisci / riduci", desc: "Di quella che hai davanti", icon: "fmax", color: GREY },
      { type: "window", front: true, op: "close", label: "Chiudi la finestra", desc: "Di quella che hai davanti", icon: "fclose", color: RED },
      { type: "window", front: true, op: "close_app", label: "Chiudi tutte le finestre", desc: "Di quella che hai davanti", icon: "fcloseall", color: RED },
    ],
  },
  {
    group: "Impostazioni di Windows",
    plugin: "windows",
    entries: [
      { type: "open_settings", page: "home", label: "Pagina iniziale", icon: "gear", color: BLUE },
      { type: "open_settings", page: "system", label: "Sistema", icon: "laptop", color: BLUE },
      { type: "open_settings", page: "display", label: "Schermo", icon: "monitor", color: BLUE },
      { type: "open_settings", page: "sound", label: "Audio", icon: "wave", color: BLUE },
      { type: "open_mixer", label: "Mixer volume", desc: "Il volume di ogni app", icon: "mixer", color: BLUE },
      { type: "open_settings", page: "bluetooth", label: "Bluetooth e dispositivi", icon: "bluetooth", color: BLUE },
      { type: "open_settings", page: "network", label: "Rete e Internet", icon: "wifi", color: BLUE },
      { type: "open_settings", page: "personalization", label: "Personalizzazione", icon: "brush", color: BLUE },
      { type: "open_settings", page: "apps", label: "App", icon: "apps", color: BLUE },
      { type: "open_settings", page: "accounts", label: "Account", icon: "user", color: BLUE },
      { type: "open_settings", page: "time", label: "Data/ora e lingua", icon: "datetime", color: BLUE },
      { type: "open_settings", page: "gaming", label: "Giochi", icon: "gamepad", color: BLUE },
      { type: "open_settings", page: "accessibility", label: "Accessibilità", icon: "accessibility", color: BLUE },
      { type: "open_settings", page: "privacy", label: "Privacy e sicurezza", icon: "shield", color: BLUE },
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
  return action.type === "mouse" || action.type === "open_settings" || action.type === "spotify" || action.type === "discord" ? entryValue(action) : action.type;
}

export const MEDIA: [string, string][] = [
  ["play_pause", "Play/Pausa"],
  ["next", "Brano successivo"],
  ["previous", "Brano precedente"],
  ["stop", "Stop"],
  ["volume_up", "Volume su"],
  ["volume_down", "Volume giù"],
  ["mute", "Muto"],
];

/** L'azione appena scelta dall'elenco, con valori di partenza validi. */
export function fresh(value: string, screen: Screen): Action {
  if (value.startsWith("mouse:")) return { type: "mouse", op: value.slice(6) as MouseOp, amount: 1, x: 0, y: 0 };
  const [kind, op] = value.split(":");
  if (kind === "spotify") return { type: "spotify", op: op as SpotifyOp };
  if (kind === "discord") return { type: "discord", op: op as DiscordOp };
  if (kind === "orbital" && op) return { type: "orbital", show: op as OrbitalCount };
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
    case "open_folder":
      return { type, folder: screen.folder_list[0]?.id ?? "" };
    case "page_goto":
      return { type, page: 1 };
    case "switch_profile":
      return { type, profile: screen.profiles.find((p) => p.id !== screen.profile)?.id ?? screen.profile };
    case "brightness":
      return { type, change: 20 };
    case "open_app":
      return { type, path: "", name: "" };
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
    default:
      return { type };
  }
}
