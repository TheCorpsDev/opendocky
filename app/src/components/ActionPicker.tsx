import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { useContext, useEffect, useState } from "react";
import { entryOf } from "../actions";
import { useDrag } from "../useDrag";
import { DropZone, Icons, type Into } from "./drop";
import { fill } from "../fill";

import { CATALOGUE, choice, entryValue, fresh, MEDIA, pluginOf, turnable } from "../actions";
import { pluginName } from "../plugins";
import type { Action, Screen } from "../types";
import { send } from "../commands";
import { AppChooser } from "./AppChooser";
import { COLORS } from "./Appearance";
import { PasswordInput } from "./PasswordInput";
import { ColorPicker } from "./ColorPicker";
import { Draft } from "./Draft";
import { SpotifyLink } from "./SpotifyLink";
import { Segments } from "./Appearance";
import { Icon, IconGrid, Select } from "./kit";
import { locale, t } from "../i18n";

interface Props {
  label: string;
  action: Action;
  screen: Screen;
  onChange: (action: Action) => void;
  /** Azione insieme a nome e logo: solo per il gesto principale. */
  onAssign?: (action: Action, title: string, image: string | null) => void;
  /** Il tasto non ha un nome né un'immagine suoi: si possono riempire da soli. */
  bare?: boolean;
  folders: FolderControls;
  /** L'app che questo controllo apre, se ne apre una: su quella agiscono le azioni sulla finestra. */
  app?: string;
  /** È il tocco di un tasto con il display: valgono anche le voci che lo usano. */
  lcd?: boolean;
  /** Dentro un'altra azione (interruttore): niente cartelle né voci da tasto. */
  nested?: boolean;
  /** Passaggio di un flusso: niente altri flussi. */
  step?: boolean;
  /** Solo questi tipi di azione (scatti di una manopola). */
  only?: string[];
  /** La scelta si vede già nella riga sopra: qui restano le sue impostazioni. */
  quiet?: boolean;
}

export interface FolderControls {
  /** Cartella nuova, aperta da questo gesto. */
  create: () => void;
  open: (folder: string) => void;
  rename: (folder: string, name: string) => void;
  remove: (folder: string) => void;
}

export function ActionPicker({ label, action, screen, onChange, onAssign, bare, folders, app, lcd, nested, step, only, quiet }: Props) {
  const icons = useContext(Icons);
  const now = entryOf(action);
  const into: Into = {
    accepts: (e) => !!e.type && e.type !== "open_folder" && !e.soon && !(step && e.type === "flow") && !(nested && (e.type === "toggle" || e.type === "flow")) && !(only && (!only.includes(e.type) || !turnable(e))) && (lcd || !e.lcd || e.type === action.type),
    put: (e) => onChange(e.key ? { type: "media", key: e.key } : fresh(entryValue(e), screen)),
  };
  const soon = CATALOGUE.flatMap((g) => g.entries).find((e) => e.type === action.type)?.soon;
  const plugin = pluginOf(action);
  const off = plugin && screen.plugins_off.includes(plugin) ? plugin : null;
  return (
    <div className="field block">
      {!quiet && !step && <span>{label}</span>}
      {!quiet && (
        <DropZone into={into} className="slot">
          <div className="slot-pick">
            <span className="gi">{now && <svg viewBox="0 0 24 24" dangerouslySetInnerHTML={{ __html: icons.get(now.icon) ?? "" }} />}</span>
            <span className="text">
              <span className={`gv${action.type === "none" ? " empty" : ""}`}>{action.type === "none" ? t("Drop an action here") : now ? t(now.name ?? now.label) : action.type}</span>
            </span>
          </div>
          {action.type !== "none" && (
            <button type="button" className="slot-clear" aria-label={t("Remove: {0}", label)} title={t("Remove")} onClick={() => onChange({ type: "none" })}>
              ×
            </button>
          )}
        </DropZone>
      )}
      {off && <p className="note">{t("The {0} plugin is off: this action will not run until you turn it back on in “Plugins”.", t(pluginName(off)))}</p>}
      <Settings key={choice(action)} action={action} screen={screen} onChange={onChange} onAssign={onAssign} bare={bare} folders={folders} app={app} only={only} />
      {soon && <small className="muted">{t("It is saved already, but it will run in a later phase.")}</small>}
    </div>
  );
}

