import type { Control, Level } from "../types";
import { t } from "../i18n";

/** Il riquadro del volume, come quello del plugin Mixer. */
export function Osd({ level, control }: { level: Level; control: Control | undefined }) {
  const silent = level.muted || level.missing;
  return (
    <div className={`osd${silent ? " off" : ""}`} role="status">
      <span className="osd-icon" style={{ background: control?.color }}>
        {control?.image ? (
          <img src={control.image} alt="" />
        ) : (
          /* icone integrate nell'app, non provengono dall'esterno */
          <svg viewBox="0 0 24 24" dangerouslySetInnerHTML={{ __html: control?.icon ?? "" }} />
        )}
      </span>
      <span className="osd-name">{level.name}</span>
      {level.missing ? (
        <span className="osd-note">{t("It is not using audio")}</span>
      ) : (
        <>
          <span className="osd-bar">
            <i style={{ width: `${level.percent}%` }} />
          </span>
          <span className="osd-value">{level.muted ? t("Muted") : Math.round(level.percent)}</span>
        </>
      )}
    </div>
  );
}
