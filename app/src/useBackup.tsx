import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useState } from "react";

import { BackupDialog, type Ask, type Preview } from "./components/BackupDialog";

const filters = [{ name: "Profili di OpenDocky", extensions: ["json"] }];

/** Esportare e importare profili: `message` è l'esito da mostrare, `dialog` la domanda sulle password. */
export function useBackup() {
  const [message, setMessage] = useState("");
  const [ask, setAsk] = useState<Ask | null>(null);
  const failed = (e: unknown) => setMessage(String(e));

  const write = async (name: string, ids: string[], password: string | null) => {
    // solo lettere e numeri, uniti da trattini: "opendocky-backup.json", "opendocky-backup-spotify.json"
    const part = name.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "");
    const path = await save({ defaultPath: `${["opendocky-backup", part].filter(Boolean).join("-")}.json`, filters });
    if (!path) return;
    const count = await invoke<number>("export_profiles", { path, ids, password });
    setMessage(count === 1 ? "Profilo esportato." : `${count} profili esportati.`);
  };

  /** Nessun id = tutti, e il nome nel file non serve. */
  const exportProfiles = async (name: string, ids: string[]) => {
    setMessage("");
    try {
      const secrets = await invoke<number>("export_secrets", { ids });
      if (!secrets) return await write(name, ids, null);
      setAsk({
        kind: "export",
        secrets,
        done: async (password) => {
          await write(name, ids, password);
          setAsk(null);
        },
      });
    } catch (e) {
      failed(e);
    }
  };

  const bring = async (path: string, password: string | null, replace: boolean) => {
    const { added, lost } = await invoke<{ added: number; lost: number }>("import_profiles", { path, password, replace });
    const done = replace ? "Profili sostituiti con quelli del file" : added === 1 ? "Un profilo aggiunto" : `${added} profili aggiunti`;
    const redo = lost === 0 ? "" : lost === 1 ? " Una password non è leggibile qui: va rimessa." : ` ${lost} password non sono leggibili qui: vanno rimesse.`;
    setMessage(`${done}: controlla cosa fanno i tasti prima di usarli.${redo}`);
  };

  /** Fa vedere cosa c'è nel file; si importa solo dopo la scelta. */
  const show = async (path: string, password: string | null) => {
    const preview = await invoke<Preview>("preview_profiles", { path, password });
    setAsk({
      kind: "preview",
      preview,
      done: async (replace) => {
        await bring(path, password, replace);
        setAsk(null);
      },
    });
  };

  const importProfiles = async () => {
    setMessage("");
    try {
      const path = await open({ filters, multiple: false, directory: false });
      if (!path) return;
      if (!(await invoke<boolean>("bundle_locked", { path }))) return await show(path, null);
      setAsk({ kind: "password", done: (password) => show(path, password) });
    } catch (e) {
      failed(e);
    }
  };

  const dialog = ask && <BackupDialog key={ask.kind} ask={ask} onClose={() => setAsk(null)} />;
  return { exportProfiles, importProfiles, message, setMessage, dialog };
}
