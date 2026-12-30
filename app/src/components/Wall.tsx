import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

import { send } from "../commands";
import type { Location } from "../types";
import { ColorPicker } from "./ColorPicker";
import { t, type Msg } from "../i18n";
import { placeOf } from "../place";

/** I colori di tutti i giorni per uno sfondo a tinta unita. */
const CLASSIC: [string, Msg][] = [
  ["#000000", "Black"],
  ["#1E2230", "Night"],
  ["#6B7280", "Grey"],
  ["#FFFFFF", "White"],
  ["#C62828", "Red"],
  ["#E0702B", "Orange"],
  ["#E0A526", "Yellow"],
  ["#1F8F5F", "Green"],
  ["#1E5BD8", "Blue"],
  ["#7A45B8", "Purple"],
];

/** Lo sfondo unico della pagina (o cartella) in vista: un'immagine divisa sui 6 tasti. */
export function Wall({ at, wall, onError, inline }: { at: Location; wall: string | null; onError: (message: string) => void; inline?: boolean }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const file = useRef<HTMLInputElement>(null);
  const where = placeOf(at);
  const color = wall?.startsWith("color:") ? wall.slice(6) : null;
  // si chiude cambiando schermata, cliccando fuori o con Esc
  useEffect(() => setOpen(false), [where]);
  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => !box.current?.contains(e.target as Node) && !(e.target as HTMLElement).closest(".color-picker") && setOpen(false);
    // con il selettore di colore aperto, Esc chiude quello e basta
    const escape = (e: KeyboardEvent) => e.key === "Escape" && !document.querySelector(".color-picker:popover-open") && setOpen(false);
    window.addEventListener("pointerdown", outside);
    window.addEventListener("keydown", escape);
    return () => {
      window.removeEventListener("pointerdown", outside);
      window.removeEventListener("keydown", escape);
    };
  }, [open]);

  const set = (value: string | null) => {
    setOpen(false);
    send({ type: "set_wall", at, wall: value }).catch((e) => onError(String(e)));
  };
  const choose = async (picked: File | undefined) => {
    if (!picked) return;
    try {
      set(await invoke<string>("import_wall", new Uint8Array(await picked.arrayBuffer())));
    } catch (e) {
      onError(String(e));
    }
  };

  const options = (
    <>
      <button type="button" className="btn" aria-pressed={wall === "emblem"} onClick={() => set("emblem")}>
        {t("OpenDocky emblem")}
      </button>
      <button type="button" className="btn" aria-pressed={!!wall && wall !== "emblem" && !color} onClick={() => file.current?.click()}>
        {t("Choose a picture")}
      </button>
      <div className="field">
        <span>{t("Solid colour")}</span>
        <div className="swatches">
          {CLASSIC.map(([value, name]) => (
            <button key={value} type="button" className={color?.toUpperCase() === value ? "on" : ""} style={{ background: value }} aria-label={t(name)} title={t(name)} onClick={() => send({ type: "set_wall", at, wall: `color:${value}` }).catch((e) => onError(String(e)))} />
          ))}
          <ColorPicker value={color ?? "#2B3140"} custom={!!color && !CLASSIC.some(([value]) => value === color.toUpperCase())} onChange={(next) => send({ type: "set_wall", at, wall: `color:${next}` }).catch((e) => onError(String(e)))} />
        </div>
      </div>
      {wall && (
        <button type="button" className="btn danger" onClick={() => set(null)}>
          {t("Remove the wallpaper")}
        </button>
      )}
      {!inline && <small className="muted">{t("One picture split across the 6 keys of this page: it replaces their colours, icons and titles stay on top.")}</small>}
    </>
  );
  const picker = (
    <input
      ref={file}
      type="file"
      hidden
      accept="image/*"
      onChange={(e) => {
        void choose(e.target.files?.[0]);
        e.target.value = "";
      }}
    />
  );

  if (inline) {
    return (
      <div className="wall-inline">
        {options}
        {picker}
      </div>
    );
  }

  return (
    <div className="wall" ref={box}>
      <button type="button" className={`btn${wall ? " on" : ""}`} aria-expanded={open} onClick={() => setOpen(!open)}>
        {wall ? t("Single wallpaper: on") : t("Single wallpaper on the 6 keys")}
      </button>
      {open && <div className="wall-menu">{options}</div>}
      {picker}
    </div>
  );
}
