import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

import { send } from "../commands";
import type { Location } from "../types";

/** Lo sfondo unico della pagina (o cartella) in vista: un'immagine divisa sui 6 tasti. */
export function Wall({ at, wall, onError }: { at: Location; wall: string | null; onError: (message: string) => void }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const file = useRef<HTMLInputElement>(null);
  const where = `${at.profile}/${at.page}/${at.folder}`;
  // si chiude cambiando schermata, cliccando fuori o con Esc
  useEffect(() => setOpen(false), [where]);
  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    const escape = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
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

  return (
    <div className="wall" ref={box}>
      <button type="button" className={`btn${wall ? " on" : ""}`} aria-expanded={open} onClick={() => setOpen(!open)}>
        {wall ? "Sfondo unico: attivo" : "Sfondo unico sui 6 tasti"}
      </button>
      {open && (
        <div className="wall-menu">
          <button type="button" className="btn" aria-pressed={wall === "emblem"} onClick={() => set("emblem")}>
            Emblema di OpenDocky
          </button>
          <button type="button" className="btn" aria-pressed={!!wall && wall !== "emblem"} onClick={() => file.current?.click()}>
            Scegli un'immagine…
          </button>
          {wall && (
            <button type="button" className="btn danger" onClick={() => set(null)}>
              Togli lo sfondo
            </button>
          )}
          <small className="muted">Un'immagine sola divisa sui 6 tasti di questa pagina: prende il posto dei colori, icone e titoli restano sopra.</small>
        </div>
      )}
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
    </div>
  );
}
