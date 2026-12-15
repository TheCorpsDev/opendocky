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
              <span className={`gv${action.type === "none" ? " empty" : ""}`}>{action.type === "none" ? "Trascina qui un'azione" : (now?.name ?? now?.label ?? action.type)}</span>
            </span>
          </div>
          {action.type !== "none" && (
            <button type="button" className="slot-clear" aria-label={`Togli: ${label}`} title="Togli" onClick={() => onChange({ type: "none" })}>
              ×
            </button>
          )}
        </DropZone>
      )}
      {off && <p className="note">Il plugin {pluginName(off)} è spento: questa azione non parte finché non lo riaccendi in «Plugin».</p>}
      <Settings key={choice(action)} action={action} screen={screen} onChange={onChange} onAssign={onAssign} bare={bare} folders={folders} app={app} only={only} />
      {soon && <small className="muted">Si salva già, ma verrà eseguita in una fase successiva.</small>}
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
        shuffle: "Come il pulsante di Spotify: spenta, casuale, casuale intelligente. Senza aprirlo; se è chiuso vicino all'orologio va solo su sì o no.",
        repeat: "A ogni pressione: spento, tutto, questo brano. Senza aprire Spotify.",
        like: "Spotify passa davanti un istante e poi torni dov'eri. Se il brano era già tra quelli che ti piacciono, lo toglie.",
        back: "Senza aprire Spotify.",
        forward: "Senza aprire Spotify.",
        open: "Incolla il link preso con «Condividi»: playlist, album, artista o podcast. Spotify si apre lì.",
        playlists: "Porta davanti Spotify (lo apre se è chiuso) sulla tua sezione playlist.",
      }[action.op];
      return (
        <>
          {action.op === "open" && <SpotifyLink action={action} bare={bare} onChange={onChange} onAssign={onAssign} />}
          <p className="note">{note}</p>
        </>
      );
    }
    case "discord":
      return <p className="note">Preme la scorciatoia di Discord (quella di partenza o la tua, scelta in «Plugin»). Il tasto non mostra lo stato.</p>;
    case "claude":
      return (
        <p className="note">
          Quante sessioni di Claude Code stanno lavorando e quante ti aspettano, perché hanno finito o chiedono un permesso. Premendo il tasto segni come viste quelle che aspettano. Per collegare Claude Code serve un piccolo
          comando: come si fa è in «Plugin», alla voce «Claude Code».
        </p>
      );
    case "orbital":
      return (
        <>
          <Segments
            options={[
              ["pull_requests", "PR"],
              ["checks", "Controlli"],
              ["dependabot", "Dependabot"],
              ["tasks", "Task"],
            ]}
            value={action.show}
            onChange={(show) => onChange({ ...action, show })}
          />
          <p className="note">
            {
              {
                pull_requests: "Le pull request aperte, senza quelle di Dependabot.",
                checks: "I workflow il cui ultimo giro su main è fallito, più le pull request con i controlli falliti.",
                dependabot: "Le pull request di Dependabot aperte.",
                tasks: "I task da fare e in corso.",
              }[action.show]
            }{" "}
            Premendo il tasto si apre Orbital.
            {!screen.orbital_connected && " Orbital non è ancora collegato: si fa in «Plugin»."}
          </p>
        </>
      );
    case "now_playing":
      return (
        <>
          <Segments
            options={[
              ["full", "Titolo e artista"],
              ["cover", "Solo copertina"],
            ]}
            value={action.cover_only ? "cover" : "full"}
            onChange={(look) => onChange({ ...action, cover_only: look === "cover" })}
          />
          <p className="note">Mostra quello che suona sul PC (Spotify, browser, lettori video). Premendo il tasto metti in pausa o riprendi.</p>
        </>
      );
    case "open_folder": {
      const current = screen.folder_list.find((f) => f.id === action.folder);
      return (
        <>
          <Select aria-label="Cartella" value={action.folder} onChange={(e) => onChange({ ...action, folder: e.target.value })}>
            {screen.folder_list.map((f) => (
              <option key={f.id} value={f.id}>
                {f.name}
              </option>
            ))}
          </Select>
          {current && (
            // la chiave: cambiando cartella, quello che si stava scrivendo resta alla precedente
            <label key={current.id} className="named">
              Nome
              <Draft label="Nome della cartella" required maxLength={40} value={current.name} onCommit={(name) => folders.rename(current.id, name)} />
            </label>
          )}
          <div className="row">
            <button type="button" className="btn" disabled={!current || screen.location.folder === current.id} onClick={() => folders.open(action.folder)}>
              Apri
            </button>
            <button type="button" className="btn" onClick={folders.create}>
              Nuova
            </button>
            <button type="button" className="btn danger" disabled={!current} title="Elimina la cartella e i suoi tasti (Ctrl+Z la riporta)" onClick={() => folders.remove(action.folder)}>
              Elimina cartella
            </button>
          </div>
        </>
      );
    }
    case "page_goto":
      return (
        <Select aria-label="Pagina" value={action.page} onChange={(e) => onChange({ ...action, page: Number(e.target.value) })}>
          {Array.from({ length: Math.max(screen.pages, action.page) }, (_, i) => (
            <option key={i} value={i + 1}>
              Pagina {i + 1}
            </option>
          ))}
        </Select>
      );
    case "switch_profile":
      return (
        <Select aria-label="Profilo" value={action.profile} onChange={(e) => onChange({ ...action, profile: e.target.value })}>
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
        <Select aria-label="Di quanto" value={fixed === null ? action.change : `=${fixed}`} onChange={(e) => pick(e.target.value)}>
          {[...new Set([-30, -20, -10, 10, 20, 30, action.change])].sort((a, b) => a - b).map((v) => (
            <option key={v} value={v}>
              {v > 0 ? `Aumenta di ${v}` : `Diminuisci di ${-v}`}
            </option>
          ))}
          {/* girando una manopola, un valore fisso non avrebbe senso */}
          {(!only || fixed !== null) &&
            [...new Set([10, 25, 50, 75, 100, ...(fixed === null ? [] : [fixed])])]
              .sort((a, b) => a - b)
              .map((v) => (
                <option key={`=${v}`} value={`=${v}`}>
                  Imposta al {v}%
                </option>
              ))}
        </Select>
      );
    }
    case "media":
      return (
        <Select aria-label="Tasto multimediale" value={action.key} onChange={(e) => onChange({ ...action, key: e.target.value })}>
          {MEDIA.map(([value, name]) => (
            <option key={value} value={value}>
              {name}
            </option>
          ))}
        </Select>
      );
    case "open_url":
      return (
        <>
          <Draft value={action.url} placeholder="https://esempio.it" onCommit={(url) => onChange({ ...action, url })} />
          <label className="check">
            <input type="checkbox" checked={action.new_window} onChange={(e) => onChange({ ...action, new_window: e.target.checked })} /> In una finestra nuova
          </label>
        </>
      );
    case "text":
      return (
        <>
          <Draft multiline value={action.text} placeholder="Il testo da scrivere" onCommit={(text) => onChange({ ...action, text })} />
          <label className="check">
            <input type="checkbox" checked={!!action.paste} onChange={(e) => onChange({ ...action, paste: e.target.checked })} /> Incolla invece di digitare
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
            <NumberField label="Orizzontale" value={action.x} min={-5000} max={5000} onChange={(x) => onChange({ ...action, x })} />
            <NumberField label="Verticale" value={action.y} min={-5000} max={5000} onChange={(y) => onChange({ ...action, y })} />
            <small className="muted">punti dalla posizione attuale; negativo = a sinistra / in alto</small>
          </div>
        );
      if (action.op === "wheel_up" || action.op === "wheel_down")
        return <NumberField label="Scatti" value={action.amount} min={1} max={100} onChange={(amount) => onChange({ ...action, amount })} />;
      return <small className="muted">Preme dove si trova il puntatore, in qualunque programma.</small>;
    case "window":
      if (action.front) return <small className="muted">Agisce sul programma che hai davanti in quel momento.</small>;
      return app ? (
        <small className="muted">Agisce sulla finestra di {app}, l'app che apre questo controllo.</small>
      ) : (
        <small className="error">Questo controllo non apre un'app, quindi non fa niente: metti «Apri app» su un suo gesto, o scegli una voce di «Finestra in primo piano».</small>
      );
    case "open_app":
      return <AppChooser path={action.path} name={action.name} onChange={onChange} onAssign={onAssign} folders />;
    case "microphone":
      return <small className="muted">Silenzia il microfono predefinito di Windows; mentre è muto il tasto diventa rosso con la scritta «Muto».</small>;
    case "switch_audio_output":
      return <Outputs action={action} onChange={onChange} />;
    case "play_sound":
      return <Sound action={action} onChange={onChange} />;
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
    version: screen,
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
        {steps.map((step, i) => (
          <li key={`${i}-${step.type}`} className="movable" {...order.item(i)}>
            <div className="step-bar" title="Trascina per spostare il passaggio">
              <b>
                <Icon name="grip" />
                Passaggio {i + 1}
              </b>
              <button type="button" data-nodrag aria-label={`Togli il passaggio ${i + 1}`} title="Togli" onClick={() => save(steps.filter((_, j) => j !== i))}>
                <Icon name="x" />
              </button>
            </div>
            <div data-nodrag>
              {step.type === "wait" ? (
                <Select aria-label={`Attesa del passaggio ${i + 1}`} value={step.ms} onChange={(e) => set(i, { type: "wait", ms: Number(e.target.value) })}>
                  {[...new Set([...WAITS, step.ms])].sort((a, b) => a - b).map((ms) => (
                    <option key={ms} value={ms}>
                      Aspetta {(ms / 1000).toLocaleString("it-IT")} {ms === 1000 ? "secondo" : "secondi"}
                    </option>
                  ))}
                </Select>
              ) : (
                <ActionPicker nested step label={`Passaggio ${i + 1}`} action={step} screen={screen} onChange={(n) => set(i, n)} folders={folders} app={app} />
              )}
            </div>
          </li>
        ))}
      </ol>
      <DropZone into={next} className="libhint">
        Trascina qui il prossimo passaggio
      </DropZone>
      <div className="flow-add">
        <button type="button" className="btn" disabled={steps.length >= MAX_STEPS} onClick={() => save([...steps, { type: "wait", ms: 1000 }])}>
          <Icon name="plus" />
          Attesa
        </button>
        <button type="button" className="btn" disabled={!steps.length} onClick={() => void send({ type: "try_flow", steps })}>
          <Icon name="play" />
          Prova
        </button>
      </div>
      {!steps.length && <small className="muted">I passaggi partono uno dopo l'altro. Se uno non riesce, il flusso si ferma lì.</small>}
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
          Come funziona un interruttore
        </summary>
        <p>
          Un tasto con due stati: premendolo si accende, ripremendolo si spegne. Per esempio con OBS: da spento Ctrl+F9 avvia la registrazione e il tasto diventa rosso con «REC», da acceso Ctrl+F10 la ferma. Se fermi la
          registrazione da OBS, il tasto resta acceso: premilo per rimetterlo in pari.
        </p>
      </details>
      <ActionPicker nested label="Premendo da spento" action={action.turn_on} screen={screen} onChange={part("turn_on")} folders={folders} app={app} />
      <ActionPicker nested label="Premendo da acceso" action={action.turn_off} screen={screen} onChange={part("turn_off")} folders={folders} app={app} />
      <div className="field">
        <span>Titolo da acceso</span>
        <Draft value={action.title} placeholder="Come da spento" maxLength={40} onCommit={(title) => onChange({ ...action, title })} />
      </div>
      <div className="field">
        <span>Colore da acceso</span>
        <div className="swatches">
          <button type="button" className={`auto${action.color ? "" : " on"}`} aria-pressed={!action.color} onClick={() => onChange({ ...action, color: null })}>
            Come da spento
          </button>
          {COLORS.map((color) => (
            <button key={color} type="button" className={action.color?.toUpperCase() === color ? "on" : ""} style={{ background: color }} aria-label={`Colore ${color}`} onClick={() => onChange({ ...action, color })} />
          ))}
          <ColorPicker value={shown} logo={null} custom={!!action.color && !COLORS.includes(action.color.toUpperCase())} onChange={(color) => onChange({ ...action, color })} />
        </div>
      </div>
      <div className="field">
        <span>Icona da acceso</span>
        <IconGrid icons={icons} chosen={action.icon ?? null} none="=" onNone={() => onChange({ ...action, icon: null })} onPick={(name) => onChange({ ...action, icon: name })} group="Icona da acceso" />
      </div>
    </div>
  );
}