/** I valori propri di ogni azione. */
function Settings({ action, screen, onChange, onAssign, bare, folders, app, only }: Omit<Props, "label">) {
  switch (action.type) {
    case "flow":
      return <Flow action={action} screen={screen} onChange={onChange} folders={folders} app={app} />;
    case "toggle":
      return <Toggle action={action} screen={screen} onChange={onChange} folders={folders} app={app} />;
    case "spotify": {
      const note = {
        shuffle: t("Like the Spotify button: off, shuffle, smart shuffle. Without opening it; if it is closed next to the clock it only switches on or off."),
        repeat: t("Each press: off, all, this track. Without opening Spotify."),
        like: t("Spotify comes to the front for an instant and then you are back where you were. If the track was already one of your liked songs, it removes it."),
        back: t("Without opening Spotify."),
        forward: t("Without opening Spotify."),
        open: t("Paste the link you got with “Share”: playlist, album, artist or podcast. Spotify opens there."),
        playlists: t("Brings Spotify to the front (opens it if closed) on your playlists section."),
      }[action.op];
      return (
        <>
          {action.op === "open" && <SpotifyLink action={action} bare={bare} onChange={onChange} onAssign={onAssign} />}
          <p className="note">{note}</p>
        </>
      );
    }
    case "discord":
      return <p className="note">{t("Presses the Discord shortcut (the default one or yours, chosen in “Plugins”). The key does not show the state.")}</p>;
    case "tapo":
      if (!screen.tapo_plugs.length) return <p className="note">{t("No plugs yet: connect your TP-Link account in “Plugins”, under “Tapo”.")}</p>;
      return (
        <>
          <label className="field">
            <span>{t("Plug")}</span>
            <Select value={action.plug} onChange={(e) => onChange({ ...action, plug: e.target.value, name: screen.tapo_plugs.find((p) => p.id === e.target.value)?.name ?? "" })}>
              <option value="">{t("Choose a plug")}</option>
              {screen.tapo_plugs.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name || p.model}
                </option>
              ))}
            </Select>
          </label>
          <Segments
            options={[
              ["toggle", t("On / off")],
              ["on", t("Turn on")],
              ["off", t("Turn off")],
            ]}
            value={action.op}
            onChange={(op) => onChange({ ...action, op })}
          />
          <label className="check">
            <input type="checkbox" checked={action.watts} onChange={(e) => onChange({ ...action, watts: e.target.checked })} />
            <span>{t("Show the watts on the key, if the plug measures them")}</span>
          </label>
        </>
      );
    case "claude":
      return (
        <p className="note">
          {t("How many Claude Code sessions are working and how many are waiting for you, because they finished or ask for a permission. Pressing the key marks the waiting ones as seen. Claude Code needs a small command to connect: how to do it is in “Plugins”, under “Claude Code”.")}
        </p>
      );
    case "orbital":
      return (
        <>
          <p className="note">
            {
              {
                pull_requests: t("The open pull requests, without Dependabot's."),
                checks: t("The workflows whose last run on main failed, plus the pull requests with failed checks."),
                dependabot: t("The open Dependabot pull requests."),
                tasks: t("The tasks to do and in progress."),
              }[action.show]
            }{" "}
            {t("Pressing the key opens Orbital.")}
            {!screen.orbital_connected && t(" Orbital is not connected yet: do it in “Plugins”.")}
          </p>
        </>
      );
    case "now_playing":
      return (
        <>
          <Segments
            options={[
              ["full", t("Title and artist")],
              ["cover", t("Cover only")],
            ]}
            value={action.cover_only ? "cover" : "full"}
            onChange={(look) => onChange({ ...action, cover_only: look === "cover" })}
          />
          <p className="note">{t("Shows what is playing on the PC (Spotify, browsers, video players). Pressing the key pauses or resumes.")}</p>
        </>
      );
    case "open_folder": {
      const current = screen.folder_list.find((f) => f.id === action.folder);
      return (
        <>
          <Select aria-label={t("Folder")} value={action.folder} onChange={(e) => onChange({ ...action, folder: e.target.value })}>
            {screen.folder_list.map((f) => (
              <option key={f.id} value={f.id}>
                {f.name}
              </option>
            ))}
          </Select>
          {current && (
            // la chiave: cambiando cartella, quello che si stava scrivendo resta alla precedente
            <label key={current.id} className="named">
              {t("Name")}
              <Draft label={t("Folder name")} required maxLength={40} value={current.name} onCommit={(name) => folders.rename(current.id, name)} />
            </label>
          )}
          <div className="row">
            <button type="button" className="btn" disabled={!current || screen.location.folder?.id === current.id} onClick={() => folders.open(action.folder)}>
              {t("Open")}
            </button>
            <button type="button" className="btn" onClick={folders.create}>
              {t("New")}
            </button>
            <button type="button" className="btn danger" disabled={!current} title={t("Delete the folder and its keys (Ctrl+Z brings it back)")} onClick={() => folders.remove(action.folder)}>
              {t("Delete folder")}
            </button>
          </div>
        </>
      );
    }
    case "page_goto":
      return (
        <Select aria-label={t("Page")} value={action.page} onChange={(e) => onChange({ ...action, page: Number(e.target.value) })}>
          {Array.from({ length: Math.max(screen.pages, action.page) }, (_, i) => (
            <option key={i} value={i + 1}>
              {t("Page {0}", i + 1)}
            </option>
          ))}
        </Select>
      );
    case "switch_profile":
      return (
        <Select aria-label={t("Profile")} value={action.profile} onChange={(e) => onChange({ ...action, profile: e.target.value })}>
          {screen.profiles.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </Select>
      );
    case "brightness": {
      const fixed = action.value ?? null;
      const pick = (v: string) =>
        onChange(v.startsWith("=") ? { type: "brightness", change: action.change, value: Number(v.slice(1)) } : { type: "brightness", change: Number(v) });
      return (
        <Select aria-label={t("By how much")} value={fixed === null ? action.change : `=${fixed}`} onChange={(e) => pick(e.target.value)}>
          {[...new Set([-30, -20, -10, 10, 20, 30, action.change])].sort((a, b) => a - b).map((v) => (
            <option key={v} value={v}>
              {v > 0 ? t("Raise by {0}", v) : t("Lower by {0}", -v)}
            </option>
          ))}
          {/* girando una manopola, un valore fisso non avrebbe senso */}
          {(!only || fixed !== null) &&
            [...new Set([10, 25, 50, 75, 100, ...(fixed === null ? [] : [fixed])])]
              .sort((a, b) => a - b)
              .map((v) => (
                <option key={`=${v}`} value={`=${v}`}>
                  {t("Set to {0}%", v)}
                </option>
              ))}
        </Select>
      );
    }
    case "media":
      return (
        <Select aria-label={t("Media key")} value={action.key} onChange={(e) => onChange({ ...action, key: e.target.value })}>
          {MEDIA.map(([value, name]) => (
            <option key={value} value={value}>
              {t(name)}
            </option>
          ))}
        </Select>
      );
    case "open_url":
      return (
        <>
          <Draft value={action.url} placeholder={t("https://example.com")} onCommit={(url) => onChange({ ...action, url })} />
          <label className="check">
            <input type="checkbox" checked={action.new_window} onChange={(e) => onChange({ ...action, new_window: e.target.checked })} /> {t("In a new window")}
          </label>
        </>
      );
    case "text":
      return (
        <>
          <Draft multiline value={action.text} placeholder={t("The text to type")} onCommit={(text) => onChange({ ...action, text })} />
          <label className="check">
            <input type="checkbox" checked={!!action.paste} onChange={(e) => onChange({ ...action, paste: e.target.checked })} /> {t("Paste instead of typing")}
          </label>
          <Enter checked={action.enter} onChange={(enter) => onChange({ ...action, enter })} />
        </>
      );
    case "password":
      return (
        <>
          <Password saved={!!action.secret} onSave={(secret) => onChange({ ...action, secret })} />
          <Enter checked={action.enter} onChange={(enter) => onChange({ ...action, enter })} />
        </>
      );
    case "mouse":
      if (action.op === "move")
        return (
          <div className="row">
            <NumberField label={t("Horizontal")} value={action.x} min={-5000} max={5000} onChange={(x) => onChange({ ...action, x })} />
            <NumberField label={t("Vertical")} value={action.y} min={-5000} max={5000} onChange={(y) => onChange({ ...action, y })} />
            <small className="muted">{t("points from the current position; negative = left / up")}</small>
          </div>
        );
      if (action.op === "wheel_up" || action.op === "wheel_down")
        return <NumberField label={t("Notches")} value={action.amount} min={1} max={100} onChange={(amount) => onChange({ ...action, amount })} />;
      return <small className="muted">{t("Presses where the pointer is, in any program.")}</small>;
    case "window":
      if (action.front) return <small className="muted">{t("Acts on the program you have in front at that moment.")}</small>;
      return app ? (
        <small className="muted">{t("Acts on the window of {0}, the app this control opens.", app)}</small>
      ) : (
        <small className="error">{t("This control does not open an app, so it does nothing: put “Open app” on one of its gestures, or pick an entry of “Foreground window”.")}</small>
      );
    case "open_app":
      // cambiando app si tiene la scelta del puntino
      const keep = (next: Action): Action => (next.type === "open_app" ? { ...next, show_running: !!action.show_running } : next);
      return (
        <>
          <AppChooser path={action.path} name={action.name} onChange={(next) => onChange(keep(next))} onAssign={onAssign && ((next, title, image) => onAssign(keep(next), title, image))} folders />
          <label className="check">
            <input type="checkbox" checked={!!action.show_running} onChange={(e) => onChange({ ...action, show_running: e.target.checked })} /> {t("Show a green dot when the app is open")}
          </label>
        </>
      );
    case "microphone":
      return <small className="muted">{t("Mutes the Windows default microphone; while it is muted the key turns red and says “Muted”.")}</small>;
    case "switch_audio_output":
      return <Outputs action={action} onChange={onChange} />;
    case "play_sound":
      return <Sound action={action} onChange={onChange} />;
    case "web_request":
      return (
        <>
          <Segments
            options={[
              ["get", "GET"],
              ["post", "POST"],
            ]}
            value={action.method}
            onChange={(method) => onChange({ ...action, method })}
          />
          <Draft value={action.url} placeholder={t("https://example.com/path")} onCommit={(url) => onChange({ ...action, url })} />
          {action.method === "post" && <Draft value={action.body ?? ""} placeholder={t("Body to send (optional)")} onCommit={(body) => onChange({ ...action, body })} />}
          <Password
            saved={!!action.auth}
            onSave={(auth) => onChange({ ...action, auth })}
            onClear={() => onChange({ ...action, auth: "" })}
            labels={AUTH_LABELS()}
          />
          <p className="note">{t("The key shows the answer code for two seconds. Redirects are not followed.")}</p>
        </>
      );
    case "server_status":
      return (
        <>
          <Draft whole value={action.url} placeholder={t("https://example.com")} onCommit={(url) => onChange({ ...action, url })} />
          <Password
            saved={!!action.auth}
            onSave={(auth) => onChange({ ...action, auth })}
            onClear={() => onChange({ ...action, auth: "" })}
            labels={AUTH_LABELS()}
          />
          <p className="note">{t("Checked every 30 seconds, only while the key is on screen. Green below 400, red otherwise.")}</p>
        </>
      );
    case "pc_status":
      return (
        <>
          <Segments
            options={[
              ["cpu", t("CPU")],
              ["ram", t("RAM")],
              ["disk", t("Disk")],
              ["network", t("Network")],
            ]}
            value={action.metric}
            onChange={(metric) => onChange({ ...action, metric })}
          />
          <p className="note">{t("Turns yellow above 70% and red above 90%. The disk is the one Windows is on, and the value is its activity, as in Task Manager. Pressing the key opens Task Manager (to have it start on Performance, set that as its default page in its settings).")}</p>
        </>
      );
    case "timer":
      if (action.op === "reset") return <p className="note">{t("Puts this key's timer back to the start.")}</p>;
      return (
        <>
          <Segments
            options={[
              ["countdown", t("Countdown")],
              ["pomodoro", t("Pomodoro")],
            ]}
            value={action.mode}
            onChange={(mode) => onChange({ ...action, mode })}
          />
          <NumberField label={action.mode === "pomodoro" ? t("Work (minutes)") : t("Minutes")} value={action.minutes} min={1} max={600} onChange={(minutes) => onChange({ ...action, minutes })} />
          {action.mode === "pomodoro" && <NumberField label={t("Break (minutes)")} value={action.pause} min={1} max={600} onChange={(pause) => onChange({ ...action, pause })} />}
          <FilePath value={action.sound ?? ""} placeholder={t("Sound at the end (optional)")} extensions={["mp3", "wav", "m4a", "wma", "flac"]} onChange={(sound) => onChange({ ...action, sound })} />
          <p className="note">
            {action.mode === "pomodoro"
              ? t("Tap starts, pauses and resumes. At the end of work or of break the key flashes amber and waits: the next tap starts the other one. The long press, which you can change, goes back to the start.")
              : t("Tap starts, pauses and resumes. When it ends the key flashes amber and a tap stops it. The long press, which you can change, resets it.")}{" "}
            {t("The timer runs while OpenDocky is open, also when the key is on another page. Closing the program stops it.")}
          </p>
        </>
      );
    case "hotkey":
      return <Hotkey keys={action.keys} onChange={(keys) => onChange({ ...action, keys })} />;
    default:
      return null;
  }
}

