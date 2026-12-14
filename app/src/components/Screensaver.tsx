import { invoke } from "@tauri-apps/api/core";
import { useRef } from "react";

import { send } from "../commands";
import type { Screensaver } from "../types";
import { Segments } from "./Appearance";

const MINUTES = [1, 2, 5, 10, 30, 60];

/** Il salvaschermo: cosa mostrare, dopo quanto, e un pulsante per vederlo subito. */
export function ScreensaverSettings({ chosen, minutes, onError }: { chosen: Screensaver; minutes: number; onError: (message: string) => void }) {
  const file = useRef<HTMLInputElement>(null);
  const value = chosen.kind !== "image" ? chosen.kind : chosen.image === "emblem" ? "emblem" : "own";
  const set = (screensaver: Screensaver, after = minutes) => {
    send({ type: "set_screensaver", screensaver, minutes: after }).catch((e) => onError(String(e)));
  };
  const choose = async (picked: File | undefined) => {
    if (!picked) return;
    try {
      set({ kind: "image", image: await invoke<string>("import_wall", new Uint8Array(await picked.arrayBuffer())) });
    } catch (e) {
      onError(String(e));
    }
  };

  return (
    <div className="screen-off">
      <span>Salvaschermo</span>
      <Segments
        options={[
          ["never", "Mai"],
          ["clock", "Orologio"],
          ["emblem", "Emblema"],
          ["own", "Un'immagine…"],
          ["dark", "Spento"],
        ]}
        value={value}
        onChange={(next) => {
          if (next === "own") file.current?.click();
          else set(next === "emblem" ? { kind: "image", image: "emblem" } : { kind: next });
        }}
      />
      {value !== "never" && (
        <div className="row field after">
          <label className="named">
            Dopo
            <select value={minutes} onChange={(e) => set(chosen, Number(e.target.value))}>
              {[...new Set([...MINUTES, minutes])]
                .sort((a, b) => a - b)
                .map((m) => (
                  <option key={m} value={m}>
                    {m === 1 ? "1 minuto" : `${m} minuti`}
                  </option>
                ))}
            </select>
          </label>
          <button type="button" className="btn" onClick={() => send({ type: "try_screensaver" }).catch((e) => onError(String(e)))}>
            Prova
          </button>
        </div>
      )}
      <p className="note">
        {value === "never"
          ? "I tasti restano sempre come li hai messi."
          : "Parte quando non tocchi il dispositivo per questo tempo (mouse e tastiera del PC non contano). Il primo tocco lo chiude e basta."}
        {value === "dark" && " Si vede come con «Spegni i display»."}
      </p>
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
