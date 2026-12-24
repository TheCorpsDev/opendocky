import type { ProfileEntry, Screen } from "../types";
import type { useDrag } from "../useDrag";
import { ProfileIcon } from "./ProfileIcon";
import { t } from "../i18n";

const MAX_PROFILES = 30;

interface Props {
  screen: Screen;
  drag: ReturnType<typeof useDrag<ProfileEntry[]>>;
  icons: Map<string, string>;
  /** Se nel pannello a destra ci sono le impostazioni del profilo. */
  settings: boolean;
  onPick: (id: string) => void;
  /** Doppio clic: al profilo si è già passati col primo, si apre il suo dettaglio. */
  onOpen: () => void;
  onNew: (name: string) => void;
  onSettings: () => void;
}

/** La barra dei profili: chi si attiva da sé con un'app porta il suo logo e «Auto». */
export function Profiles({ screen, drag, icons, settings, onPick, onOpen, onNew, onSettings }: Props) {
  const glyph = (name: string) => (
    // icone integrate nell'app, non provengono dall'esterno
    <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icons.get(name) ?? "" }} />
  );
  const create = () => {
    const names = screen.profiles.map((p) => p.name);
    onNew([t("New profile"), ...Array.from({ length: MAX_PROFILES }, (_, i) => t("New profile {0}", i + 2))].find((n) => !names.includes(n)) ?? t("New profile"));
  };

  return (
    <>
      <h2>
        {t("Profiles")} <span>{screen.profiles.length}</span>
      </h2>
      <ul className="profile-list">
        {drag.shown.map((p, i) => {
          const system = p.id === screen.default_profile;
          const pages = p.pages === 1 ? t("1 page") : t("{0} pages", p.pages);
          const detail = p.app ? (p.app_name ?? p.app) : system ? t("System, {0}", pages) : pages;
          return (
            <li key={p.id} className={`movable${p.id === screen.profile ? " on" : ""}`} {...drag.item(i)}>
              <button type="button" className="pick" title={`${p.name}\n${detail}\n${t("Double-click for details")}`} onClick={() => onPick(p.id)} onDoubleClick={onOpen}>
                <ProfileIcon profile={p} system={system} icons={icons} />
                <span className="text">
                  <span className="pn">{p.name}</span>
                  <span className="pl">{detail}</span>
                </span>
                {system && (
                  <span className="auto main" title={t("The system profile: used when the app in front has none of its own")}>
                    {t("Main")}
                  </span>
                )}
                {p.auto && !system && (
                  <span className="auto" title={t("Turns on by itself when the app is in front")}>
                    {t("Auto")}
                  </span>
                )}
              </button>
            </li>
          );
        })}
      </ul>
      <div className="foot">
        <button type="button" className="btn" disabled={screen.profiles.length >= MAX_PROFILES} title={t("New profile")} onClick={create}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M12 5v14M5 12h14" />
          </svg>
          {t("New profile")}
        </button>
        <button type="button" className="btn" aria-expanded={settings} title={t("Name, activating app, duplicate, delete")} onClick={onSettings}>
          {glyph("sliders")}
          {t("Profile settings")}
        </button>
      </div>
    </>
  );
}
