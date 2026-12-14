import type { ProfileEntry } from "../types";
import { AppIcon } from "./AppChooser";

interface Props {
  profile: ProfileEntry;
  /** Se è il profilo di sistema. */
  system: boolean;
  icons: Map<string, string>;
}

/** L'icona di un profilo: la sua immagine o icona se scelta, altrimenti il logo dell'app. */
export function ProfileIcon({ profile, system, icons }: Props) {
  const logo = !profile.icon && !profile.image ? profile.app : null;
  return (
    <span className={`pi${logo || profile.image ? " logo" : ""}`}>
      {profile.image ? (
        <img src={profile.image} alt="" />
      ) : (
        <>
          {/* icone integrate nell'app, non provengono dall'esterno */}
          <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icons.get(profile.icon ?? (system ? "monitor" : "grid")) ?? "" }} />
          {logo && <AppIcon path={logo} />}
        </>
      )}
    </span>
  );
}
