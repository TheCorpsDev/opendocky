import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

import { send } from "../commands";
import type { Location } from "../types";
import { ColorPicker } from "./ColorPicker";

/** I colori di tutti i giorni per uno sfondo a tinta unita. */
const CLASSIC: [string, string][] = [
  ["#000000", "Nero"],
  ["#1E2230", "Notte"],
  ["#6B7280", "Grigio"],
  ["#FFFFFF", "Bianco"],
  ["#C62828", "Rosso"],
  ["#E0702B", "Arancio"],
  ["#E0A526", "Giallo"],
  ["#1F8F5F", "Verde"],
  ["#1E5BD8", "Blu"],
  ["#7A45B8", "Viola"],
];

/** Lo sfondo unico della pagina (o cartella) in vista: un'immagine divisa sui 6 tasti. */
export function Wall({ at, wall, onError, inline }: { at: Location; wall: string | null; onError: (message: string) => void; inline?: boolean }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const file = useRef<HTMLInputElement>(null);
  const where = `${at.profile}/${at.page}/${at.folder}`;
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
        Emblema di OpenDocky
      </button>
      <button type="button" className="btn" aria-pressed={!!wall && wall !== "emblem" && !color} onClick={() => file.current?.click()}>
        Scegli un'immagine
      </button>
      <div className="field">
        <span>Tinta unita</span>
        <div className="swatches">
          {CLASSIC.map(([value, name]) => (
            <button key={value} type="button" className={color?.toUpperCase() === value ? "on" : ""} style={{ background: value }} aria-label={name} title={name} onClick={() => send({ type: "set_wall", at, wall: `color:${value}` }).catch((e) => onError(String(e)))} />
          ))}
          <ColorPicker value={color ?? "#2B3140"} custom={!!color && !CLASSIC.some(([value]) => value === color.toUpperCase())} onChange={(next) => send({ type: "set_wall", at, wall: `color:${next}` }).catch((e) => onError(String(e)))} />
        </div>
      </div>
      {wall && (
        <button type="button" className="btn danger" onClick={() => set(null)}>
          Togli lo sfondo
        </button>
      )}
      {!inline && <small className="muted">Un'immagine sola divisa sui 6 tasti di questa pagina: prende il posto dei colori, icone e titoli restano sopra.</small>}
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
        {wall ? "Sfondo unico: attivo" : "Sfondo unico sui 6 tasti"}
      </button>
      {open && <div className="wall-menu">{options}</div>}
      {picker}
    </div>
  );
}
