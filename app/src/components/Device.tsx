import { useEffect, useMemo, useRef, useState, type ButtonHTMLAttributes, type CSSProperties, type DragEvent, type PointerEvent } from "react";

import type { Control, FolderAt, KeyView, Level, Location, Screen, Target } from "../types";
import type { Host } from "../dragRules";
import { placeOf, sheetOf } from "../place";
import { useDrag } from "../useDrag";
import type { Motion } from "../useEngine";
import { t } from "../i18n";

/* Geometria misurata sulla foto frontale dell'AKP03E (unità = % della larghezza). */
const KEYS = [0, 1, 2, 3, 4, 5].map((i) => ({ x: 11.1 + (i % 3) * 15.3, y: 10.1 + Math.floor(i / 3) * 14.65, s: 12.1 }));
const BUTTONS = [12.4, 27.5, 43.2].map((x) => ({ x, y: 45.7, s: 10.6 }));
const KNOBS = [
  { x: 64.2, y: 9.9, s: 23.2, size: "big" },
  { x: 60.65, y: 43.65, s: 11.1, size: "small" },
  { x: 80.35, y: 43.65, s: 11.1, size: "small" },
];

/** Il diametro del centro di una manopola, in unità del dispositivo (come `.kicon` in `styles.css`). */
const centerSize = (i: number) => KNOBS[i].s * (KNOBS[i].size === "big" ? 0.42 : 0.56);

const place = (g: { x: number; y: number; s: number }) =>
  ({ "--x": g.x, "--y": g.y, "--s": g.s }) as CSSProperties;

/** `motion`: lo spostamento, per la manopola di cui si porta solo il centro. */
function Center({ control, motion }: { control: Control | undefined; motion?: CSSProperties }) {
  // un tondo senza icona né immagine resta nero, a meno che abbia un suo sfondo
  if (!control?.icon && !control?.image && !control?.color_name) return null;
  const color = control.color;
  return (
    <span
      className="kicon"
      // dietro un'immagine il colore è pieno, come sui tasti: così coincide con quello preso dal logo
      style={{
        ...motion,
        background: control.image ? color : `radial-gradient(circle at 50% 38%, color-mix(in srgb, ${color} 82%, #fff), ${color} 60%, color-mix(in srgb, ${color} 70%, #000))`,
      }}
    >
      {control.image ? (
        <img src={control.image} alt="" draggable={false} className={control.image_tile ? "tile" : "logo"} />
      ) : (
        /* icone integrate nell'app, non provengono dall'esterno */
        <svg viewBox="0 0 24 24" dangerouslySetInnerHTML={{ __html: control.icon ?? "" }} />
      )}
    </span>
  );
}

/* Il livello va da -135° a +135° (0° = in alto): l'arco e il pallino della ghiera lo seguono. */
const SWEEP_START = -135;
const SWEEP = 270;
/** Arco con lo stesso centro della ghiera e gli estremi agli angoli qui sopra. */
const ARC = "M 21.72 78.28 A 40 40 0 1 1 78.28 78.28";

/** Ferma la rotella per tanto, si è finito di girare. */
const REST_MS = 250;
/** Pixel entro i quali il mouse non si è mosso. */
const STILL = 5;

interface KnobProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  /** Trascinata di tanti gradi, in senso orario se positivi. */
  onDragged: (degrees: number) => void;
  /** Scatti di rotella o di freccia; frazioni con i touchpad. */
  onNotches: (notches: number) => void;
  /** Finito di girarla. */
  onTurned: () => void;
  /** Presa dal centro, quello si sposta per scambiarla con un'altra. */
  move: ReturnType<ReturnType<typeof useDrag>["item"]>;
  control: Control | undefined;
  /** Il diametro del centro dove sta andando, in % di questa manopola: la grande ce l'ha più grande. */
  fit: number;
}

/** Una ghiera che si gira trascinandola in cerchio, con la rotella del mouse o con le frecce; presa
 * dal centro, si trascina quello su un'altra per scambiarle: la ghiera resta dov'è. */
