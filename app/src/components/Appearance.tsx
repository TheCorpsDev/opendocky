import { useEffect, useRef, useState } from "react";

import { putImage } from "../commands";
import { fill } from "../fill";
import type { Change, Control, ImageFit, KeyView, Location, Target, TitlePosition } from "../types";
import { ColorPicker } from "./ColorPicker";
import { Icon, IconGrid, MiniFit, MiniKey } from "./kit";
import { Draft } from "./Draft";

/* Colori proposti dal prototipo. */
export const COLORS = ["#1C2B4A", "#5865F2", "#B20710", "#0B3D2A", "#E8823A", "#C2603C", "#2440C9", "#13502F", "#6B3FA0", "#2B3140", "#C99A2E", "#030304"];
const POSITIONS: [TitlePosition, string, React.ReactNode][] = [["top", "Sopra", <MiniKey where="top" />], ["bottom", "Sotto", <MiniKey where="bottom" />], ["hidden", "Nascosto", <MiniKey where="none" />]];
const FITS: [ImageFit, string, React.ReactNode][] = [["contain", "Intera", <MiniFit fit="contain" />], ["fill", "Riempi", <MiniFit fit="fill" />]];

interface Common {
  at: Location;
  target: Target;
  icons: [string, string][];
  edit: (change: Change) => void;
  onError: (message: string) => void;
}

