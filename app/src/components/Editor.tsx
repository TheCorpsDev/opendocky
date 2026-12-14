import { useCallback } from "react";

import { SCROLL, TURNABLE } from "../actions";
import { send } from "../commands";
import { fill } from "../fill";
import type { Action, Change, Command, Control, Gesture, Location, Rotate, Screen, Target } from "../types";
import { ActionPicker, type FolderControls } from "./ActionPicker";
import { VolumeApps } from "./AppChooser";
import { ControlAppearance, KeyAppearance, Segments } from "./Appearance";

export type Tab = "actions" | "look";

export const BUTTON_NAMES = ["Tasto tondo sinistro", "Tasto tondo centrale", "Tasto tondo destro"];
export const KNOB_NAMES = ["Manopola grande", "Manopola piccola sinistra", "Manopola piccola destra"];
const NONE: Action = { type: "none" };

interface Props {
  screen: Screen;
  /** Dove si trova il controllo: resta fisso finché il pannello lo mostra. */
  at: Location;
  target: Target;
  tab: Tab;
  onTab: (tab: Tab) => void;
  icons: [string, string][];
  onError: (message: string) => void;
}

export function Editor({ screen, at, target, tab, onTab, icons, onError }: Props) {
  const edit = useCallback(
    (change: Change) => {
      send({ type: "edit", at, target, change }).catch((e) => onError(String(e)));
    },
    [at.profile, at.page, at.folder, target.kind, target.index],
  );
  const action = (trigger: Gesture) => (value: Action) => edit({ field: "action", value: { trigger, action: value } });
  const assign = (value: Action, title: string, image: string | null) => edit({ field: "assign", value: { trigger: "tap", action: value, title, image } });

  const run = (command: Command) => {
    send(command).catch((e) => onError(String(e)));
  };
  const folders = (trigger: Gesture): FolderControls => ({
    create: () => run({ type: "new_folder", at, target, trigger }),
    open: (folder) => run({ type: "goto", profile: at.profile, page: at.page, folders: [...screen.folder_ids, folder] }),
    rename: (folder, name) => run({ type: "rename_folder", profile: at.profile, folder, name }),
    remove: (folder) => run({ type: "remove_folder", profile: at.profile, folder }),
  });

  const key = target.kind === "key" ? screen.keys[target.index] : undefined;
  const control: Control | undefined = target.kind === "button" ? screen.buttons[target.index] : target.kind === "knob" ? screen.knobs[target.index] : undefined;
  const data = key ?? control;
  if (!data) return null;

  const name = target.kind === "key" ? `Tasto ${target.index + 1}` : (target.kind === "button" ? BUTTON_NAMES : KNOB_NAMES)[target.index];
  const here = at.folder ? "questa cartella" : "questa pagina";
  const common = { at, target, icons, edit, onError };
  // le azioni sulla finestra agiscono sull'app che il controllo apre, con qualunque gesto
  const app = [data.press, data.double, data.hold].find((a) => a?.type === "open_app" && a.path.trim());
  const appName = app?.type === "open_app" ? app.name || app.path : undefined;
  const noun = target.kind === "key" ? "il tasto" : target.kind === "button" ? "il tasto tondo" : "la manopola";
  const empty =
    !data.title &&
    data.press.type === "none" &&
    !data.double &&
    !data.hold &&
    (key ? !key.icon && !key.color && !key.has_image : !control!.icon_name && !control!.image && !control!.color_name && (control!.rotate?.type ?? "none") === "none");

  return (
    <>
      <div className="editor-head">
        {key ? <img src={key.image} alt="" /> : <RoundPreview control={control!} />}
        <div>
          <h3>{name}</h3>
          <p className="muted">{data.action || "Nessuna azione"}</p>
        </div>
      </div>

      <button type="button" className="btn danger" disabled={empty} title="Toglie aspetto e azioni. Ctrl+Z li riporta." onClick={() => edit({ field: "clear" })}>
        Svuota {noun}
      </button>

      {control && (
        <div className="field">
          <span>Vale in</span>
          <Segments
            options={[["all", "Tutto il profilo"], ["here", `Solo ${here}`]]}
            value={control.local ? "here" : "all"}
            onChange={(value) => edit({ field: "local", value: value === "here" })}
          />
          {control.local && <small className="muted">Stai modificando la versione di {here}. Altrove resta quella del profilo.</small>}
        </div>
      )}

      <Segments options={[["actions", "Azione"], ["look", "Aspetto"]]} value={tab} onChange={onTab} />

      {tab === "look" ? (
        key ? (
          <KeyAppearance {...common} data={key} walled={!!screen.wall} />
        ) : (
          <ControlAppearance {...common} data={control!} />
        )
      ) : (
        <>
          {target.kind === "knob" && <Rotation control={control!} edit={edit} screen={screen} folders={folders("tap")} />}
          <ActionPicker label={target.kind === "knob" ? "Pressione" : "Tocco"} action={data.press} screen={screen} app={appName} onChange={action("tap")} onAssign={assign} bare={!!key && !key.title && !key.has_image} folders={folders("tap")} lcd={target.kind === "key"} />
          {target.kind !== "knob" && <ActionPicker label="Doppio tocco" action={data.double ?? NONE} screen={screen} app={appName} onChange={action("double")} folders={folders("double")} />}
          <ActionPicker label="Pressione lunga" action={data.hold ?? NONE} screen={screen} app={appName} onChange={action("hold")} folders={folders("hold")} />
          {data.double && <small className="muted">Con un doppio tocco impostato, il tocco singolo aspetta un attimo prima di partire.</small>}
        </>
      )}
    </>
  );
}

