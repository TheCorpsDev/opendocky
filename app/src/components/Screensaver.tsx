import { invoke } from "@tauri-apps/api/core";
import { useRef } from "react";

import { send } from "../commands";
import type { Screensaver } from "../types";
import { Segments } from "./Appearance";
import { Group, Icon, MiniScreen, Row, Select } from "./kit";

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
    <>
      <div className="field wide">
        <span>Cosa mostrare</span>
        <Segments
          options={[
            ["never", "Mai", <MiniScreen kind="never" />],
            ["clock", "Orologio", <MiniScreen kind="clock" />],
            ["emblem", "Emblema", <MiniScreen kind="emblem" />],
            ["own", "Immagine", <MiniScreen kind="image" />],
            ["dark", "Spento", <MiniScreen kind="dark" />],
          ]}
          value={value}
          onChange={(next) => {
            if (next === "own") file.current?.click();
            else set(next === "emblem" ? { kind: "image", image: "emblem" } : { kind: next });
          }}
        />
        <small className="muted">
          {value === "never" && "I tasti restano sempre come li hai messi."}
          {value === "own" && "Per cambiare immagine premi di nuovo «Immagine»."}
          {value === "dark" && "Si vede come con «Spegni i display»."}
        </small>
      </div>
      {value !== "never" && (
        <Group>
          <Row title="Dopo" desc="Parte quando non tocchi il dispositivo per questo tempo. Mouse e tastiera del PC non contano.">
            <Select aria-label="Dopo quanto parte" value={minutes} onChange={(e) => set(chosen, Number(e.target.value))}>
              {[...new Set([...MINUTES, minutes])]
                .sort((a, b) => a - b)
                .map((m) => (
                  <option key={m} value={m}>
                    {m === 1 ? "1 minuto" : `${m} minuti`}
                  </option>
                ))}
            </Select>
          </Row>
          <Row title="Provalo adesso" desc="Il primo tocco lo chiude e basta.">
            <button type="button" className="btn" onClick={() => send({ type: "try_screensaver" }).catch((e) => onError(String(e)))}>
              <Icon name="play" />
              Prova
            </button>
          </Row>
        </Group>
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
    </>
  );
}