export function KeyAppearance({ data, walled, ...common }: Common & { data: KeyView; walled: boolean }) {
  const { edit } = common;
  /* Mentre si trascina il cursore comanda lui, non le schermate che arrivano in ritardo. */
  const [size, setSize] = useState(data.image_size);
  const dragging = useRef(false);
  useEffect(() => {
    if (!dragging.current) setSize(data.image_size);
  }, [data.image_size]);

  const hidden = data.title_position === "hidden" || !data.title;

  return (
    <>
      <Title value={data.title} edit={edit} hint="Sul display stanno circa 10 caratteri." />

      <div className="field">
        <span>Posizione del titolo</span>
        <Segments options={POSITIONS} value={data.title_position} onChange={(value) => edit({ field: "title_position", value })} />
      </div>

      {data.folder && (
        <label className="check">
          <input type="checkbox" checked={!data.hide_badge} onChange={(e) => edit({ field: "hide_badge", value: !e.target.checked })} /> Simbolo cartella in basso a destra
        </label>
      )}

      <Colors chosen={data.color} shown={data.color ?? "#1e2230"} logo={data.image_name} edit={edit} />
      {walled && <small className="muted">Qui c'è lo sfondo unico: il colore resta salvato ma non si vede.</small>}

      <ImageField {...common} has={data.has_image} hint={data.has_image && !hidden && data.image_fit === "contain" ? "Per averla più grande, nascondi il titolo." : "Puoi anche trascinarla sul tasto. Le GIF restano ferme."}>
        {data.has_image && (
          <>
            <Segments options={FITS} value={data.image_fit} onChange={(value) => edit({ field: "image_fit", value })} />
            {data.image_fit === "contain" && (
              <label className="range">
                Grandezza
                <input
                  type="range"
                  min={40}
                  max={100}
                  step={2}
                  value={size}
                  style={fill(size, 40, 100)}
                  onPointerDown={() => (dragging.current = true)}
                  onPointerUp={() => (dragging.current = false)}
                  onChange={(e) => {
                    setSize(Number(e.target.value));
                    edit({ field: "image_size", value: Number(e.target.value) });
                  }}
                />
                <output>{size}%</output>
              </label>
            )}
          </>
        )}
      </ImageField>

      <Icons icons={common.icons} chosen={data.has_image ? undefined : data.icon} none="∅" edit={edit} />
    </>
  );
}

/** Tasti tondi e manopole: non hanno display, l'aspetto si vede solo nella finestra. */
export function ControlAppearance({ data, ...common }: Common & { data: Control }) {
  const { edit, target } = common;
  return (
    <>
      <Title value={data.title} edit={edit} hint="Si vede solo qui: questo controllo non ha un display." />
      <Colors chosen={data.color_name} shown={data.color} logo={data.image_name} automatic edit={edit} />
      <ImageField {...common} has={!!data.image} hint="Puoi anche trascinarla sul controllo." />
      <Icons icons={common.icons} chosen={data.image ? undefined : data.icon_name} none={target.kind === "knob" ? "Auto" : "∅"} edit={edit} />
    </>
  );
}

interface ColorsProps {
  chosen: string | null;
  /** Lo sfondo che si vede ora: il selettore parte da qui. */
  shown: string;
  logo: string | null;
  /** Con "Auto" per tornare allo sfondo scelto dall'app. */
  automatic?: boolean;
  edit: Common["edit"];
}

function Colors({ chosen, shown, logo, automatic, edit }: ColorsProps) {
  return (
    <div className="field">
      <span>{automatic ? "Sfondo" : "Colore"}</span>
      <div className="swatches">
        {automatic && (
          <button type="button" className={`auto${chosen ? "" : " on"}`} aria-pressed={!chosen} onClick={() => edit({ field: "color", value: null })}>
            Auto
          </button>
        )}
        {COLORS.map((color) => (
          <button
            key={color}
            type="button"
            className={chosen?.toUpperCase() === color ? "on" : ""}
            style={{ background: color }}
            aria-label={`Colore ${color}`}
            onClick={() => edit({ field: "color", value: color })}
          />
        ))}
        <ColorPicker value={shown} logo={logo} custom={!!chosen && !COLORS.includes(chosen.toUpperCase())} onChange={(color) => edit({ field: "color", value: color })} />
      </div>
    </div>
  );
}

function Title({ value, edit, hint }: { value: string; edit: Common["edit"]; hint: string }) {
  return (
    <label className="field">
      <span>Titolo</span>
      <Draft value={value} maxLength={40} onCommit={(title) => edit({ field: "title", value: title })} />
      <small className="muted">{hint}</small>
    </label>
  );
}

export function Segments<T extends string>({ options, value, onChange }: { options: [T, string, React.ReactNode?][]; value: T; onChange: (value: T) => void }) {
  const tiles = options.some((o) => o[2]);
  return (
    <div className={tiles ? "tiles" : "seg"} role="group">
      {options.map(([option, label, preview]) => (
        <button key={option} type="button" className={value === option ? "on" : ""} aria-pressed={value === option} onClick={() => onChange(option)}>
          {preview && <span className="pv">{preview}</span>}
          <span className="lb">{label}</span>
        </button>
      ))}
    </div>
  );
}

function ImageField({ at, target, edit, onError, has, hint, children }: Common & { has: boolean; hint: string; children?: React.ReactNode }) {
  const [busy, setBusy] = useState(false);
  const choose = async (file: File | undefined) => {
    if (!file) return;
    setBusy(true);
    try {
      await putImage(at, target, file);
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="field">
      <span>Immagine tua</span>
      <div className="row">
        <label className="btn">
          <Icon name="image" />
          {busy ? "Carico" : has ? "Cambia immagine" : "Scegli un'immagine"}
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
        {has && (
          <button type="button" className="btn" onClick={() => edit({ field: "image", value: null })}>
            <Icon name="x" />
            Togli
          </button>
        )}
      </div>
      {children}
      <small className="muted">{hint}</small>
    </div>
  );
}

function Icons({ icons, chosen, none, edit }: { icons: Common["icons"]; chosen: string | null | undefined; none: string; edit: Common["edit"] }) {
  return (
    <div className="field">
      <span>Icona</span>
      <IconGrid icons={icons} chosen={chosen} none={none} onNone={() => edit({ field: "icon", value: null })} onPick={(name) => edit({ field: "icon", value: name })} />
    </div>
  );
}