function FilePath({ value, placeholder, extensions, onChange }: { value: string; placeholder: string; extensions?: string[]; onChange: (v: string) => void }) {
  const browse = async () => {
    const chosen = await open({ multiple: false, filters: extensions ? [{ name: "Audio", extensions }] : undefined });
    if (typeof chosen === "string") onChange(chosen);
  };
  return (
    <div className="row">
      <Draft value={value} placeholder={placeholder} onCommit={onChange} />
      <button type="button" className="btn" onClick={browse}>
        <Icon name="folder" />
        Sfoglia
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
      <FilePath value={action.file} placeholder="File audio" extensions={["mp3", "wav", "m4a", "wma", "flac"]} onChange={(file) => onChange({ ...action, file })} />
      <label className="range">
        Volume
        <input type="range" min={0} max={100} step={5} value={action.volume} style={fill(action.volume, 0, 100)} onChange={(e) => onChange({ ...action, volume: Number(e.target.value) })} />
        <output>{action.volume}%</output>
      </label>
      <label className="named">
        Esce da
        <Select value={output} onChange={(e) => onChange({ ...action, output: e.target.value })}>
          <option value="">Uscita predefinita di Windows</option>
          {list.map(([id, name]) => (
            <option key={id} value={id}>
              {name}
            </option>
          ))}
          {output && !list.some(([id]) => id === output) && <option value={output}>Uscita non collegata (si usa la predefinita)</option>}
        </Select>
      </label>
      <label className="check">
        <input type="checkbox" checked={action.repeat} onChange={(e) => onChange({ ...action, repeat: e.target.checked })} /> Ripeti finché non lo fermi
      </label>
      <label className="check">
        <input type="checkbox" checked={action.stop_again} onChange={(e) => onChange({ ...action, stop_again: e.target.checked })} /> Premendo di nuovo si ferma
      </label>
      {action.repeat && !action.stop_again && <small className="muted">Per fermarlo serve «Ferma i suoni».</small>}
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
              {current && <small className="muted"> (in uso)</small>}
            </span>
          </label>
          <div className="icons" role="group" aria-label={`Icona per ${name}`}>
            {OUTPUT_ICONS.map((icon) => (
              <button
                key={icon}
                type="button"
                aria-label={`Icona ${icon}`}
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
        {chosen.length ? "Alterna tra le uscite spuntate." : "Nessuna spuntata: alterna tra tutte quelle collegate."} Ogni pressione passa alla successiva. Il tasto mostra
        l'icona dell'uscita in uso (se gli dai un'immagine tua, resta quella).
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
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} /> Poi premi Invio
    </label>
  );
}

/** La password non si rilegge mai: si scrive, Windows la cifra e nel profilo resta solo il risultato. */
function Password({ saved, onSave }: { saved: boolean; onSave: (secret: string) => void }) {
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
        <span className="saved-secret">Password salvata ••••••••</span>
        <button type="button" className="btn" onClick={() => setEditing(true)}>
          Cambia
        </button>
      </div>
    );
  }
  return (
    <>
      <div className="row">
        <PasswordInput
          aria-label="Password"
          placeholder="La password da scrivere"
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && save()}
        />
        <button type="button" className="btn" disabled={!text} onClick={save}>
          Salva
        </button>
      </div>
      <small className="muted">Si salva cifrata da Windows e non si può rivedere, solo cambiare. Lascia questo computer solo in un file esportato con password.</small>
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
          {recording ? "Annulla" : "Registra"}
        </button>
      </div>
      {recording && <small className="muted">Premi la combinazione. Quelle che Windows tiene per sé, scrivile a mano.</small>}
    </>
  );
}
