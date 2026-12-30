// Rispecchiano le strutture Rust (opendocky-core::view e opendocky-engine).

export interface ProfileEntry {
  id: string;
  name: string;
  app: string | null;
  app_name: string | null;
  auto: boolean;
  pages: number;
  /** L'icona scelta o l'immagine propria (data URI); senza, è automatica. */
  icon: string | null;
  image: string | null;
}

export type SpotifyOp = "shuffle" | "repeat" | "like" | "forward" | "back" | "open" | "playlists";

/** Cosa conta un tasto di Orbital. */
export type OrbitalCount = "pull_requests" | "checks" | "dependabot" | "tasks";

/** Cosa mostrano i display dopo un po' che il dispositivo non si tocca. */
export type Screensaver = { kind: "never" } | { kind: "clock" } | { kind: "image"; image: string } | { kind: "dark" };

export type PluginId = "spotify" | "discord" | "orbital" | "claude" | "tapo" | "windows";
export type TapoOp = "toggle" | "on" | "off";
export interface TapoPlug {
  /** Il MAC: non cambia con l'indirizzo. */
  id: string;
  name: string;
  model: string;
  ip: string;
}
export type DiscordOp = "mute" | "deafen" | "camera";

export interface Screen {
  profile: string;
  profiles: ProfileEntry[];
  /** Il profilo di sistema: si usa quando davanti non c'è un'app con un suo profilo. */
  default_profile: string;
  sleep_when_locked: boolean;
  popup_over_games: boolean;
  /** La colonna delle azioni a destra è aperta. */
  actions_open: boolean;
  tour_seen: boolean;
  check_updates: boolean;
  /** La lingua in uso. */
  lang: "it" | "en";
  /** La scelta fatta: vuota = quella di Windows. */
  language: "" | "it" | "en";
  page: number;
  pages: number;
  /** Per ogni pagina della cartella aperta, o del profilo, i colori dei suoi 6 tasti. */
  page_colors: string[][];
  /** Tra le stesse, quelle senza più posti liberi. */
  full_pages: number[];
  /** Dentro una cartella: la pagina a cui si torna uscendo non ha più posti liberi. */
  outside_full: boolean;
  wall: string | null;
  /** Le cartelle aperte, dalla più esterna. */
  folders: (FolderAt & { name: string })[];
  location: Location;
  can_undo: boolean;
  can_redo: boolean;
  keys: KeyView[];
  buttons: Control[];
  knobs: Control[];
  folder_list: { id: string; name: string }[];
  brightness: number;
  dark: boolean;
  picture: boolean;
  screen_off_image: string | null;
  screensaver: Screensaver;
  screensaver_minutes: number;
  orbital_url: string;
  orbital_connected: boolean;
  tapo_email: string;
  tapo_connected: boolean;
  tapo_plugs: TapoPlug[];
  plugins_off: PluginId[];
  discord_mute: string[];
  discord_deafen: string[];
  discord_camera: string[];
  off_preview: string[];
}

export interface KeyView {
  title: string;
  image: string;
  title_position: TitlePosition;
  hide_badge: boolean;
  icon: string | null;
  color: string | null;
  has_image: boolean;
  image_name: string | null;
  image_fit: ImageFit;
  image_size: number;
  press: Action;
  double: Action | null;
  hold: Action | null;
  folder: string | null;
  /** Quella cartella non ha più posti liberi. */
  folder_room: "free" | "new_page" | "full";
  action: string;
  /** In parole, cosa fa ogni gesto: tocco, doppio tocco, pressione lunga. */
  texts: [string, string, string];
}

export type TitlePosition = "top" | "bottom" | "hidden";
export type ImageFit = "contain" | "fill";

/** Una cartella aperta e la sua pagina in vista, contata da 0. */
export interface FolderAt {
  id: string;
  page: number;
}

export interface Location {
  profile: string;
  page: number;
  folder: FolderAt | null;
}

export type MouseOp = "click" | "right_click" | "middle_click" | "double_click" | "wheel_up" | "wheel_down" | "move";
/** Le pagine delle Impostazioni di Windows. */
export type SettingsPage = "home" | "system" | "display" | "sound" | "bluetooth" | "network" | "personalization" | "apps" | "accounts" | "time" | "gaming" | "accessibility" | "privacy" | "update";

/** Cosa fa il tasto al timer: avvia/ferma, o azzera. */
export type TimerOp = "toggle" | "reset";
export type PcMetric = "cpu" | "ram" | "disk" | "network";
export type TimerMode = "countdown" | "pomodoro";

