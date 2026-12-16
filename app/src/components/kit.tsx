import { Children, isValidElement, useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type ReactElement, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";

/* I pezzi comuni dei form: un'icona, una riga di impostazione, un interruttore, tessere con anteprima,
   la griglia di icone che si apre a richiesta. Colori e caratteri restano quelli dell'app. */

const SHAPES: Record<string, ReactNode> = {
  image: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="3" />
      <circle cx="9" cy="10" r="1.7" />
      <path d="m21 16-5-5-9 9" />
    </>
  ),
  app: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="3" />
      <path d="M3 9h18" />
    </>
  ),
  file: (
    <>
      <path d="M6 3h8l5 5v13H6z" />
      <path d="M14 3v5h5" />
    </>
  ),
  folder: <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />,
  chevron: <path d="m6 9 6 6 6-6" />,
  play: <path d="M8 5v14l11-7z" />,
  download: (
    <>
      <path d="M12 4v11" />
      <path d="m7 11 5 5 5-5" />
      <path d="M5 20h14" />
    </>
  ),
  upload: (
    <>
      <path d="M12 16V5" />
      <path d="m7 9 5-5 5 5" />
      <path d="M5 20h14" />
    </>
  ),
  check: <path d="m5 12.5 4.5 4.5L19 7" />,
  refresh: (
    <>
      <path d="M20 11a8 8 0 0 0-14.5-3.5L4 9" />
      <path d="M4 4v5h5" />
      <path d="M4 13a8 8 0 0 0 14.5 3.5L20 15" />
      <path d="M20 20v-5h-5" />
    </>
  ),
  copy: (
    <>
      <rect x="8" y="8" width="12" height="12" rx="2" />
      <path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2" />
    </>
  ),
  trash: (
    <>
      <path d="M4 7h16" />
      <path d="M9 7V4h6v3" />
      <path d="m6 7 1 13h10l1-13" />
    </>
  ),
  undo: (
    <>
      <path d="M9 14 4 9l5-5" />
      <path d="M4 9h10a6 6 0 0 1 0 12h-3" />
    </>
  ),
  redo: (
    <>
      <path d="m15 14 5-5-5-5" />
      <path d="M20 9H10a6 6 0 0 0 0 12h3" />
    </>
  ),
  x: <path d="M6 6l12 12M18 6 6 18" />,
  plus: <path d="M12 5v14M5 12h14" />,
  dots: <path d="M6 12h.01M12 12h.01M18 12h.01" />,
  panel: (
    <>
      <rect x="3.5" y="5" width="17" height="14" rx="3" />
      <path d="M15 5v14" />
    </>
  ),
  pencil: (
    <>
      <path d="M4 20l1-4L16 5l3 3L8 19z" />
      <path d="m14 7 3 3" />
    </>
  ),
  grip: (
    <>
      <circle cx="9" cy="6" r="1.1" />
      <circle cx="15" cy="6" r="1.1" />
      <circle cx="9" cy="12" r="1.1" />
      <circle cx="15" cy="12" r="1.1" />
      <circle cx="9" cy="18" r="1.1" />
      <circle cx="15" cy="18" r="1.1" />
    </>
  ),
  info: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v5" />
      <path d="M12 8h.01" />
    </>
  ),
  link: (
    <>
      <path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1" />
      <path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1" />
    </>
  ),
  moon: <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" />,
  clock: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v5l3 2" />
    </>
  ),
  speaker: (
    <>
      <path d="M4 10v4h4l5 4V6l-5 4z" />
      <path d="M16.5 9a4 4 0 0 1 0 6" />
    </>
  ),
  sun: (
    <>
      <circle cx="12" cy="12" r="4" />
      <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4" />
    </>
  ),
  save: (
    <>
      <path d="M5 4h11l3 3v13H5z" />
      <path d="M8 4v5h7V4" />
      <path d="M8 20v-6h8v6" />
    </>
  ),
  search: (
    <>
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-4-4" />
    </>
  ),
  key: (
    <>
      <circle cx="8" cy="15" r="4" />
      <path d="m11 12 8-8" />
      <path d="m16 7 2 2" />
    </>
  ),
};

export function Icon({ name }: { name: string }) {
  return (
    <svg className="ic" viewBox="0 0 24 24" aria-hidden="true">
      {SHAPES[name] ?? null}
    </svg>
  );
}

/** Un gruppo di righe di impostazione dentro un unico riquadro. */
export function Group({ children, title }: { children: ReactNode; title?: string }) {
  return (
    <section className="set-group">
      {title && <h3>{title}</h3>}
      {children}
    </section>
  );
}

