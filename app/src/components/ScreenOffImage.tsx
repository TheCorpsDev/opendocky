import { invoke } from "@tauri-apps/api/core";
import { useRef } from "react";

import { send } from "../commands";
import { Segments } from "./Appearance";
import { MiniScreen } from "./kit";
import { t } from "../i18n";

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
      <span>{t("With “Turn the displays off” show")}</span>
      <Segments
        options={[
          ["none", t("Nothing"), <MiniScreen kind="dark" />],
          ["emblem", t("Emblem"), <MiniScreen kind="emblem" />],
          ["own", t("A picture"), <MiniScreen kind="image" />],
        ]}
        value={!chosen ? "none" : own ? "own" : "emblem"}
        onChange={(value) => (value === "own" ? file.current?.click() : set(value === "emblem" ? "emblem" : null))}
      />
      <small className="muted">
        {own && t("To change the picture press “A picture” again.")}
        {t("The picture is split across the 6 keys and leaves them lit; a tap brings the controls back. With the switch above on, they stay black while the PC is locked.")}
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