export type WindowOp = "minimize" | "maximize" | "restore" | "toggle_maximize" | "close" | "close_app";

export type Action =
  | { type: "none" | "back" | "page_previous" | "page_next" | "screen_off" | "mute" | "microphone" | "stop_sounds" }
  | { type: "open_folder"; folder: string }
  | { type: "page_goto"; page: number }
  | { type: "page_indicator" }
  | { type: "clock" }
  /** Un timer sul tasto; `minutes` è la durata (o il lavoro), `pause` quella del Pomodoro, `sound` un file da suonare alla fine. */
  | { type: "pc_status"; metric: PcMetric }
  | { type: "web_request"; method: "get" | "post"; url: string; body?: string; auth?: string }
  | { type: "server_status"; url: string; auth?: string }
  | { type: "timer"; op: TimerOp; mode: TimerMode; minutes: number; pause: number; sound?: string }
  /** Un comando di Spotify; `link` è la playlist da aprire. */
  | { type: "spotify"; op: SpotifyOp; link?: string }
  /** Le sessioni di Claude Code: chi lavora e chi aspetta. */
  | { type: "claude" }
  /** Accende o spegne una presa Tapo; `plug` è il suo MAC, vuoto se è ancora da scegliere. */
  | { type: "tapo"; op: TapoOp; plug: string; name: string; watts: boolean }
  | { type: "discord"; op: DiscordOp }
  /** Un conteggio di Orbital; premendolo si apre la sua pagina. */
  | { type: "orbital"; show: OrbitalCount }
  /** Il brano in ascolto; `cover_only`: solo la copertina. */
  | { type: "now_playing"; cover_only: boolean }
  | { type: "flow"; steps: Action[] }
  | { type: "wait"; ms: number }
  | { type: "toggle"; turn_on: Action; turn_off: Action; title: string; icon: string | null; color: string | null }
  | { type: "switch_profile"; profile: string }
  | { type: "brightness"; change: number; value?: number | null }
  | { type: "open_app"; path: string; name: string; show_running?: boolean }
  | { type: "open_url"; url: string; new_window: boolean }
  | { type: "window"; op: WindowOp; path: string; name: string; front: boolean }
  | { type: "hotkey"; keys: string[] }
  | { type: "mouse"; op: MouseOp; amount: number; x: number; y: number }
  | { type: "text"; text: string; enter: boolean; paste?: boolean }
  | { type: "password"; secret: string; enter: boolean }
  | { type: "media"; key: string }
  | { type: "play_sound"; file: string; volume: number; output?: string; repeat: boolean; stop_again: boolean }
  /** `icons`: icona scelta per un'uscita; le altre hanno quella del loro genere. */
  | { type: "switch_audio_output"; outputs: string[]; icons?: Record<string, string> }
  | { type: "open_mixer" }
  | { type: "open_task_manager" }
  | { type: "open_settings"; page: SettingsPage };

export type Gesture = "tap" | "double" | "hold";

/** Un'app di cui una manopola regola il volume. `path` è vuoto per quelle scritte a mano. */
export interface AppRef {
  name: string;
  path: string;
}

export type Rotate =
  | { type: "none" | "volume_master" | "brightness" }
  | { type: "volume_app"; apps: AppRef[] }
  /** Un'azione per scatto: una a sinistra, una a destra. */
  | { type: "actions"; left: Action; right: Action };

export type Target = { kind: "key" | "button" | "knob"; index: number };

export type Change =
  | { field: "title"; value: string }
  | { field: "title_position"; value: TitlePosition }
  | { field: "hide_badge"; value: boolean }
  | { field: "icon"; value: string | null }
  | { field: "color"; value: string | null }
  | { field: "image"; value: string | null }
  | { field: "image_fit"; value: ImageFit }
  | { field: "image_size"; value: number }
  | { field: "clear" }
  | { field: "action"; value: { trigger: Gesture; action: Action } }
  | { field: "assign"; value: { trigger: Gesture; action: Action; title: string | null; image: string | null } }
  | { field: "rotate"; value: Rotate }
  | { field: "dressed"; value: { trigger: Gesture; action: Action; icon: string; color: string } }
  | { field: "app_volume"; value: { apps: AppRef[]; title: string | null; image: string | null } }
  | { field: "step"; value: number }
  | { field: "acceleration"; value: boolean }
  | { field: "popup"; value: boolean }
  | { field: "local"; value: boolean };