/* Attese proposte, in millisecondi. */
const WAITS = [100, 250, 500, 1000, 2000, 3000, 5000, 10000, 30000, 60000];
const MAX_STEPS = 30;

/** I passaggi di un flusso, in ordine: si aggiungono, si spostano, si tolgono e si provano. */
function Flow({ action, screen, onChange, folders, app }: { action: Extract<Action, { type: "flow" }> } & Pick<Props, "screen" | "onChange" | "folders" | "app">) {
  const { steps } = action;
  const save = (next: Action[]) => onChange({ type: "flow", steps: next });
  const set = (i: number, step: Action) => save(steps.map((old, j) => (j === i ? step : old)));
  const order = useDrag({
    mode: "list",
    value: steps,
    signature: JSON.stringify(steps),
    onDrop: (from, to) => {
      const next = [...steps];
      next.splice(to, 0, ...next.splice(from, 1));
      save(next);
    },
  });
  const next: Into = {
    accepts: (e) => !!e.type && e.type !== "open_folder" && e.type !== "flow" && e.type !== "toggle" && !e.soon && steps.length < MAX_STEPS,
    put: (e) => save([...steps, e.key ? { type: "media", key: e.key } : fresh(entryValue(e), screen)]),
  };
  return (
    <div className="flow">
      <ol>
        {order.shown.map((step, i) => (
          <li key={`${i}-${step.type}`} className="movable" {...order.item(i)}>
            <div className="step-bar" title={t("Drag to move the step")}>
              <b>
                <Icon name="grip" />
                {t("Step {0}", i + 1)}
              </b>
              <button type="button" data-nodrag aria-label={t("Remove step {0}", i + 1)} title={t("Remove")} onClick={() => save(steps.filter((_, j) => j !== i))}>
                <Icon name="x" />
              </button>
            </div>
            <div data-nodrag>
              {step.type === "wait" ? (
                <Select aria-label={t("Wait of step {0}", i + 1)} value={step.ms} onChange={(e) => set(i, { type: "wait", ms: Number(e.target.value) })}>
                  {[...new Set([...WAITS, step.ms])].sort((a, b) => a - b).map((ms) => (
                    <option key={ms} value={ms}>
                      {ms === 1000 ? t("Wait 1 second") : t("Wait {0} seconds", (ms / 1000).toLocaleString(locale()))}
                    </option>
                  ))}
                </Select>
              ) : (
                <ActionPicker nested step label={t("Step {0}", i + 1)} action={step} screen={screen} onChange={(n) => set(i, n)} folders={folders} app={app} />
              )}
            </div>
          </li>
        ))}
      </ol>
      <DropZone into={next} className="libhint">
        {t("Drag the next step here")}
      </DropZone>
      <div className="flow-add">
        <button type="button" className="btn" disabled={steps.length >= MAX_STEPS} onClick={() => save([...steps, { type: "wait", ms: 1000 }])}>
          <Icon name="plus" />
          {t("Wait")}
        </button>
        <button type="button" className="btn" disabled={!steps.length} onClick={() => void send({ type: "try_flow", steps })}>
          <Icon name="play" />
          {t("Try")}
        </button>
      </div>
      {!steps.length && <small className="muted">{t("The steps run one after another. If one fails, the flow stops there.")}</small>}
    </div>
  );
}

