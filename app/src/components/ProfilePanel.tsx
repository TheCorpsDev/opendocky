import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import { useBackup } from "../useBackup";
import { send } from "../commands";
import type { Action, Screen } from "../types";
import { AppChooser } from "./AppChooser";
import { Draft } from "./Draft";
import { ProfileIcon } from "./ProfileIcon";

interface Props {
  screen: Screen;
  icons: [string, string][];
  onClose: () => void;
  onError: (message: string) => void;
}

/** Le impostazioni del profilo che si sta guardando, nel riquadro a destra. */
export function ProfilePanel({ screen, icons, onClose, onError }: Props) {
  const profile = screen.profiles.find((p) => p.id === screen.profile);
  const [sure, setSure] = useState(false);
  const backup = useBackup();
  const { setMessage } = backup;
  // la conferma vale per questo profilo e per pochi secondi
  useEffect(() => {
    setSure(false);
    setMessage("");
  }, [screen.profile, setMessage]);
  useEffect(() => {
    if (!sure) return;
    const timer = window.setTimeout(() => setSure(false), 4000);
    return () => window.clearTimeout(timer);
  }, [sure]);
  if (!profile) return null;

  const run = (command: Parameters<typeof send>[0]) => send(command).catch((e) => onError(String(e)));
  const setApp = (app: string | null, name: string | null) => run({ type: "set_profile_app", profile: profile.id, app, name });
  const setLook = (icon: string | null, image: string | null) => run({ type: "set_profile_look", profile: profile.id, icon, image });
  const choose = async (file: File | undefined) => {
    if (!file) return;
    try {
      await setLook(null, await invoke<string>("import_image", new Uint8Array(await file.arrayBuffer())));
    } catch (e) {
      onError(String(e));
    }
  };
  const automatic = !profile.icon && !profile.image;

  return (
    <>
      <div className="profile-head">
        <div>
          <h3>{profile.name}</h3>
          <p className="muted">Impostazioni del profilo</p>
        </div>
        <button type="button" className="btn" onClick={onClose}>
          Chiudi
        </button>
      </div>

      <div className="field block">
        <span>Nome</span>
        <Draft key={profile.id} label="Nome del profilo" required maxLength={40} value={profile.name} onCommit={(name) => run({ type: "rename_profile", profile: profile.id, name })} />
      </div>

      <div className="field block">
        <span>Icona</span>
        <div className="profile-look">
          <ProfileIcon profile={profile} system={screen.default_profile === profile.id} icons={new Map(icons)} />
          <button type="button" className={`btn${automatic ? " on" : ""}`} aria-pressed={automatic} onClick={() => setLook(null, null)}>
            Automatica
          </button>
          <label className={`btn${profile.image ? " on" : ""}`}>
            Immagine…
            <input
              type="file"
              accept="image/png,image/jpeg,image/gif,image/webp,image/svg+xml,image/bmp,.ico"
              hidden
              onChange={(e) => {
                choose(e.target.files?.[0]);
                e.target.value = "";
              }}
            />
          </label>
        </div>
        <div className="icons">
          {icons.map(([name, markup]) => (
            <button key={name} type="button" title={name} aria-label={`Icona ${name}`} className={profile.icon === name ? "on" : ""} onClick={() => setLook(name, null)}>
              {/* icone integrate nell'app, non provengono dall'esterno */}
              <svg viewBox="0 0 24 24" dangerouslySetInnerHTML={{ __html: markup }} />
            </button>
          ))}
        </div>
        <small className="muted">«Automatica» è il logo dell'app che attiva il profilo, se ne ha una.</small>
      </div>

      <div className="field block">
        <span>Profilo di sistema</span>
        {screen.default_profile === profile.id ? (
          <small className="muted">È questo: si usa quando davanti non c'è un'app con un suo profilo, anche riducendola o chiudendola.</small>
        ) : profile.app ? (
          <small className="muted">Un profilo che si attiva con un'app non può esserlo.</small>
        ) : (
          <button type="button" className="btn" onClick={() => run({ type: "set_default_profile", profile: profile.id })}>
            Usa questo come profilo di sistema
          </button>
        )}
      </div>

      <div className="field block">
        <span>Si attiva con</span>
        <AppChooser path={profile.app ?? ""} name={profile.app_name ?? ""} onChange={(action: Action) => action.type === "open_app" && setApp(action.path, action.name)} />
        {profile.app ? (
          <button type="button" className="btn" onClick={() => setApp(null, null)}>
            Nessuna app
          </button>
        ) : (
          <small className="muted">Con un'app scelta, il profilo parte ogni volta che la porti davanti. Lasciandola, riducendola o chiudendola si torna a quello di sistema.</small>
        )}
      </div>

      <div className="row">
        <button type="button" className="btn" onClick={() => run({ type: "duplicate_profile", profile: profile.id })}>
          Duplica
        </button>
        <button type="button" className="btn" onClick={() => void backup.exportProfiles(profile.name, [profile.id])}>
          Esporta
        </button>
        <button
          type="button"
          className="btn danger"
          disabled={screen.profiles.length <= 1}
          title="Elimina il profilo; una copia resta tra quelle di sicurezza"
          onClick={() => {
            if (!sure) return setSure(true);
            setSure(false);
            run({ type: "remove_profile", profile: profile.id });
          }}
        >
          {sure ? "Sicuro? Elimina" : "Elimina"}
        </button>
      </div>
      {backup.message && (
        <small className="muted" role="status">
          {backup.message}
        </small>
      )}
      {backup.dialog}
    </>
  );
}
