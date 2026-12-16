import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import { useBackup } from "../useBackup";
import { send } from "../commands";
import type { Action, Screen } from "../types";
import { AppChooser } from "./AppChooser";
import { Draft } from "./Draft";
import { Group, Icon, IconGrid, Row, SwitchRow } from "./kit";
import { ProfileIcon } from "./ProfileIcon";
import { t } from "../i18n";

interface Props {
  screen: Screen;
  icons: [string, string][];
  onClose: () => void;
  onError: (message: string) => void;
}

/** Le impostazioni del profilo che si sta guardando, nella finestra. */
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
  const system = screen.default_profile === profile.id;

  return (
    <>
      <div className="profile-head">
        <div>
          <h3>{profile.name}</h3>
          <p className="muted">{t("Profile settings")}</p>
        </div>
        <button type="button" className="btn ico" aria-label={t("Close")} title={t("Close")} onClick={onClose}>
          <Icon name="x" />
        </button>
      </div>

      <label className="field">
        <span>{t("Name")}</span>
        <Draft key={profile.id} label={t("Profile name")} required maxLength={40} value={profile.name} onCommit={(name) => run({ type: "rename_profile", profile: profile.id, name })} />
      </label>

      <div className="field">
        <span>{t("Icon")}</span>
        <div className="profile-look">
          <ProfileIcon profile={profile} system={system} icons={new Map(icons)} />
          <button type="button" className={`btn${automatic ? " on" : ""}`} aria-pressed={automatic} onClick={() => setLook(null, null)}>
            {t("Automatic")}
          </button>
          <label className={`btn${profile.image ? " on" : ""}`}>
            <Icon name="image" />
            {t("Choose a picture")}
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
        <IconGrid icons={icons} chosen={profile.icon} onPick={(name) => setLook(name, null)} />
        <small className="muted">{t("“Automatic” is the logo of the app that activates the profile, if it has one.")}</small>
      </div>

      <Group>
        <Row title={t("System profile")} desc={system ? t("Used when the app in front has no profile of its own, also when you minimise or close it.") : profile.app ? t("A profile that an app activates cannot be it.") : t("Used when the app in front has no profile of its own.")}>
          {system ? (
            <span className="chip ok">
              <Icon name="check" />
              {t("This is it")}
            </span>
          ) : (
            !profile.app && (
              <button type="button" className="btn" onClick={() => run({ type: "set_default_profile", profile: profile.id })}>
                {t("Use this one")}
              </button>
            )
          )}
        </Row>
        <Row stack title={t("Activated by")} desc={profile.app ? undefined : t("With an app chosen, the profile starts every time you bring it to the front. Leave, minimise or close it and you go back to the system one.")}>
          <AppChooser path={profile.app ?? ""} name={profile.app_name ?? ""} onChange={(action: Action) => action.type === "open_app" && setApp(action.path, action.name)} />
          {profile.app && (
            <button type="button" className="btn" onClick={() => setApp(null, null)}>
              <Icon name="x" />
              {t("No app")}
            </button>
          )}
        </Row>
        {profile.app && (
          <SwitchRow title={t("Switch to this profile when the app is in front")} checked={profile.auto} onChange={(on) => run({ type: "set_profile_auto", profile: profile.id, on })} />
        )}
      </Group>

      <div className="foot-actions">
        <button type="button" className="btn" onClick={() => run({ type: "duplicate_profile", profile: profile.id })}>
          <Icon name="copy" />
          {t("Duplicate")}
        </button>
        <button type="button" className="btn" onClick={() => void backup.exportProfiles(profile.name, [profile.id])}>
          <Icon name="download" />
          {t("Export")}
        </button>
        <button
          type="button"
          className="btn danger"
          disabled={screen.profiles.length <= 1}
          title={t("Delete the profile; a copy stays among the safety ones")}
          onClick={() => {
            if (!sure) return setSure(true);
            setSure(false);
            run({ type: "remove_profile", profile: profile.id });
          }}
        >
          <Icon name="trash" />
          {sure ? t("Sure? Delete") : t("Delete")}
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