export type Command =
  | { type: "edit"; at: Location; target: Target; change: Change }
  | { type: "undo" }
  /** Con `folder`, qui e sotto, le pagine sono quelle della cartella. */
  | { type: "add_page"; profile: string; folder: string | null }
  | { type: "new_profile"; name: string }
  | { type: "duplicate_profile"; profile: string }
  | { type: "rename_profile"; profile: string; name: string }
  | { type: "set_profile_app"; profile: string; app: string | null; name: string | null }
  | { type: "set_profile_look"; profile: string; icon: string | null; image: string | null }
  | { type: "set_default_profile"; profile: string }
  | { type: "move_profile"; profile: string; to: number }
  | { type: "swap"; at: Location; a: Target; b: Target }
  /** Un tasto in un'altra pagina (da 0) del profilo o della stessa cartella; `to: null` = in una nuova; con `slot` i due si scambiano. */
  | { type: "move_key"; at: Location; key: number; to: number | null; slot: number | null }
  | { type: "take_out"; at: Location; key: number; folder: string | null; to: number | null; slot: number | null }
  | { type: "put_in_folder"; at: Location; key: number; folder: string }
  | { type: "set_wall"; at: Location; wall: string | null }
  | { type: "set_popup_over_games"; on: boolean }
  | { type: "set_actions_open"; on: boolean }
  | { type: "set_tour_seen"; on: boolean }
  | { type: "set_check_updates"; on: boolean }
  | { type: "set_language"; language: "" | "it" | "en" }
  | { type: "set_screen_off_image"; image: string | null }
  | { type: "set_screensaver"; screensaver: Screensaver; minutes: number }
  | { type: "try_screensaver" }
  | { type: "set_orbital"; url: string; key: string | null }
  | { type: "set_tapo"; email: string; password: string | null }
  | { type: "set_tapo_plugs"; plugs: TapoPlug[] }
  | { type: "set_plugin"; plugin: PluginId; on: boolean }
  | { type: "set_discord"; op: DiscordOp; keys: string[] }
  | { type: "remove_profile"; profile: string }
  | { type: "move_page"; profile: string; folder: string | null; from: number; to: number }
  | { type: "remove_page"; profile: string; folder: string | null; page: number }
  | { type: "set_profile_auto"; profile: string; on: boolean }
  | { type: "try_flow"; steps: Action[] }
  | { type: "set_sleep_when_locked"; on: boolean }
  | { type: "new_folder"; at: Location; target: Target; trigger: Gesture }
  | { type: "rename_folder"; profile: string; folder: string; name: string }
  | { type: "remove_folder"; profile: string; folder: string }
  | { type: "redo" }
  | { type: "brightness"; value: number }
  | { type: "goto"; profile: string; page: number; folders: FolderAt[] }
  | { type: "press"; target: Target }
  | { type: "dial"; knob: number; percent: number }
  | { type: "turn"; knob: number; direction: number };

/** Un volume o la luminosità appena cambiati. */
export interface Level {
  knob: number | null;
  name: string;
  percent: number;
  muted: boolean;
  missing: boolean;
  /** Sotto questo valore non si scende. */
  min: number;
}

export interface Control {
  title: string;
  icon: string | null;
  color: string;
  color_name: string | null;
  image: string | null;
  image_tile: boolean;
  image_name: string | null;
  icon_name: string | null;
  press: Action;
  double: Action | null;
  hold: Action | null;
  rotate: Rotate;
  step: number;
  acceleration: boolean;
  popup: boolean;
  local: boolean;
  action: string;
  /** In parole, cosa fa ogni gesto: tocco, doppio tocco, pressione lunga. */
  texts: [string, string, string];
}

export interface Status {
  connected: boolean;
  message: string;
}

export interface InputNote {
  control: "key" | "button" | "knob";
  index: number;
  event: "down" | "up" | "turn";
  direction: number;
}

export type EngineEvent =
  | ({ type: "screen" } & Screen)
  | ({ type: "status" } & Status)
  | ({ type: "input" } & InputNote)
  | ({ type: "log" } & LogLine)
  | ({ type: "level" } & Level)
  | { type: "dials"; levels: Level[] }
  | { type: "turned"; knob: number; points: number };

export interface Snapshot {
  screen: Screen | null;
  status: Status;
  log: LogLine[];
}

/** Una riga del registro eventi; `at` in millisecondi dal 1970. */
export interface LogLine {
  at: number;
  text: string;
}