function Knob({ onDragged, onNotches, onTurned, onDoubleClick, move, control, fit, className, style, children, ...button }: KnobProps) {
  const [dragging, setDragging] = useState(false);
  const element = useRef<HTMLButtonElement>(null);
  const drag = useRef<{ cx: number; cy: number; x: number; y: number; angle: number; rest: number; moved: boolean } | null>(null);
  const draggedAt = useRef(-Infinity);
  const latest = useRef({ onNotches, onTurned });
  latest.current = { onNotches, onTurned };

  // React ascolta la rotella senza poterla fermare: per non far scorrere la pagina serve farlo a mano
  useEffect(() => {
    const knob = element.current;
    if (!knob) return;
    /** Dov'era il mouse al primo scatto: finché resta lì si gira questa, anche se aprendo il menu il
     * dispositivo si sposta e sotto il mouse c'è un'altra manopola, o il menu. */
    let spot: { x: number; y: number } | null = null;
    let rest = 0;
    const still = (e: MouseEvent) => !!spot && Math.hypot(e.clientX - spot.x, e.clientY - spot.y) <= STILL;
    const turn = (e: WheelEvent) => {
      e.preventDefault();
      // uno scatto di rotella vale 100
      latest.current.onNotches(-e.deltaY / 100);
      window.clearTimeout(rest);
      rest = window.setTimeout(() => latest.current.onTurned(), REST_MS);
    };
    const leave = () => {
      spot = null;
      window.removeEventListener("wheel", elsewhere, true);
      window.removeEventListener("pointermove", moved, true);
    };
    const moved = (e: globalThis.PointerEvent) => {
      if (!still(e)) leave();
    };
    const elsewhere = (e: WheelEvent) => {
      if (!still(e)) return leave();
      if (knob.contains(e.target as Node)) return;
      e.stopImmediatePropagation();
      turn(e);
    };
    const wheel = (e: WheelEvent) => {
      if (!spot) {
        spot = { x: e.clientX, y: e.clientY };
        window.addEventListener("wheel", elsewhere, { capture: true, passive: false });
        window.addEventListener("pointermove", moved, true);
      }
      turn(e);
    };
    knob.addEventListener("wheel", wheel, { passive: false });
    return () => {
      knob.removeEventListener("wheel", wheel);
      window.clearTimeout(rest);
      leave();
    };
  }, []);

  // solo mentre si scambia: fermo, il centro non ha stili in più
  const motion = move.style && {
    ...move.style,
    transition: move.style.transition === "none" ? "none" : `${move.style.transition}, width 200ms ease, height 200ms ease`,
  };
  const resized = motion && { ...motion, width: `${fit}%`, height: `${fit}%` };

  const angle = (e: PointerEvent, cx: number, cy: number) => (Math.atan2(e.clientY - cy, e.clientX - cx) * 180) / Math.PI;
  const release = () => {
    const turned = drag.current?.moved;
    drag.current = null;
    setDragging(false);
    if (!turned) return;
    draggedAt.current = performance.now();
    onTurned();
  };

  return (
    <button
      {...button}
      // mentre si trascina niente animazioni: il pallino sta sotto il mouse
      className={`${className}${dragging ? " dragging" : ""}`}
      style={style}
      data-lifted={move["data-lifted"]}
      onClickCapture={(e) => {
        // finire un giro trascinando non è un clic: con «Modifica» spenta premerebbe la manopola
        if (performance.now() - draggedAt.current < 400) {
          e.preventDefault();
          e.stopPropagation();
          return;
        }
        move.onClickCapture?.(e);
      }}
      onDoubleClickCapture={move.onDoubleClickCapture}
      ref={(node) => {
        element.current = node;
        move.ref(node);
      }}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        if ((e.target as Element).closest(".grip")) return move.onPointerDown(e);
        const box = e.currentTarget.getBoundingClientRect();
        const cx = box.left + box.width / 2;
        const cy = box.top + box.height / 2;
        drag.current = { cx, cy, x: e.clientX, y: e.clientY, angle: angle(e, cx, cy), rest: 0, moved: false };
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        const d = drag.current;
        if (!d) return;
        const now = angle(e, d.cx, d.cy);
        const step = ((now - d.angle + 540) % 360) - 180;
        d.angle = now;
        // un clic tremolante vicino al centro non deve contare come rotazione
        d.moved ||= Math.hypot(e.clientX - d.x, e.clientY - d.y) >= 5;
        d.rest += step;
        if (!d.moved) return;
        setDragging(true);
        onDragged(d.rest);
        d.rest = 0;
      }}
      onPointerUp={release}
      onPointerCancel={release}
      onDoubleClick={(e) => {
        // due trascinate di fila non sono un doppio clic
        if (performance.now() - draggedAt.current > 600) onDoubleClick?.(e);
      }}
      onKeyDown={(e) => {
        const direction = e.key === "ArrowRight" || e.key === "ArrowUp" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowDown" ? -1 : 0;
        if (!direction) return;
        e.preventDefault();
        onNotches(direction);
        onTurned();
      }}
    >
      {children}
      <Center control={control} motion={resized} />
      <span className="grip" style={motion} title={t("Drag the centre onto another knob to swap them; turn it by the ring")} />
    </button>
  );
}

