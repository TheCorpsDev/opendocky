import { useEffect, useRef, useState } from "react";

import { putImage } from "../commands";
import { fill } from "../fill";
import type { Change, Control, ImageFit, KeyView, Location, Target, TitlePosition } from "../types";
import { ColorPicker } from "./ColorPicker";
import { Icon, IconGrid, MiniFit, MiniKey } from "./kit";
import { Draft } from "./Draft";
import { t } from "../i18n";

/* Colori proposti dal prototipo. */
export const COLORS = ["#1C2B4A", "#5865F2", "#B20710", "#0B3D2A", "#E8823A", "#C2603C", "#2440C9", "#13502F", "#6B3FA0", "#2B3140", "#C99A2E", "#030304"];
const positions = (): [TitlePosition, string, React.ReactNode][] => [["top", t("Top"), <MiniKey where="top" />], ["bottom", t("Bottom"), <MiniKey where="bottom" />], ["hidden", t("Hidden"), <MiniKey where="none" />]];
const fits = (): [ImageFit, string, React.ReactNode][] => [["contain", t("Whole"), <MiniFit fit="contain" />], ["fill", t("Fill"), <MiniFit fit="fill" />]];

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
      <Title value={data.title} edit={edit} hint={t("About 10 characters fit on the display.")} />

      <div className="field">
        <span>{t("Title position")}</span>
        <Segments options={positions()} value={data.title_position} onChange={(value) => edit({ field: "title_position", value })} />
      </div>

      {data.folder && (
        <label className="check">
          <input type="checkbox" checked={!data.hide_badge} onChange={(e) => edit({ field: "hide_badge", value: !e.target.checked })} /> {t("Folder symbol at the bottom right")}
        </label>
      )}

      <Colors chosen={data.color} shown={data.color ?? "#1e2230"} logo={data.image_name} edit={edit} />
      {walled && <small className="muted">{t("The single wallpaper is on here: the colour stays saved but you cannot see it.")}</small>}

      <ImageField {...common} has={data.has_image} hint={data.has_image && !hidden && data.image_fit === "contain" ? t("To make it bigger, hide the title.") : t("You can also drag it onto the key. GIFs stay still.")}>
        {data.has_image && (
          <>
            <Segments options={fits()} value={data.image_fit} onChange={(value) => edit({ field: "image_fit", value })} />
            {data.image_fit === "contain" && (
              <label className="range">
                {t("Size")}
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

      <Icons icons={common.icons} chosen={data.has_image ? undefined : data.icon} none="∅" edit={edit} devices={data.press.type === "tapo"} />
    </>
  );
}

/** Tasti tondi e manopole: non hanno display, l'aspetto si vede solo nella finestra. */
export function ControlAppearance({ data, ...common }: Common & { data: Control }) {
  const { edit, target } = common;
  return (
    <>
      <Title value={data.title} edit={edit} hint={t("It shows only here: this control has no display.")} />
      <Colors chosen={data.color_name} shown={data.color} logo={data.image_name} automatic edit={edit} />
      <ImageField {...common} has={!!data.image} hint={t("You can also drag it onto the control.")} />
      <Icons icons={common.icons} chosen={data.image ? undefined : data.icon_name} none={target.kind === "knob" ? t("Auto") : "∅"} edit={edit} />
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
      <span>{automatic ? t("Wallpaper") : t("Colour")}</span>
      <div className="swatches">
        {automatic && (
          <button type="button" className={`auto${chosen ? "" : " on"}`} aria-pressed={!chosen} onClick={() => edit({ field: "color", value: null })}>
            {t("Auto")}
          </button>
        )}
        {COLORS.map((color) => (
          <button
            key={color}
            type="button"
            className={chosen?.toUpperCase() === color ? "on" : ""}
            style={{ background: color }}
            aria-label={t("Colour {0}", color)}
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
      <span>{t("Title")}</span>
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
      <span>{t("Your picture")}</span>
      <div className="row">
        <label className="btn">
          <Icon name="image" />
          {busy ? t("Loading") : has ? t("Change picture") : t("Choose a picture")}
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
            {t("Remove")}
          </button>
        )}
      </div>
      {children}
      <small className="muted">{hint}</small>
    </div>
  );
}

function Icons({ icons, chosen, none, edit, devices }: { icons: Common["icons"]; chosen: string | null | undefined; none: string; edit: Common["edit"]; devices?: boolean }) {
  return (
    <div className="field">
      <span>{t("Icon")}</span>
      <IconGrid icons={icons} devices={devices} chosen={chosen} none={none} onNone={() => edit({ field: "icon", value: null })} onPick={(name) => edit({ field: "icon", value: name })} />
    </div>
  );
}
