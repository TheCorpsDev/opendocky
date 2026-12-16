import { invoke } from "@tauri-apps/api/core";
import { useRef } from "react";

import { send } from "../commands";
import type { Screensaver } from "../types";
import { Segments } from "./Appearance";
import { Group, Icon, MiniScreen, Row, Select } from "./kit";
import { t } from "../i18n";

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
        <span>{t("What to show")}</span>
        <Segments
          options={[
            ["never", t("Never"), <MiniScreen kind="never" />],
            ["clock", t("Clock"), <MiniScreen kind="clock" />],
            ["emblem", t("Emblem"), <MiniScreen kind="emblem" />],
            ["own", t("Picture"), <MiniScreen kind="image" />],
            ["dark", t("Off"), <MiniScreen kind="dark" />],
          ]}
          value={value}
          onChange={(next) => {
            if (next === "own") file.current?.click();
            else set(next === "emblem" ? { kind: "image", image: "emblem" } : { kind: next });
          }}
        />
        <small className="muted">
          {value === "never" && t("The keys always stay as you set them.")}
          {value === "own" && t("To change the picture press “Picture” again.")}
          {value === "dark" && t("It looks as with “Turn the displays off”.")}
        </small>
      </div>
      {value !== "never" && (
        <Group>
          <Row title={t("After")} desc={t("Starts when you do not touch the device for this long. The PC's mouse and keyboard do not count.")}>
            <Select aria-label={t("How long before it starts")} value={minutes} onChange={(e) => set(chosen, Number(e.target.value))}>
              {[...new Set([...MINUTES, minutes])]
                .sort((a, b) => a - b)
                .map((m) => (
                  <option key={m} value={m}>
                    {m === 1 ? t("1 minute") : t("{0} minutes", m)}
                  </option>
                ))}
            </Select>
          </Row>
          <Row title={t("Try it now")} desc={t("The first touch just closes it.")}>
            <button type="button" className="btn" onClick={() => send({ type: "try_screensaver" }).catch((e) => onError(String(e)))}>
              <Icon name="play" />
              {t("Try")}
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
