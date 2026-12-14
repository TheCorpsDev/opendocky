import { useEffect, useRef, useState } from "react";

import { send } from "../commands";
import { fill } from "../fill";

export function Brightness({ value }: { value: number }) {
  const [shown, setShown] = useState(value);
  const dragging = useRef(false);
  useEffect(() => {
    if (!dragging.current) setShown(value);
  }, [value]);
  return (
    <label className="brightness">
      Luminosità
      <input
        type="range"
        min={10}
        max={100}
        value={shown}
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
