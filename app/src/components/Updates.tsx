import { invoke } from "@tauri-apps/api/core";

import { send } from "../commands";
import type { Updates as State } from "../useUpdate";

/** La sezione «Aggiornamenti» della vista Dispositivo. */
export function Updates({ automatic, updates }: { automatic: boolean; updates: State }) {
  const { found, busy, error, checked, check, install } = updates;
  const next = found?.available;

  return (
    <>
      <h2>Aggiornamenti</h2>
      <label className="check">
        <input type="checkbox" checked={automatic} onChange={(e) => send({ type: "set_check_updates", on: e.target.checked })} />
        Controlla da solo se c'è una versione nuova
      </label>
      <div className="row">
        <button type="button" className="btn" disabled={busy !== null} onClick={() => check(true)}>
          {busy === "check" ? "Controllo..." : "Controlla ora"}
        </button>
        {next && found.installable && (
          <button type="button" className="btn primary" disabled={busy !== null} onClick={install}>
            {busy === "install" ? "Scarico..." : `Installa la ${next}`}
          </button>
        )}
        {next && !found.installable && (
          <button type="button" className="btn primary" onClick={() => void invoke("update_page")}>
            Scarica la {next}
          </button>
        )}
      </div>
      <p className="note" role="status">
        {error ||
          (next
            ? found.installable
              ? `C'è la versione ${next}, tu hai la ${found.current}. «Installa» la scarica, chiude l'app e la riavvia aggiornata; i profili restano.`
              : `C'è la versione ${next}, tu hai la ${found.current}. Questa copia non è installata, quindi non si aggiorna da sé.`
            : found
              ? `Hai la ${found.current}: non ce ne sono di più nuove (controllato alle ${checked}).`
              : "Il controllo legge un file su GitHub, senza inviare niente di tuo. Si installa solo quando lo dici tu.")}
      </p>
    </>
  );
}