/** Le due azioni di un interruttore e come cambia il tasto quando è acceso. */
function Toggle({ action, screen, onChange, folders, app }: { action: Extract<Action, { type: "toggle" }> } & Pick<Props, "screen" | "onChange" | "folders" | "app">) {
  const [icons, setIcons] = useState<[string, string][]>([]);
  useEffect(() => {
    invoke<[string, string][]>("icon_list").then(setIcons, () => {});
  }, []);
  const part = (field: "turn_on" | "turn_off") => (value: Action) => onChange({ ...action, [field]: value });
  const shown = action.color ?? "#13502F";
  return (
    <div className="toggle">
      <details className="hint">
        <summary>
          <Icon name="info" />
          {t("How a toggle works")}
        </summary>
        <p>
          {t("A key with two states: press it and it turns on, press it again and it turns off. With OBS for example: when off, Ctrl+F9 starts recording and the key turns red with “REC”; when on, Ctrl+F10 stops it. If you stop the recording from OBS the key stays on: press it to bring it back in step.")}
        </p>
      </details>
      <ActionPicker nested label={t("Pressing while off")} action={action.turn_on} screen={screen} onChange={part("turn_on")} folders={folders} app={app} />
      <ActionPicker nested label={t("Pressing while on")} action={action.turn_off} screen={screen} onChange={part("turn_off")} folders={folders} app={app} />
      <div className="field">
        <span>{t("Title when on")}</span>
        <Draft value={action.title} placeholder={t("As when off")} maxLength={40} onCommit={(title) => onChange({ ...action, title })} />
      </div>
      <div className="field">
        <span>{t("Colour when on")}</span>
        <div className="swatches">
          <button type="button" className={`auto${action.color ? "" : " on"}`} aria-pressed={!action.color} onClick={() => onChange({ ...action, color: null })}>
            {t("As when off")}
          </button>
          {COLORS.map((color) => (
            <button key={color} type="button" className={action.color?.toUpperCase() === color ? "on" : ""} style={{ background: color }} aria-label={t("Colour {0}", color)} onClick={() => onChange({ ...action, color })} />
          ))}
          <ColorPicker value={shown} logo={null} custom={!!action.color && !COLORS.includes(action.color.toUpperCase())} onChange={(color) => onChange({ ...action, color })} />
        </div>
      </div>
      <div className="field">
        <span>{t("Icon when on")}</span>
        <IconGrid icons={icons} chosen={action.icon ?? null} none="=" onNone={() => onChange({ ...action, icon: null })} onPick={(name) => onChange({ ...action, icon: name })} group={t("Icon when on")} />
      </div>
    </div>
  );
}

