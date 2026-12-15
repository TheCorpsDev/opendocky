import { TURNABLE } from "../actions";
import { fill } from "../fill";
import type { Change, Control, Rotate, Screen } from "../types";
import { ActionPicker, type FolderControls } from "./ActionPicker";
import { VolumeApps } from "./AppChooser";

export type Tab = "actions" | "look";

export const BUTTON_NAMES = ["Tasto tondo sinistro", "Tasto tondo centrale", "Tasto tondo destro"];
export const KNOB_NAMES = ["Manopola grande", "Manopola piccola sinistra", "Manopola piccola destra"];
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

export function Rotation({ control, edit, screen, folders }: { control: Control; edit: (change: Change) => void; screen: Screen; folders: FolderControls }) {
  const rotate = (value: Rotate) => edit({ field: "rotate", value });
  const type = control.rotate.type;
  const pair = control.rotate.type === "actions" ? control.rotate : null;
  const wheel = [pair?.left, pair?.right].some((a) => a?.type === "mouse" && (a.op === "wheel_up" || a.op === "wheel_down"));
  const stepped = !!pair;
  return (
    <div className="field block">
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