interface Props {
  screen: Screen;
  motion: Motion;
  selected: Target | null;
  /** Un clic sul controllo: con «Modifica» accesa lo apre, spenta lo preme. */
  onSelect: (target: Target) => void;
  /** Girando un controllo lo si sceglie, ma non lo si preme mai (anche con «Modifica» spenta). */
  onPick: (target: Target) => void;
  /** Eseguire il controllo, come toccandolo sul dispositivo. */
  onRun: (target: Target) => void;
  /** Ghiera girata: di quanti punti cambia il valore e di quanti gradi gira. */
  onTurn: (knob: number, points: number, degrees: number) => void;
  /** Il livello appena cambiato, per mostrare l'arco di quella ghiera. */
  level: Level | null;
  dials: (Level | null)[];
  onDropImage: (target: Target, file: File) => void;
  /** Un controllo trascinato su un altro dello stesso genere. */
  onSwap: (a: Target, b: Target) => void;
  /** Un tasto lasciato su un'altra pagina; `null` = una nuova. */
  onMoveKey?: (at: Location, key: number, page: number | null, slot: number | null) => void;
  /** Un tasto lasciato sopra una cartella: ci entra, al primo posto libero o in una pagina nuova. */
  onPutInFolder?: (at: Location, key: number, folder: string) => void;
  /** Un tasto portato fuori dalla sua cartella, in una pagina del profilo o della cartella `folder`; `null` = una nuova. */
  onTakeOut?: (at: Location, key: number, folder: string | null, page: number | null, slot: number | null) => void;
  /** Apre una pagina, o esce da una cartella, mentre si trascina un tasto. */
  onGo?: (page: number, folders: FolderAt[]) => void;
}

/** Un tasto con qualcosa dentro: un tasto vuoto non ha niente da portare. */
const filled = (k: KeyView) => !!(k.title || k.icon || k.color || k.has_image || k.double || k.hold || k.press.type !== "none");

/** Quello che c'è sui controlli, senza i disegni: un timer che avanza o l'ora non lo cambiano. */
const contents = (where: string, items: { image: string | null }[]) => where + JSON.stringify(items, (name, value) => (name === "image" ? undefined : value));

/** «Esci dalla cartella», su cui si può portare un tasto. */
const leaves = (place: HTMLElement) => place.dataset.leave !== undefined;

/** La pagina di una miniatura; `null` = il «+». */
const pageOf = (place: HTMLElement) => (place.dataset.pageDrop === "new" ? null : Number(place.dataset.pageDrop));