function FilePath({ value, placeholder, extensions, onChange }: { value: string; placeholder: string; extensions?: string[]; onChange: (v: string) => void }) {
  const browse = async () => {
    const chosen = await open({ multiple: false, filters: extensions ? [{ name: t("Audio"), extensions }] : undefined });
    if (typeof chosen === "string") onChange(chosen);
  };
  return (
    <div className="row">
      <Draft value={value} placeholder={placeholder} onCommit={onChange} />
      <button type="button" className="btn" onClick={browse}>
        <Icon name="folder" />
        {t("Browse")}
      </button>
    </div>
  );
}

/** Il file da suonare e come: volume, uscita, ripetizione e cosa fa la seconda pressione. */
function Sound({ action, onChange }: { action: Extract<Action, { type: "play_sound" }>; onChange: (action: Action) => void }) {
  const [list, setList] = useState<[string, string, boolean, string][]>([]);
  useEffect(() => {
    invoke<[string, string, boolean, string][]>("output_list").then(setList, () => setList([]));
  }, []);
  const output = action.output ?? "";
  return (
    <>
      <FilePath value={action.file} placeholder={t("Audio file")} extensions={["mp3", "wav", "m4a", "wma", "flac"]} onChange={(file) => onChange({ ...action, file })} />
      <label className="range">
        {t("Volume")}
        <input type="range" min={0} max={100} step={5} value={action.volume} style={fill(action.volume, 0, 100)} onChange={(e) => onChange({ ...action, volume: Number(e.target.value) })} />
        <output>{action.volume}%</output>
      </label>
      <label className="named">
        {t("Plays on")}
        <Select value={output} onChange={(e) => onChange({ ...action, output: e.target.value })}>
          <option value="">{t("Windows default output")}</option>
          {list.map(([id, name]) => (
            <option key={id} value={id}>
              {name}
            </option>
          ))}
          {output && !list.some(([id]) => id === output) && <option value={output}>{t("Output not connected (the default one is used)")}</option>}
        </Select>
      </label>
      <label className="check">
        <input type="checkbox" checked={action.repeat} onChange={(e) => onChange({ ...action, repeat: e.target.checked })} /> {t("Repeat until you stop it")}
      </label>
      <label className="check">
        <input type="checkbox" checked={action.stop_again} onChange={(e) => onChange({ ...action, stop_again: e.target.checked })} /> {t("Pressing again stops it")}
      </label>
      {action.repeat && !action.stop_again && <small className="muted">{t("To stop it you need “Stop sounds”.")}</small>}
    </>
  );
}

