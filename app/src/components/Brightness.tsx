import { useEffect, useRef, useState } from "react";

import { send } from "../commands";
import { fill } from "../fill";
import { Icon } from "./kit";
import { t } from "../i18n";

export function Brightness({ value, label = true }: { value: number; label?: boolean }) {
  const [shown, setShown] = useState(value);
  const dragging = useRef(false);
  useEffect(() => {
    if (!dragging.current) setShown(value);
  }, [value]);
  return (
    <label className="brightness">
      {label && (
        <span className="bl">
          <Icon name="sun" />
          {t("Brightness")}
        </span>
      )}
      <input
        type="range"
        min={10}
        max={100}
        value={shown}
        aria-label={t("Brightness")}
        style={fill(shown, 10, 100)}
        onPointerDown={() => (dragging.current = true)}
        onPointerUp={() => (dragging.current = false)}
        onChange={(e) => {
          const next = Number(e.target.value);
          setShown(next);
          send({ type: "brightness", value: next });
        }}
      />
      <output>{shown}%</output>
    </label>
  );
}
