import { useCallback, useContext, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";

import { send } from "../commands";
import type { Action, Change, Command, Gesture, Screen, Target } from "../types";
import { entryOf } from "../actions";
import { ActionPicker, type FolderControls } from "./ActionPicker";
import { ControlAppearance, KeyAppearance, Segments } from "./Appearance";
import { Icon, Tabs } from "./kit";
import { Icons } from "./drop";
import { BUTTON_NAMES, KNOB_NAMES, Rotation, RoundPreview, type Tab } from "./Editor";
import { zonesFor, type Slot } from "./Library";
import { t, type Msg } from "../i18n";
import { placeOf } from "../place";

const LABELS: Record<Slot, Msg> = { rotate: "Rotate", tap: "Tap", double: "Double tap", hold: "Long press" };
const GESTURE_ICONS: Record<Slot, string> = { rotate: "rotate", tap: "press", double: "double", hold: "hold" };
const WIDTH = 340;

/** Cosa fa un gesto: arriva sfumando quando cambia, non aprendo il menu. */
function Words({ words }: { words: string }) {
  const last = useRef(words);
  const changed = useRef(false);
  if (last.current !== words) {
    last.current = words;
    changed.current = true;
  }
  return (
    <span key={words} className={`gv${words ? "" : " empty"}${changed.current ? " changed" : ""}`}>
      {words || t("Nothing")}
    </span>
  );
}

interface Props {
  screen: Screen;
  target: Target;
  lit: Slot | null;
  onLit: (slot: Slot | null) => void;
  tab: Tab;
  onTab: (tab: Tab) => void;
  icons: [string, string][];
  onClose: () => void;
  onError: (message: string) => void;
}

/** Il menu del controllo, agganciato a lui: i gesti, le impostazioni di quello acceso, l'aspetto. */
export function Popover({ screen, target, lit, onLit, tab, onTab, icons, onClose, onError }: Props) {
  const all = useContext(Icons);
  const box = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState({ left: -999, top: 0, side: "below", arrow: 0, room: 0 });
  const at = screen.location;
  // cambiando controllo il menu resta aperto e cambia solo quello che c'è dentro
  const which = `${placeOf(at)}/${target.kind}/${target.index}`;

  // di fianco al dispositivo, che per fargli posto si sposta; con la finestra stretta, di fianco al controllo
  const measure = useCallback(() => {
    const floor = document.querySelector<HTMLElement>("main .floor");
    const device = floor?.querySelector<HTMLElement>(".device");
    const control = device?.querySelector<HTMLElement>(`[data-control="${target.kind}:${target.index}"]`);
    const node = box.current;
    if (!control || !floor || !device || !node) return;
    // dove sarà finito di spostarsi: né la pendenza né lo scivolare del dispositivo muovono il menu
    const f = floor.getBoundingClientRect();
    const middle = { x: f.left + f.width / 2, y: f.top + f.height / 2 };
    const r = { left: middle.x - device.offsetWidth / 2 + control.offsetLeft, top: middle.y - device.offsetHeight / 2 + control.offsetTop };
    const right = r.left + control.offsetWidth;
    const vw = window.innerWidth, vh = window.innerHeight;
    const fit = (v: number, max: number) => Math.max(8, Math.min(v, max));
    let side = "right";
    let left = middle.x + device.offsetWidth / 2 + 18;
    if (left + WIDTH > vw - 8) {
      side = right + 18 + WIDTH < vw - 8 ? "right" : "left";
      left = side === "right" ? right + 18 : fit(r.left - WIDTH - 18, vw - WIDTH - 8);
    }
    // dentro il banco, con lo stesso margine sopra e sotto; se il contenuto è più alto scorre
    const room = Math.min(Math.max(f.height - 36, 340), vh - 76);
    const tall = Math.min(node.scrollHeight, room);
    const top = Math.max(64, Math.min(middle.y - tall / 2, vh - tall - 10));
    const arrow = fit(r.top + control.offsetHeight / 2 - top - 6, tall - 24);
    const next = { left: Math.round(left), top: Math.round(top), side, arrow: Math.round(arrow), room };
    setPlace((p) => (p.side === side && p.left === next.left && p.top === next.top && p.arrow === next.arrow && p.room === room ? p : next));
  }, [target.kind, target.index]);

  useLayoutEffect(measure);
  // il contenuto cresce aprendo una riga, il banco cambia con la finestra e con la colonna delle azioni
  useLayoutEffect(() => {
    const watch = new ResizeObserver(() => flushSync(measure));
    for (const node of [box.current, document.querySelector("main .floor"), document.querySelector("main .device")]) if (node) watch.observe(node);
    window.addEventListener("resize", measure);
    return () => {
      watch.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, [measure, which]);

  const key = target.kind === "key" ? screen.keys[target.index] : undefined;
  const control = target.kind === "button" ? screen.buttons[target.index] : target.kind === "knob" ? screen.knobs[target.index] : undefined;
  const data = key ?? control;
  if (!data) return null;

  const edit = (change: Change) => {
    send({ type: "edit", at, target, change }).catch((e) => onError(String(e)));
  };
  const run = (command: Command) => {
    send(command).catch((e) => onError(String(e)));
  };
  const folders = (trigger: Gesture): FolderControls => ({
    create: () => run({ type: "new_folder", at, target, trigger }),
    open: (folder) => run({ type: "goto", profile: at.profile, page: at.page, folders: [...screen.folders, { id: folder, page: 0 }] }),
    rename: (folder, name) => run({ type: "rename_folder", profile: at.profile, folder, name }),
    remove: (folder) => run({ type: "remove_folder", profile: at.profile, folder }),
  });
  const name = target.kind === "key" ? t("Key {0}", target.index + 1) : t((target.kind === "button" ? BUTTON_NAMES : KNOB_NAMES)[target.index]);
  const clearLabel = target.kind === "key" ? t("Clear the key") : target.kind === "button" ? t("Clear the round button") : t("Clear the knob");
  const app = [data.press, data.double, data.hold].find((a) => a?.type === "open_app" && a.path.trim());
  const appName = app?.type === "open_app" ? app.name || app.path : undefined;
  const action = (slot: Slot): Action => (slot === "double" ? (data.double ?? { type: "none" }) : slot === "hold" ? (data.hold ?? { type: "none" }) : data.press);
  const text = (slot: Slot) => (slot === "rotate" ? (control && control.rotate.type !== "none" ? control.action : "") : data.texts[["tap", "double", "hold"].indexOf(slot)]);
  const clear = (slot: Slot) => edit(slot === "rotate" ? { field: "rotate", value: { type: "none" } } : { field: "action", value: { trigger: slot, action: { type: "none" } } });
  const slots = zonesFor(target).map(([slot]) => slot);
  // nessuna riga è aperta finché non la scegli; sceglierla di nuovo la richiude
  const chosen = lit && slots.includes(lit) ? lit : null;
  const set = (value: Action) => edit({ field: "action", value: { trigger: chosen as Gesture, action: value } });

  const settings = () => {
    if (!chosen) return null;
    if (chosen === "rotate") {
      if (!control || control.rotate.type === "none") return <p className="libhint">{t("Drag here from the catalogue a volume, the brightness or “Left and right actions”.")}</p>;
      return <Rotation control={control} edit={edit} screen={screen} folders={folders("tap")} />;
    }
    const now = action(chosen);
    if (now.type === "none") return <p className="libhint">{t("Drag an action onto this row, or tap it in the catalogue.")}</p>;
    return (
      <ActionPicker
        quiet
        label={t(LABELS[chosen])}
        action={now}
        screen={screen}
        app={appName}
        onChange={set}
        onAssign={chosen === "tap" ? (value, title, image) => edit({ field: "assign", value: { trigger: "tap", action: value, title, image } }) : undefined}
        bare={!!key && !key.title && !key.has_image}
        folders={folders(chosen)}
        lcd={target.kind === "key" && chosen === "tap"}
      />
    );
  };

  return (
    <div className={`pop ${place.side}`} style={{ left: place.left, top: place.top, width: WIDTH }} role="dialog" aria-label={name}>
      <i className="arrow" style={{ top: place.arrow }} />
      <div className="inside" key={which} ref={box} style={place.room ? { maxHeight: place.room } : undefined}>
        <div className="editor-head">
          {key ? <img src={key.image} alt="" /> : <RoundPreview control={control!} />}
          <div>
            <h3>{name}</h3>
            <p className="muted">{data.action || t("No action")}</p>
          </div>
          <button type="button" className="btn ico" aria-label={t("Close")} title={t("Close")} onClick={onClose}>
            <Icon name="x" />
          </button>
        </div>
        {control && (
          <div className="field">
            <span>{t("Applies to")}</span>
            <Segments
              options={[["all", t("Whole profile")], ["here", at.folder ? t("This folder only") : t("This page only")]]}
              value={control.local ? "here" : "all"}
              onChange={(value) => edit({ field: "local", value: value === "here" })}
            />
          </div>
        )}
        <Tabs options={[["actions", t("Action")], ["look", t("Appearance")]]} value={tab} onChange={onTab} />
        {tab === "look" ? (
          key ? (
            <KeyAppearance at={at} target={target} icons={icons} edit={edit} onError={onError} data={key} walled={false} />
          ) : (
            <ControlAppearance at={at} target={target} icons={icons} edit={edit} onError={onError} data={control!} />
          )
        ) : (
          <>
            <div className="slots">
              {slots.map((slot) => {
                const words = text(slot);
                const entry = slot === "rotate" ? undefined : entryOf(action(slot));
                return (
                  <div key={slot} className="step">
                    <div className={`slot${slot === chosen ? " on" : ""}`} data-slot={slot}>
                      <button type="button" className="slot-pick" role="radio" aria-checked={slot === chosen} onClick={() => onLit(slot === chosen ? null : slot)}>
                        <span className="gi">
                          <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: all.get(entry?.icon ?? GESTURE_ICONS[slot]) ?? "" }} />
                        </span>
                        <span className="text">
                          <span className="gn">{target.kind === "knob" && slot === "tap" ? t("Press") : t(LABELS[slot])}</span>
                          <Words words={words} />
                        </span>
                      </button>
                      {words && (
                        <button type="button" className="slot-clear" aria-label={t("Remove: {0}", t(LABELS[slot]))} title={t("Remove")} onClick={() => clear(slot)}>
                          ×
                        </button>
                      )}
                    </div>
                    {slot === chosen && <div className="settings">{settings()}</div>}
                  </div>
                );
              })}
            </div>
            {data.double && <small className="muted">{t("With a double tap set, the single tap waits a moment before running.")}</small>}
          </>
        )}
        <button type="button" className="btn danger wide" onClick={() => edit({ field: "clear" })}>
          <Icon name="trash" />
          {clearLabel}
        </button>
      </div>
    </div>
  );
}