/** Nome del tasto premuto, indipendente da Maiusc. */
function keyName(e: KeyboardEvent): string | null {
  if (["Control", "Shift", "Alt", "Meta", "AltGraph"].includes(e.key)) return null;
  if (e.code.startsWith("Digit")) return e.code.slice(5);
  if (e.code.startsWith("Numpad") && e.code.length === 7) return `Num${e.code.slice(6)}`;
  if (e.key === " ") return "Space";
  // "+" è il separatore tra i tasti nel campo di testo
  if (e.key === "+") return "Plus";
  if (e.key.startsWith("Arrow")) return e.key.slice(5);
  return e.key.length === 1 ? e.key.toUpperCase() : e.key;
}

/** Le uscite audio tra cui alternare: se non ne scegli, tutte quelle collegate. */
/** Le icone tra cui scegliere per un'uscita. */
const OUTPUT_ICONS = ["headphones", "speaker", "monitor", "plug"];

function Outputs({ action, onChange }: { action: Extract<Action, { type: "switch_audio_output" }>; onChange: (action: Action) => void }) {
  const [list, setList] = useState<[string, string, boolean, string][]>([]);
  const [icons, setIcons] = useState(new Map<string, string>());
  useEffect(() => {
    invoke<[string, string, boolean, string][]>("output_list").then(setList, () => setList([]));
    invoke<[string, string][]>("icon_list").then((all) => setIcons(new Map(all)), () => {});
  }, []);
  const chosen = action.outputs;
  const toggle = (id: string) => onChange({ ...action, outputs: chosen.includes(id) ? chosen.filter((c) => c !== id) : [...chosen, id] });
  /* scelta l'icona del suo genere, si torna a non averne una propria */
  const pick = (id: string, icon: string, own: string) => {
    const next = { ...action.icons };
    if (icon === own) delete next[id];
    else next[id] = icon;
    onChange({ ...action, icons: next });
  };
  return (
    <div className="outputs">
      {list.map(([id, name, current, own]) => (
        <div key={id} className="output">
          <label className="check">
            <input type="checkbox" checked={chosen.includes(id)} onChange={() => toggle(id)} />
            <span>
              {name}
              {current && <small className="muted"> {t("(in use)")}</small>}
            </span>
          </label>
          <div className="icons" role="group" aria-label={t("Icon for {0}", name)}>
            {OUTPUT_ICONS.map((icon) => (
              <button
                key={icon}
                type="button"
                aria-label={t("Icon {0}", icon)}
                aria-pressed={(action.icons?.[id] ?? own) === icon}
                className={(action.icons?.[id] ?? own) === icon ? "on" : ""}
                onClick={() => pick(id, icon, own)}
              >
                {/* icone integrate nell'app, non provengono dall'esterno */}
                <svg viewBox="0 0 24 24" dangerouslySetInnerHTML={{ __html: icons.get(icon) ?? "" }} />
              </button>
            ))}
          </div>
        </div>
      ))}
      <small className="muted">
        {chosen.length ? t("Switches between the ticked outputs.") : t("None ticked: switches between all the connected ones.")} {t("Each press moves to the next one. The key shows the icon of the output in use (if you give it your own picture, that stays).")}
      </small>
    </div>
  );
}