/** Titolo e spiegazione a sinistra, il comando a destra (o sotto, se è largo). */
export function Row({ title, desc, children, stack, icon }: { title: ReactNode; desc?: ReactNode; children?: ReactNode; stack?: boolean; icon?: string }) {
  return (
    <div className={`set-row${stack ? " stack" : ""}`}>
      {icon && (
        <span className="ri">
          <Icon name={icon} />
        </span>
      )}
      <div className="tx">
        <b>{title}</b>
        {desc && <small>{desc}</small>}
      </div>
      {children && <div className="ct">{children}</div>}
    </div>
  );
}

/** Un interruttore con il suo nome e, volendo, una riga che spiega cosa cambia. */
export function SwitchRow({ title, desc, checked, onChange, disabled }: { title: ReactNode; desc?: ReactNode; checked: boolean; onChange: (on: boolean) => void; disabled?: boolean }) {
  return (
    <label className="set-row switch-row">
      <div className="tx">
        <b>{title}</b>
        {desc && <small>{desc}</small>}
      </div>
      <input type="checkbox" role="switch" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
    </label>
  );
}

/** Sotto il titolo di una pagina: in una riga, a cosa serve. */
export function Lede({ children }: { children: ReactNode }) {
  return <p className="lede">{children}</p>;
}

/** Linguette: Azione e Aspetto. Non sono un'opzione da scegliere, cambiano la vista. */
export function Tabs<T extends string>({ options, value, onChange }: { options: [T, string][]; value: T; onChange: (value: T) => void }) {
  return (
    <div className="tabs" role="tablist">
      {options.map(([option, label]) => (
        <button key={option} type="button" role="tab" aria-selected={value === option} className={value === option ? "on" : ""} onClick={() => onChange(option)}>
          {label}
        </button>
      ))}
    </div>
  );
}

/* Anteprime delle tessere: piccole, disegnate con le stesse forme dell'app. */

/** Un tasto con il titolo sopra, sotto o senza. */
export function MiniKey({ where }: { where: "top" | "bottom" | "none" }) {
  return (
    <span className={`mini-key ${where}`}>
      {where !== "none" && <i className="mt" />}
      <i className="mg" />
    </span>
  );
}

/** Un'immagine dentro il tasto: intera (con margini) o che lo riempie. */
export function MiniFit({ fit }: { fit: "contain" | "fill" }) {
  return (
    <span className={`mini-fit ${fit}`}>
      <i />
    </span>
  );
}

/** Come sono i display: tasti normali, orologio, emblema, un'immagine o niente. */
export function MiniScreen({ kind }: { kind: "never" | "clock" | "emblem" | "image" | "dark" | "none" }) {
  return (
    <span className={`mini-screen ${kind}`}>
      {kind === "never" && Array.from({ length: 6 }, (_, i) => <i key={i} className="k" />)}
      {kind === "clock" && <b>12:30</b>}
      {kind === "emblem" && <i className="ring" />}
      {kind === "image" && (
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="8" cy="9" r="2.2" />
          <path d="m3 19 6-7 4 4 3-3 5 6" />
        </svg>
      )}
    </span>
  );
}

const SHOWN = 12;

/** I disegni a colori di cosa c'è attaccato a una presa: si offrono solo ai tasti Tapo. */
const isDevice = ([name]: [string, string]) => name.startsWith("tapo-");

/** Le icone: poche subito, con quella scelta sempre in vista, il resto su richiesta. Con `devices`
 * prima ci sono, tutti, i disegni per le prese. */
export function IconGrid({ icons: every, chosen, none, onNone, onPick, group, devices }: { icons: [string, string][]; chosen: string | null | undefined; none?: string; onNone?: () => void; onPick: (name: string) => void; group?: string; devices?: boolean }) {
  const [all, setAll] = useState(false);
  const own = devices ? every.filter(isDevice) : [];
  const icons = [...own, ...every.filter((icon) => !isDevice(icon))];
  const first = own.length || SHOWN - 1;
  const list = all ? icons : icons.filter(([name], i) => i < first || name === chosen);
  return (
    <>
      <div className="icons" role="group" aria-label={group ?? t("Icon")}>
        {none !== undefined && (
          <button type="button" className={chosen === null ? "on" : ""} aria-pressed={chosen === null} onClick={onNone}>
            {none}
          </button>
        )}
        {list.map(([name, markup]) => (
          <button key={name} type="button" title={name} aria-label={t("Icon {0}", name)} aria-pressed={chosen === name} className={chosen === name ? "on" : ""} onClick={() => onPick(name)}>
            {/* icone integrate nell'app, non provengono dall'esterno */}
            <svg viewBox="0 0 24 24" dangerouslySetInnerHTML={{ __html: markup }} />
          </button>
        ))}
      </div>
      {icons.length > SHOWN && (
        <button type="button" className={`more${all ? " open" : ""}`} aria-expanded={all} onClick={() => setAll(!all)}>
          <Icon name="chevron" />
          {all ? t("Show less") : t("{0} more icons", icons.length - list.length)}
        </button>
      )}
    </>
  );
}

