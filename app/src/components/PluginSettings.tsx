import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import { send } from "../commands";
import { Hotkey } from "./ActionPicker";

/** Le scorciatoie di Discord: il tasto le preme, non sa se si è muti. Vuote, vale quella che Discord ha già. */
export function DiscordSettings({ mute, deafen, camera }: { mute: string[]; deafen: string[]; camera: string[] }) {
  return (
    <>
      <p className="note">Di partenza muto e audio usano le scorciatoie che Discord ha già. Se nelle sue impostazioni («Keybinds») ne hai scelte altre, scrivile qui. La webcam in Discord non ne ha: assegnane una e scrivila qui.</p>
      <div className="field">
        <span>Muto</span>
        <Hotkey placeholder="Ctrl + Maiusc + M" keys={mute} onChange={(keys) => send({ type: "set_discord", op: "mute", keys })} />
      </div>
      <div className="field">
        <span>Audio</span>
        <Hotkey placeholder="Ctrl + Maiusc + D" keys={deafen} onChange={(keys) => send({ type: "set_discord", op: "deafen", keys })} />
      </div>
      <div className="field">
        <span>Webcam</span>
        <Hotkey placeholder="Nessuna" keys={camera} onChange={(keys) => send({ type: "set_discord", op: "camera", keys })} />
      </div>
      <p className="note">I tasti premono la scorciatoia: non mostrano se sei muto o se la webcam è accesa.</p>
    </>
  );
}

interface ClaudeStatus {
  folder: string;
  seconds: number | null;
}

function ago(seconds: number) {
  if (seconds < 90) return "meno di due minuti fa";
  if (seconds < 3600) return `${Math.round(seconds / 60)} minuti fa`;
  if (seconds < 2 * 3600) return "più di un'ora fa";
  return seconds < 86400 ? `${Math.floor(seconds / 3600)} ore fa` : "più di un giorno fa";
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
      <p className="note">Claude Code si collega con un piccolo comando chiamato dai suoi hook. Nelle istruzioni, al posto di $FOLDER va questa cartella:</p>
      {status && <code className="path-value">{status.folder}</code>}
      <p className="note">{status && (status.seconds === null ? "Non è ancora arrivato nessun segnale." : `Ultimo segnale: ${ago(status.seconds)}.`)}</p>
      <div className="row">
        <button type="button" className="btn" onClick={() => invoke("claude_guide").catch((e) => setError(String(e)))}>
          Apri le istruzioni
        </button>
      </div>
      {error && <p className="note">{error}</p>}
    </>
  );
}