export function Device({ screen, motion, selected, onSelect, onPick, onRun, onTurn, level, dials, onDropImage, onSwap, onMoveKey, onPutInFolder, onTakeOut, onGo }: Props) {
  const pressed = (id: string) => (motion.pressed.has(id) ? " down" : "");
  const lcd = screen.dark && !screen.picture ? 0 : 0.25 + (screen.brightness / 100) * 0.85;
  // cambiando pagina, cartella o profilo i tasti si ribaltano: la faccia è un elemento nuovo
  const where = placeOf(screen.location);
  const sheet = sheetOf(screen.location);
  const signs = useMemo(() => ({ keys: contents(where, screen.keys), buttons: contents(where, screen.buttons), knobs: contents(where, screen.knobs) }), [screen, where]);
  // le manopole si spostano prendendole dal centro: dalla ghiera girano
  const knobs = useDrag({ mode: "swap", within: ".device", value: screen.knobs, signature: signs.knobs, onDrop: (a, b) => onSwap({ kind: "knob", index: a }, { kind: "knob", index: b }) });
  /** Il tasto portato su un'altra pagina: da dove viene, le cartelle aperte per arrivarci, e cosa può fare. */
  const carried = useRef<{ at: Location; folders: FolderAt[]; enters: boolean; back: boolean } | null>(null);
  /** Un tasto che può entrare in una cartella: ha qualcosa dentro e non è una cartella né «Indietro». */
  const enters = (i: number) => {
    const k = screen.keys[i];
    return !!k && !k.folder && k.press.type !== "back" && filled(k);
  };
  /** Una cartella accoglie quel tasto, anche in una pagina nuova; se non può averne altre resta ferma e lo dice. */
  const host = (to: number, can: boolean): Host => {
    const k = screen.keys[to];
    return !can || !k?.folder ? "no" : k.folder_room === "full" ? "full" : "yes";
  };
  const isBack = (i: number) => screen.keys[i]?.press.type === "back";
  /** Portando un tasto si è usciti dalla cartella in cui stava. */
  const isOut = () => !!carried.current && screen.folders.length < carried.current.folders.length;
  /** Dove si arriva uscendo dalla cartella aperta: quella da cui era stata aperta, o la pagina del profilo. */
  const outer = screen.folders.at(-2);
  /** «Esci dalla cartella» porta fuori il tasto, se di là c'è posto; «Indietro» resta dentro. */
  const leaveHost = (i: number): Host => {
    const back = carried.current ? carried.current.back : isBack(i);
    const full = isOut() ? screen.full_pages.includes(sheet) : screen.outside_full;
    return back || full ? "full" : "yes";
  };
  /** Un posto della schermata su cui si è portato il tasto. */
  const slotHost = (to: number): Host => {
    const k = screen.keys[to];
    // sulla cartella da cui è uscito ci ritorna
    if (isOut() && k?.folder && k.folder === carried.current?.at.folder?.id) return "yes";
    const kind = host(to, !!carried.current?.enters);
    // uscendo ci si scambia, ma una cartella non può entrare in quella
    return kind === "no" && isOut() && (k?.folder || isBack(to)) ? "full" : kind;
  };
  const takeOut = (from: Location, i: number) => (isOut() ? onTakeOut?.(from, i, screen.location.folder?.id ?? null, sheet, null) : onTakeOut?.(from, i, outer?.id ?? null, outer?.page ?? screen.page, null));
  /** Una pagina piena non ne prende altri: fermandosi sulla miniatura si apre, e si sceglie con chi scambiare. */
  const pageHost = (place: HTMLElement): Host => (screen.full_pages.includes(pageOf(place) ?? -1) ? "full" : "yes");
  const keys = useDrag({
    mode: "swap",
    within: ".device",
    value: screen.keys,
    signature: signs.keys,
    onDrop: (a, b) => onSwap({ kind: "key", index: a }, { kind: "key", index: b }),
    // lasciato sopra una cartella, un tasto ci entra; per scambiarli si trascina la cartella
    into: onPutInFolder && {
      host: (from, to) => host(to, enters(from)),
      onDrop: (from, to) => onPutInFolder(screen.location, from, screen.keys[to].folder!),
    },
    // un tasto si può lasciare anche sulla miniatura di un'altra pagina, sul «+» o su «Esci dalla cartella»
    outside: onMoveKey && {
      selector: "[data-page-drop]:not(:disabled):not([aria-current]), [data-leave]",
      // un tasto vuoto non ha niente da portare
      can: (i) => !!screen.keys[i] && filled(screen.keys[i]),
      host: (place, i) => (leaves(place) ? leaveHost(i) : pageHost(place)),
      onDrop: (i, place) => (leaves(place) ? takeOut(screen.location, i) : onMoveKey(screen.location, i, pageOf(place), null)),
      carry: onGo && {
        opens: (place, i) => {
          if (leaves(place)) return !(carried.current ? carried.current.back : isBack(i));
          const page = place.dataset.pageDrop;
          return page !== undefined && page !== "new" && Number(page) !== sheet;
        },
        open: (place, i) => {
          carried.current ??= { at: screen.location, folders: screen.folders, enters: enters(i), back: isBack(i) };
          const { folder } = screen.location;
          if (leaves(place)) return onGo(screen.page, screen.folders.slice(0, -1));
          const page = Number(place.dataset.pageDrop);
          if (folder) onGo(screen.page, [...screen.folders.slice(0, -1), { id: folder.id, page }]);
          else onGo(page, []);
        },
        selector: "[data-page-drop]:not(:disabled), [data-leave], [data-control^='key:']",
        host: (place) => (place.dataset.control ? slotHost(Number(place.dataset.control.split(":")[1])) : leaves(place) ? leaveHost(-1) : pageHost(place)),
        onDrop: (i, place) => {
          const out = isOut();
          const from = carried.current;
          // nel frattempo, dal dispositivo, può essere cambiato il profilo o la cartella
          const lost = !from || from.at.profile !== screen.profile || screen.folders.some((f, n) => f.id !== from.folders[n]?.id);
          if (!lost) drop(from, i, place, out);
          carried.current = null;
        },
      },
    },
  });
  /** Lascia il tasto portato su un'altra schermata; nel vuoto torna da dove veniva. */
  const drop = ({ at, folders, enters }: NonNullable<typeof carried.current>, i: number, place: HTMLElement | null, out: boolean) => {
    const home = () => onGo?.(at.page, folders);
    if (!place) return home();
    if (leaves(place)) return takeOut(at, i);
    const slot = place.dataset.control ? Number(place.dataset.control.split(":")[1]) : null;
    // lasciato su una cartella di quella pagina, ci entra; su quella da cui è uscito, ci ritorna
    const folder = slot !== null ? screen.keys[slot]?.folder : null;
    if (folder && out && folder === at.folder?.id) return home();
    if (folder && enters) return onPutInFolder?.(at, i, folder);
    const page = slot !== null ? sheet : pageOf(place);
    if (out) return onTakeOut?.(at, i, screen.location.folder?.id ?? null, page, slot);
    if (page !== sheetOf(at)) return onMoveKey?.(at, i, page, slot);
    // di nuovo sulla pagina di partenza: è uno scambio come gli altri
    if (slot === null) return home();
    if (slot !== i) onSwap({ kind: "key", index: i }, { kind: "key", index: slot });
  };
  const buttons = useDrag({ mode: "swap", within: ".device", value: screen.buttons, signature: signs.buttons, onDrop: (a, b) => onSwap({ kind: "button", index: a }, { kind: "button", index: b }) });

  /** Quello che hanno in comune tutti i controlli: si scelgono, si eseguono con un doppio clic e
   * ricevono immagini trascinate. */
  const control = (kind: Target["kind"], index: number, name: string, title: string) => {
    const on = selected?.kind === kind && selected.index === index;
    return {
      type: "button" as const,
      "aria-label": `${name}${title ? `: ${title}` : ""}`,
      "aria-pressed": on,
      "data-selected": on || undefined,
      // le azioni trascinate dal catalogo riconoscono il controllo da qui
      "data-control": `${kind}:${index}`,
      onClick: (e: { currentTarget: HTMLElement; detail: number }) => {
        onSelect({ kind, index });
        // il cerchio arancione dura quanto il clic; dopo, tasti e tondi lo lasciano (le manopole no,
        // per le frecce). Da tastiera (detail 0) il focus resta, per chi naviga con Tab
        if (kind !== "knob" && e.detail > 0) e.currentTarget.blur();
      },
      onDoubleClick: () => onRun({ kind, index }),
      onDragOver: (e: DragEvent) => e.preventDefault(),
      onDrop: (e: DragEvent) => {
        e.preventDefault();
        const file = e.dataTransfer.files[0];
        if (file) onDropImage({ kind, index }, file);
      },
    };
  };

  return (
    <div className="device" style={{ "--lcd": lcd } as CSSProperties}>
      <div className="shell" />
      <span className="mark">AKP03E</span>

      {KEYS.map((g, i) => {
        const { style, ...drag } = keys.item(i);
        const full = drag["data-into"] === "full";
        return (
          <button key={i} className={`ctl key movable${pressed(`key-${i}`)}`} style={{ ...place(g), ...style }} {...control("key", i, t("Key {0}", i + 1), keys.shown[i]?.title ?? "")} {...drag}>
            <span className="glass">
              <span className="lcd">
                {/* sfalsati, per colonna e poi per riga */}
                <span key={where} className="face" style={{ animationDelay: `${(i % 3) * 40 + Math.floor(i / 3) * 60}ms` }}>
                  {keys.shown[i] && <img src={keys.shown[i].image} alt="" draggable={false} />}
                </span>
              </span>
            </span>
            {full && <span className="hint refusal">{t("Full")}</span>}
            {/* la mostra il CSS, mentre un tasto sta per entrarci */}
            {screen.keys[i]?.folder_room === "new_page" && screen.keys[i].folder !== carried.current?.at.folder?.id && <span className="hint newpage" aria-hidden="true">{t("On a new page")}</span>}
          </button>
        );
      })}

      {BUTTONS.map((g, i) => {
        const { style, ...drag } = buttons.item(i);
        return (
          <button key={i} className={`ctl rbtn movable${pressed(`button-${i}`)}`} style={{ ...place(g), ...style }} {...control("button", i, t("Round button {0}", i + 1), buttons.shown[i]?.title ?? "")} {...drag}>
            <span className="cap" />
            <Center control={buttons.shown[i]} />
            <span className="label">{buttons.shown[i]?.title}</span>
          </button>
        );
      })}

      {KNOBS.map((g, i) => {
        const dial = dials[i];
        const percent = dial && !dial.missing ? dial.percent : 0;
        const shown = dial && (level?.knob === i || (selected?.kind === "knob" && selected.index === i));
        // senza un valore da mostrare la ghiera gira libera
        const angle = dial ? SWEEP_START + (percent * SWEEP) / 100 : motion.rotation[i];
        const turn = (points: number, degrees: number) => onTurn(i, points, degrees);
        return (
          <Knob
            key={i}
            // trascinando, il pallino resta sotto il mouse; la rotella va di un passo alla volta
            onDragged={(degrees) => turn((degrees * 100) / SWEEP, degrees)}
            onNotches={(notches) => turn(notches * (screen.knobs[i]?.step ?? 2), notches * 15)}
            // solo alla fine: sceglierla apre il menu, e il dispositivo si sposta sotto la mano
            onTurned={() => onPick({ kind: "knob", index: i })}
            className={`ctl knob ${g.size} movable${pressed(`knob-${i}`)}${motion.turning.has(i) ? " turning" : ""}`}
            style={place(g)}
            move={knobs.item(i)}
            control={knobs.shown[i]}
            fit={(centerSize(knobs.heading(i)) * 100) / KNOBS[i].s}
            {...control("knob", i, t("Knob {0}", i + 1), knobs.shown[i]?.title ?? "")}
          >
            <svg className={`halo${dial ? " on" : ""}${shown ? " show" : ""}${dial?.muted || dial?.missing ? " off" : ""}`} viewBox="0 0 100 100" aria-hidden="true">
              <path className="track" d={ARC} />
              {/* a zero il trattino avrebbe comunque le punte arrotondate: si nasconde */}
              {percent > 0 && <path className="val" d={ARC} pathLength={100} strokeDasharray={100} strokeDashoffset={100 - percent} />}
            </svg>
            <span className="base" />
            <span className="rotor" style={{ transform: `rotate(${angle}deg)` }}>
              <span className="skirt" />
              <span className="ktop" />
              <span className="tick" />
            </span>
            <span className="label">{knobs.shown[i]?.title}</span>
          </Knob>
        );
      })}
    </div>
  );
}
