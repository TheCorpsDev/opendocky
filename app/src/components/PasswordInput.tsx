import { useState, type InputHTMLAttributes } from "react";
import { t } from "../i18n";

/** Un campo password con l'occhio sempre presente: quello del browser compare solo mentre si scrive
 * e, usciti dal campo, non torna più. */
export function PasswordInput(props: Omit<InputHTMLAttributes<HTMLInputElement>, "type">) {
  const [shown, setShown] = useState(false);
  const label = shown ? t("Hide the password") : t("Show the password");
  return (
    <span className="secret">
      <input autoComplete="off" spellCheck={false} {...props} type={shown ? "text" : "password"} />
      {/* premendolo il cursore resta dov'era nel campo */}
      <button type="button" aria-label={label} title={label} aria-pressed={shown} onMouseDown={(e) => e.preventDefault()} onClick={() => setShown(!shown)}>
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M2 12s3.5-6.5 10-6.5S22 12 22 12s-3.5 6.5-10 6.5S2 12 2 12Z" />
          <circle cx="12" cy="12" r="3" />
          {shown && <path d="M4 4l16 16" />}
        </svg>
      </button>
    </span>
  );
}
