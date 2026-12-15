import type { Screen } from "../types";
import type { useDrag } from "../useDrag";
import { ProfileIcon } from "./ProfileIcon";

const MAX_PROFILES = 30;

interface Props {
  screen: Screen;
  drag: ReturnType<typeof useDrag>;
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
    onNew(["Nuovo profilo", ...Array.from({ length: MAX_PROFILES }, (_, i) => `Nuovo profilo ${i + 2}`)].find((n) => !names.includes(n)) ?? "Nuovo profilo");
  };

  return (
    <>
      <h2>
        Profili <span>{screen.profiles.length}</span>
      </h2>
      <ul className="profile-list">
        {screen.profiles.map((p, i) => {
          const system = p.id === screen.default_profile;
          const pages = `${p.pages} ${p.pages === 1 ? "pagina" : "pagine"}`;
          const detail = p.app ? (p.app_name ?? p.app) : system ? `Di sistema, ${pages}` : pages;
          return (
            <li key={p.id} className={`movable${p.id === screen.profile ? " on" : ""}`} {...drag.item(i)}>
              <button type="button" className="pick" title={`${p.name}\n${detail}\nDoppio clic per il dettaglio`} onClick={() => onPick(p.id)} onDoubleClick={onOpen}>
                <ProfileIcon profile={p} system={system} icons={icons} />
                <span className="text">
                  <span className="pn">{p.name}</span>
                  <span className="pl">{detail}</span>
                </span>
                {system && (
                  <span className="auto main" title="Il profilo di sistema: si usa quando davanti non c'è un'app con il suo">
                    Main
                  </span>
                )}
                {p.auto && !system && (
                  <span className="auto" title="Si attiva da solo quando l'app è davanti">
                    Auto
                  </span>
                )}
              </button>
            </li>
          );
        })}
      </ul>
      <div className="foot">
        <button type="button" className="btn" disabled={screen.profiles.length >= MAX_PROFILES} title="Nuovo profilo" onClick={create}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M12 5v14M5 12h14" />
          </svg>
          Nuovo profilo
        </button>
        <button type="button" className="btn" aria-expanded={settings} title="Nome, app che lo attiva, duplica, elimina" onClick={onSettings}>
          {glyph("sliders")}
          Impostazioni del profilo
        </button>
      </div>
    </>
  );
}
