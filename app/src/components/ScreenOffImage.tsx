import { invoke } from "@tauri-apps/api/core";
import { useRef } from "react";

import { send } from "../commands";
import { Segments } from "./Appearance";
import { MiniScreen } from "./kit";

/** Cosa mostrano i 6 display dopo «Spegni i display»: niente, l'emblema o un'immagine propria. */
export function ScreenOffImage({ chosen, onError }: { chosen: string | null; onError: (message: string) => void }) {
  const file = useRef<HTMLInputElement>(null);
  const own = !!chosen && chosen !== "emblem";
  const set = (image: string | null) => {
    send({ type: "set_screen_off_image", image }).catch((e) => onError(String(e)));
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
    <div className="field wide">
      <span>Con «Spegni i display» mostra</span>
      <Segments
        options={[
          ["none", "Niente", <MiniScreen kind="dark" />],
          ["emblem", "Emblema", <MiniScreen kind="emblem" />],
          ["own", "Un'immagine", <MiniScreen kind="image" />],
        ]}
        value={!chosen ? "none" : own ? "own" : "emblem"}
        onChange={(value) => (value === "own" ? file.current?.click() : set(value === "emblem" ? "emblem" : null))}
      />
      <small className="muted">
        {own && "Per cambiare immagine premi di nuovo «Un'immagine». "}
        L'immagine è divisa sui 6 tasti e li lascia accesi; un tocco riporta i comandi. Con l'interruttore qui sopra attivo, a PC bloccato restano neri.
      </small>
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
