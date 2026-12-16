import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useState } from "react";

import { BackupDialog, type Ask, type Preview } from "./components/BackupDialog";
import { t } from "./i18n";

const filters = () => [{ name: t("OpenDocky profiles"), extensions: ["json"] }];

/** Esportare e importare profili: `message` è l'esito da mostrare, `dialog` la domanda sulle password. */
export function useBackup() {
  const [message, setMessage] = useState("");
  const [ask, setAsk] = useState<Ask | null>(null);
  const failed = (e: unknown) => setMessage(String(e));

  const write = async (name: string, ids: string[], password: string | null) => {
    // solo lettere e numeri, uniti da trattini: "opendocky-backup.json", "opendocky-backup-spotify.json"
    const part = name.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "");
    const path = await save({ defaultPath: `${["opendocky-backup", part].filter(Boolean).join("-")}.json`, filters: filters() });
    if (!path) return;
    const count = await invoke<number>("export_profiles", { path, ids, password });
    setMessage(count === 1 ? t("Profile exported.") : t("{0} profiles exported.", count));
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
    const done = replace ? t("Profiles replaced with the ones in the file") : added === 1 ? t("One profile added") : t("{0} profiles added", added);
    const redo = lost === 0 ? "" : lost === 1 ? t(" One password cannot be read here: it has to be typed again.") : t(" {0} passwords cannot be read here: they have to be typed again.", lost);
    setMessage(`${t("{0}: check what the keys do before using them.", done)}${redo}`);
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
      const path = await open({ filters: filters(), multiple: false, directory: false });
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
