import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import { send } from "../commands";
import { Hotkey } from "./ActionPicker";
import { t } from "../i18n";

/** Le scorciatoie di Discord: il tasto le preme, non sa se si è muti. Vuote, vale quella che Discord ha già. */
export function DiscordSettings({ mute, deafen, camera }: { mute: string[]; deafen: string[]; camera: string[] }) {
  return (
    <>
      <p className="note">{t("To start with, mute and deafen use the shortcuts Discord already has. If you picked others in its settings (“Keybinds”), type them here. The webcam has none in Discord: assign one and type it here.")}</p>
      <div className="field">
        <span>{t("Mute")}</span>
        <Hotkey placeholder={t("Ctrl + Shift + M")} keys={mute} onChange={(keys) => send({ type: "set_discord", op: "mute", keys })} />
      </div>
      <div className="field">
        <span>{t("Deafen")}</span>
        <Hotkey placeholder={t("Ctrl + Shift + D")} keys={deafen} onChange={(keys) => send({ type: "set_discord", op: "deafen", keys })} />
      </div>
      <div className="field">
        <span>{t("Webcam")}</span>
        <Hotkey placeholder={t("None")} keys={camera} onChange={(keys) => send({ type: "set_discord", op: "camera", keys })} />
      </div>
      <p className="note">{t("The keys press the shortcut: they do not show whether you are muted or the webcam is on.")}</p>
    </>
  );
}

interface ClaudeStatus {
  folder: string;
  seconds: number | null;
}

function ago(seconds: number) {
  if (seconds < 90) return t("less than two minutes ago");
  if (seconds < 3600) return t("{0} minutes ago", Math.round(seconds / 60));
  if (seconds < 2 * 3600) return t("more than an hour ago");
  return seconds < 86400 ? t("{0} hours ago", Math.floor(seconds / 3600)) : t("more than a day ago");
}

/** Come si collega Claude Code e se si è già fatto sentire. */
export function ClaudeSettings() {
  const [status, setStatus] = useState<ClaudeStatus | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    const read = () => invoke<ClaudeStatus>("claude_status").then(setStatus, (e) => setError(String(e)));
    read();
    const timer = window.setInterval(read, 5000);
    return () => window.clearInterval(timer);
  }, []);

  return (
    <>
      <p className="note">{t("Claude Code connects with a small command called by its hooks. In the instructions, $FOLDER is replaced by this folder:")}</p>
      {status && <code className="path-value">{status.folder}</code>}
      <p className="note">{status && (status.seconds === null ? t("No signal has arrived yet.") : t("Last signal: {0}.", ago(status.seconds)))}</p>
      <div className="row">
        <button type="button" className="btn" onClick={() => invoke("claude_guide").catch((e) => setError(String(e)))}>
          {t("Open the instructions")}
        </button>
      </div>
      {error && <p className="note">{error}</p>}
    </>
  );
}