function NumberField({ label, value, min, max, onChange }: { label: string; value: number; min: number; max: number; onChange: (value: number) => void }) {
  return (
    <label className="named">
      {label}
      <input type="number" value={value} min={min} max={max} onChange={(e) => onChange(Math.max(min, Math.min(max, Math.round(Number(e.target.value) || 0))))} />
    </label>
  );
}

function Enter({ checked, onChange }: { checked: boolean; onChange: (enter: boolean) => void }) {
  return (
    <label className="check">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} /> {t("Then press Enter")}
    </label>
  );
}

/** La password non si rilegge mai: si scrive, Windows la cifra e nel profilo resta solo il risultato. */
interface SecretLabels {
  label: string;
  placeholder: string;
  saved: string;
  help: string;
}

const AUTH_LABELS = (): SecretLabels => ({
  label: t("Authorization header"),
  placeholder: t("Authorization header (optional), e.g. Bearer abc123"),
  saved: t("Header saved ••••••••"),
  help: t("It is saved encrypted by Windows and cannot be shown again, only changed. It leaves this computer only inside a file exported with a password, and goes only to this address."),
});

function Password({ saved, onSave, onClear, labels }: { saved: boolean; onSave: (secret: string) => void; onClear?: () => void; labels?: SecretLabels }) {
  const [text, setText] = useState("");
  const [editing, setEditing] = useState(!saved);
  const [error, setError] = useState("");
  useEffect(() => setEditing(!saved), [saved]);
  const save = async () => {
    if (!text) return;
    try {
      onSave(await invoke<string>("seal_secret", { plain: text }));
      setText("");
      setError("");
    } catch (e) {
      setError(String(e));
    }
  };
  if (!editing) {
    return (
      <div className="row">
        <span className="saved-secret">{labels?.saved ?? t("Password saved ••••••••")}</span>
        <button type="button" className="btn" onClick={() => setEditing(true)}>
          {t("Change")}
        </button>
        {onClear && (
          <button type="button" className="btn" onClick={onClear}>
            {t("Remove")}
          </button>
        )}
      </div>
    );
  }
  return (
    <>
      <div className="row">
        <PasswordInput
          aria-label={labels?.label ?? t("Password")}
          placeholder={labels?.placeholder ?? t("The password to type")}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && save()}
        />
        <button type="button" className="btn" disabled={!text} onClick={save}>
          {t("Save")}
        </button>
      </div>
      <small className="muted">{labels?.help ?? t("It is saved encrypted by Windows and cannot be shown again, only changed. It leaves this computer only inside a file exported with a password.")}</small>
      {error && <small className="error">{error}</small>}
    </>
  );
}

export function Hotkey({ keys, onChange, placeholder = "Ctrl + Shift + M" }: { keys: string[]; onChange: (keys: string[]) => void; placeholder?: string }) {
  const [recording, setRecording] = useState(false);
  useEffect(() => {
    if (!recording) return;
    const capture = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const name = keyName(e);
      if (!name) return;
      const modifiers = [e.ctrlKey && "Ctrl", e.shiftKey && "Shift", e.altKey && "Alt", e.metaKey && "Win"];
      onChange([...modifiers.filter((m): m is string => !!m), name]);
      setRecording(false);
    };
    window.addEventListener("keydown", capture, true);
    return () => window.removeEventListener("keydown", capture, true);
  }, [recording, onChange]);

  return (
    <>
      <div className="row">
        <Draft value={keys.join(" + ")} placeholder={placeholder} onCommit={(text) => onChange(text.split("+").map((k) => k.trim()).filter(Boolean))} />
        <button type="button" className="btn" onClick={() => setRecording(!recording)}>
          {recording ? t("Cancel") : t("Record")}
        </button>
      </div>
      {recording && <small className="muted">{t("Press the combination. The ones Windows keeps for itself, type by hand.")}</small>}
    </>
  );
}
