import { invoke } from "@tauri-apps/api/core";
import { useEffect, useId, useRef, useState, type PointerEvent } from "react";
import { HexColorInput, HexColorPicker } from "react-colorful";
import { t } from "../i18n";

/** Quanto spesso si manda il colore mentre si trascina: ogni invio salva e ridisegna. */
const EVERY = 70;

interface Props {
  value: string;
  /** Il colore del tasto non è tra quelli proposti. */
  custom: boolean;
  onChange: (color: string) => void;
  /** File del logo sul tasto, da cui prendere un colore. */
  logo?: string | null;
}

/** Un colore a piacere, al posto della finestrella di Windows. */
export function ColorPicker({ value, custom, onChange, logo }: Props) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <>
      <button
        type="button"
        className={`other${custom ? " on" : ""}`}
        popoverTarget={id}
        aria-label={t("Another colour")}
        title={t("Another colour")}
        style={custom ? { background: value } : undefined}
      />
      <div id={id} popover="auto" className="color-picker" onToggle={(e) => setOpen(e.newState === "open")}>
        {open && <Panel value={value} onChange={onChange} logo={logo} />}
      </div>
    </>
  );
}

function Panel({ value, onChange, logo }: Omit<Props, "custom">) {
  // qui comanda il selettore: le schermate arrivano in ritardo e lo farebbero saltare
  const [color, setColor] = useState(value);
  const held = useRef(false);
  const pending = useRef<number | undefined>(undefined);
  const latest = useRef(value);
  const commit = useRef(onChange);
  commit.current = onChange;

  const flush = () => {
    if (pending.current === undefined) return;
    window.clearTimeout(pending.current);
    pending.current = undefined;
    commit.current(latest.current);
  };
  useEffect(() => () => flush(), []);
  // annulla e ripristina cambiano il colore da fuori
  useEffect(() => {
    if (!held.current && pending.current === undefined) setColor(value);
  }, [value]);

  const pick = (next: string) => {
    // a metà digitazione "#abc" non è ancora un colore
    if (!/^#[0-9a-f]{6}$/i.test(next)) return;
    setColor(next);
    latest.current = next;
    pending.current ??= window.setTimeout(flush, EVERY);
  };

  return (
    <div
      className="picker"
      onPointerDown={() => {
        held.current = true;
        window.addEventListener("pointerup", () => (held.current = false), { once: true });
      }}
    >
      {logo && <FromLogo name={logo} onPick={pick} />}
      <HexColorPicker color={color} onChange={pick} />
      <label>
        {t("Code")}
        <HexColorInput color={color} onChange={pick} prefixed aria-label={t("Colour code")} />
      </label>
    </div>
  );
}

/** Il logo del tasto: un clic su un punto ne prende il colore esatto. */
function FromLogo({ name, onPick }: { name: string; onPick: (color: string) => void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [under, setUnder] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    invoke<ArrayBuffer>("image_bytes", { name })
      // i colori del file, senza le correzioni del browser
      .then((bytes) => createImageBitmap(new Blob([bytes]), { colorSpaceConversion: "none", premultiplyAlpha: "none" }))
      .then((bitmap) => {
        const target = canvas.current;
        if (!current || !target) return;
        target.width = bitmap.width;
        target.height = bitmap.height;
        const scale = Math.min(220 / bitmap.width, 130 / bitmap.height);
        target.style.width = `${bitmap.width * scale}px`;
        target.style.height = `${bitmap.height * scale}px`;
        target.getContext("2d", { willReadFrequently: true })?.drawImage(bitmap, 0, 0);
      });
    return () => {
      current = false;
    };
  }, [name]);

  /** Il colore del punto sotto il puntatore; niente sulle parti trasparenti e sui bordi sfumati. */
  const colorAt = (e: PointerEvent<HTMLCanvasElement>) => {
    const target = e.currentTarget;
    const box = target.getBoundingClientRect();
    const x = Math.min(target.width - 1, Math.floor(((e.clientX - box.left) / box.width) * target.width));
    const y = Math.min(target.height - 1, Math.floor(((e.clientY - box.top) / box.height) * target.height));
    const pixel = target.getContext("2d")?.getImageData(x, y, 1, 1).data;
    if (!pixel || pixel[3] < 200) return null;
    return `#${[...pixel.slice(0, 3)].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
  };

  return (
    <div className="from-logo">
      <canvas
        ref={canvas}
        aria-label={t("Logo: click a point to pick its colour")}
        onPointerMove={(e) => setUnder(colorAt(e))}
        onPointerLeave={() => setUnder(null)}
        onPointerDown={(e) => {
          const color = colorAt(e);
          if (color) onPick(color);
        }}
      />
      <small>
        {under ? (
          <>
            <i style={{ background: under }} />
            {under.toUpperCase()}
          </>
        ) : (
          t("Click a point of the logo")
        )}
      </small>
    </div>
  );
}