export function RoundPreview({ control }: { control: Control }) {
  return (
    <span className="round-preview" style={{ background: control.color }}>
      {control.image ? (
        <img src={control.image} alt="" className={control.image_tile ? "tile" : "logo"} />
      ) : (
        <svg viewBox="0 0 24 24" dangerouslySetInnerHTML={{ __html: control.icon ?? "" }} />
      )}
    </span>
  );
}

function Rotation({ control, edit, screen, folders }: { control: Control; edit: (change: Change) => void; screen: Screen; folders: FolderControls }) {
  const rotate = (value: Rotate) => edit({ field: "rotate", value });
  const type = control.rotate.type;
  const pair = control.rotate.type === "actions" ? control.rotate : null;
  const scrolls = pair?.left.type === "mouse" && pair.left.op === "wheel_up" && pair.right.type === "mouse" && pair.right.op === "wheel_down";
  const wheel = [pair?.left, pair?.right].some((a) => a?.type === "mouse" && (a.op === "wheel_up" || a.op === "wheel_down"));
  const stepped = !!pair;
  return (
    <div className="field block">
      <span>Rotazione</span>
      <select
        aria-label="Rotazione"
        value={scrolls ? "scroll" : type}
        onChange={(e) => {
          if (e.target.value === "scroll") return rotate(SCROLL);
          const next = e.target.value as Rotate["type"];
          if (next === "actions") rotate({ type: next, left: NONE, right: NONE });
          else rotate(next === "volume_app" ? { type: next, apps: [] } : { type: next });
        }}
      >
        <option value="none">Niente</option>
        <option value="brightness">Luminosità display</option>
        <option value="volume_master">Volume generale</option>
        <option value="volume_app">Volume di un'app</option>
        <option value="scroll">Scorri la pagina</option>
        <option value="actions">Azioni a sinistra e a destra</option>
      </select>
      {pair && (
        <>
          <ActionPicker label="A sinistra" action={pair.left} screen={screen} only={TURNABLE} onChange={(left) => rotate({ ...pair, left })} folders={folders} />
          <ActionPicker label="A destra" action={pair.right} screen={screen} only={TURNABLE} onChange={(right) => rotate({ ...pair, right })} folders={folders} />
        </>
      )}
      {control.rotate.type === "volume_app" && <VolumeApps apps={control.rotate.apps} titled={!!control.title} pictured={!!(control.image || control.icon_name)} edit={edit} />}
      {type !== "none" && !stepped && (
        <label className="range">
          Passo
          <input type="range" min={1} max={20} value={control.step} style={fill(control.step, 1, 20)} onChange={(e) => edit({ field: "step", value: Number(e.target.value) })} />
          <output>{control.step}%</output>
        </label>
      )}
      {type !== "none" && (!stepped || wheel) && (
        <label className="check">
          <input type="checkbox" checked={control.acceleration} onChange={(e) => edit({ field: "acceleration", value: e.target.checked })} />
          Accelera se giri veloce
        </label>
      )}
      {control.rotate.type === "volume_app" && (
        <label className="check">
          <input type="checkbox" checked={control.popup} onChange={(e) => edit({ field: "popup", value: e.target.checked })} />
          Mostra il popup del volume sullo schermo
        </label>
      )}
      {control.rotate.type === "volume_app" && control.rotate.apps.length > 1 && <small className="muted">Vale la prima app dell'elenco che sta usando l'audio.</small>}
      {type === "volume_master" && <small className="muted">Sul dispositivo si muove di 2 punti alla volta, come i tasti del volume di Windows.</small>}
    </div>
  );
}