function textOf(node: ReactNode): string {
  if (node === null || node === undefined || typeof node === "boolean") return "";
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(textOf).join("");
  if (isValidElement(node)) return textOf((node.props as { children?: ReactNode }).children);
  return "";
}

interface SelectProps {
  value: string | number;
  onChange: (event: { target: { value: string } }) => void;
  children: ReactNode;
  "aria-label"?: string;
}

/** Un elenco a tendina fatto da noi: stesso aspetto dappertutto, tastiera compresa, niente menu del sistema. */
export function Select({ value, onChange, children, ...rest }: SelectProps) {
  const options = Children.toArray(children)
    .filter((c): c is ReactElement<{ value?: string | number; children?: ReactNode }> => isValidElement(c))
    .map((c) => ({ value: String(c.props.value ?? ""), label: textOf(c.props.children) }));
  const current = options.findIndex((o) => o.value === String(value));
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [box, setBox] = useState<{ left: number; top: number; width: number; max: number; up: boolean } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const id = useId();

  const place = () => {
    const r = button.current?.getBoundingClientRect();
    if (!r) return;
    const below = window.innerHeight - r.bottom - 12;
    const above = r.top - 12;
    const need = Math.min(options.length * 36 + 12, 320);
    const up = below < need && above > below;
    const max = Math.max(120, Math.min(320, up ? above : below));
    setBox({ left: r.left, top: up ? r.top - 6 : r.bottom + 6, width: Math.max(r.width, 180), max, up });
  };
  useLayoutEffect(() => {
    if (open) place();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!button.current?.contains(t) && !list.current?.contains(t)) setOpen(false);
    };
    const move = (e: Event) => {
      if (list.current?.contains(e.target as Node)) return;
      setOpen(false);
    };
    window.addEventListener("pointerdown", away, true);
    window.addEventListener("resize", move);
    window.addEventListener("scroll", move, true);
    return () => {
      window.removeEventListener("pointerdown", away, true);
      window.removeEventListener("resize", move);
      window.removeEventListener("scroll", move, true);
    };
  }, [open]);

  useEffect(() => {
    if (open) list.current?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [open, active, box]);

  const show = () => {
    setActive(Math.max(0, current));
    setOpen(true);
  };
  const choose = (i: number) => {
    const option = options[i];
    setOpen(false);
    button.current?.focus();
    if (option && option.value !== String(value)) onChange({ target: { value: option.value } });
  };
  const key = (e: ReactKeyboardEvent) => {
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) {
        e.preventDefault();
        show();
      }
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      setOpen(false);
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setActive((a) => Math.min(options.length - 1, a + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActive((a) => Math.max(0, a - 1));
    } else if (e.key === "Home") {
      e.preventDefault();
      setActive(0);
    } else if (e.key === "End") {
      e.preventDefault();
      setActive(options.length - 1);
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      choose(active);
    } else if (e.key === "Tab") {
      setOpen(false);
    } else if (e.key.length === 1) {
      const next = options.findIndex((o, i) => i > active && o.label.toLowerCase().startsWith(e.key.toLowerCase()));
      const first = next >= 0 ? next : options.findIndex((o) => o.label.toLowerCase().startsWith(e.key.toLowerCase()));
      if (first >= 0) setActive(first);
    }
  };

  const host = button.current?.closest(".pop") ?? document.body;
  return (
    <>
      <button
        ref={button}
        type="button"
        className={`select-btn${open ? " open" : ""}`}
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={`${id}-l`}
        aria-activedescendant={open ? `${id}-${active}` : undefined}
        aria-label={rest["aria-label"]}
        onClick={() => (open ? setOpen(false) : show())}
        onKeyDown={key}
      >
        <span>{options[current]?.label ?? ""}</span>
        <Icon name="chevron" />
      </button>
      {open &&
        box &&
        createPortal(
          <div
            ref={list}
            id={`${id}-l`}
            className={`select-pop${box.up ? " up" : ""}`}
            role="listbox"
            style={{ left: box.left, width: box.width, maxHeight: box.max, ...(box.up ? { bottom: window.innerHeight - box.top } : { top: box.top }) }}
            onPointerDown={(e) => e.preventDefault()}
          >
            {options.map((o, i) => (
              <div
                key={o.value}
                id={`${id}-${i}`}
                data-i={i}
                role="option"
                aria-selected={i === current}
                className={`${i === current ? "on" : ""}${i === active ? " act" : ""}`}
                onMouseMove={() => setActive(i)}
                onClick={() => choose(i)}
              >
                <span>{o.label}</span>
                {i === current && <Icon name="check" />}
              </div>
            ))}
          </div>,
          host,
        )}
    </>
  );
}
