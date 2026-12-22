import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent, type SyntheticEvent } from "react";

/* Il trascinamento è quello delle task di Orbital: con i pointer event, l'elemento vero segue il
 * puntatore, gli altri gli fanno posto scorrendo e al rilascio si adagia nella sua casella. */

/** Pixel oltre i quali un clic diventa un trascinamento. */
const THRESHOLD = 5;
const SHIFT_MS = 220;
const DROP_MS = 200;
/** Se la schermata nuova non arriva, dopo questo tempo si torna a com'era. */
const GIVE_UP_MS = 800;
/** Fermandosi così tanto su una miniatura si apre quella pagina (come in `styles.css`). */
const DWELL_MS = 700;
const EASE = "cubic-bezier(0.2, 0.8, 0.2, 1)";

/**
 * - `list`: colonna di righe anche di altezze diverse; le altre scorrono per fare posto
 * - `grid`: caselle tutte uguali, anche su più righe; le altre scorrono per fare posto
 * - `swap`: posti fissi; quello sotto va al posto del trascinato
 */
type Mode = "list" | "grid" | "swap";

interface Drag {
  from: number;
  to: number;
  /** Di quanto è spostato quello trascinato. */
  x: number;
  y: number;
  phase: "drag" | "drop" | "settled";
  /** Il posto che sta per accogliere l'elemento (una cartella): lui non si sposta, l'altro vi rientra. */
  into: number | null;
}

interface Options {
  mode: Mode;
  onDrop: (from: number, to: number) => void;
  /** La schermata: quando ne arriva una nuova, l'ordine nuovo è quello vero. */
  version: unknown;
  disabled?: boolean;
  /** Elementi che ne accolgono un altro lasciato sopra, come una cartella sul telefono: invece di
   * scambiarsi, l'elemento trascinato vi rientra. */
  into?: {
    can: (from: number, to: number) => boolean;
    onDrop: (from: number, to: number) => void;
  };
  /** Posti fuori dall'elenco dove si può lasciare un elemento (le miniature delle pagine). */
  outside?: {
    selector: string;
    /** `true` se quell'elemento si può portare fuori. */
    can: (from: number) => boolean;
    onDrop: (from: number, place: HTMLElement) => void;
    /** Fermandosi su certi posti si apre un'altra schermata: da lì si porta una copia. */
    carry?: {
      opens: (place: HTMLElement) => boolean;
      open: (place: HTMLElement, from: number) => void;
      /** Dove si può lasciare la copia. */
      selector: string;
      /** `null`: lasciata nel vuoto o annullata. */
      onDrop: (from: number, place: HTMLElement | null) => void;
    };
  };
}

/** Dove finisce l'elemento `index` se quello in `from` va in `to`. */
function position(index: number, from: number, to: number) {
  if (index === from) return to;
  if (from < to && index > from && index <= to) return index - 1;
  if (to < from && index >= to && index < from) return index + 1;
  return index;
}

/** Di quanto va spostato ogni elemento mentre `from` sta andando in `to`. */
function offset(mode: Mode, slots: DOMRect[], index: number, from: number, to: number): [number, number] {
  const here = slots[index];
  if (mode === "swap") {
    const there = slots[index === from ? to : index === to ? from : index];
    // tra i centri: i posti possono avere grandezze diverse (le manopole)
    return [there.left + there.width / 2 - here.left - here.width / 2, there.top + there.height / 2 - here.top - here.height / 2];
  }
  if (mode === "grid") {
    const there = slots[position(index, from, to)];
    return [there.left - here.left, there.top - here.top];
  }
  if (index === from) {
    return [0, to > from ? slots[to].bottom - here.bottom : slots[to].top - here.top];
  }
  const gap = slots.length > 1 ? slots[1].top - slots[0].bottom : 0;
  return [0, (position(index, from, to) - index) * (slots[from].height + gap)];
}

export function useDrag({ mode, onDrop, version, disabled, outside, into }: Options) {
  const [drag, setDrag] = useState<Drag | null>(null);
  const nodes = useRef<(HTMLElement | null)[]>([]);
  const slots = useRef<DOMRect[]>([]);
  /** Il rilascio di un trascinamento non deve valere come clic. */
  const dragged = useRef(false);
  const stop = useRef(() => {});
  const timer = useRef(0);
  const drop = useRef(onDrop);
  drop.current = onDrop;
  const away = useRef(outside);
  away.current = outside;
  const inside = useRef(into);
  inside.current = into;
  /** Il posto che sta per accogliere l'elemento trascinato. */
  const hosting = useRef<HTMLElement | null>(null);
  /** Il posto fuori su cui si sta passando. */
  const place = useRef<HTMLElement | null>(null);

  // prima di disegnare la schermata nuova si tolgono gli spostamenti, altrimenti si sommerebbero
  useLayoutEffect(() => {
    setDrag((d) => (d?.phase === "settled" ? null : d));
  }, [version]);

  useEffect(
    () => () => {
      stop.current();
      window.clearTimeout(timer.current);
    },
    [],
  );

  const start = (index: number) => (e: ReactPointerEvent<HTMLElement>) => {
    dragged.current = false;
    if (e.button !== 0 || disabled || drag || (e.target as Element).closest("[data-nodrag]")) return;
    // le caselle si misurano una volta sola, prima che qualcosa si muova
    slots.current = nodes.current.filter((n) => n !== null).map((n) => n.getBoundingClientRect());
    const origin = slots.current[index];
    const startX = e.clientX;
    const startY = e.clientY;
    let current: Drag | null = null;
    const picture = nodes.current[index]?.querySelector("img")?.src;
    /** La copia che segue il puntatore dopo aver aperto un'altra schermata. */
    let copy: HTMLImageElement | null = null;
    let dwelling: HTMLElement | null = null;
    let dwell = 0;

    const find = (x: number, y: number, selector: string) =>
      document.elementsFromPoint(x, y).map((e) => e.closest<HTMLElement>(selector)).find(Boolean) ?? null;
    const follow = (x: number, y: number) => {
      if (copy) copy.style.translate = `${x - origin.width / 2}px ${y - origin.height / 2}px`;
    };
    const wait = (next: HTMLElement | null, x: number, y: number) => {
      if (next === dwelling) return;
      window.clearTimeout(dwell);
      dwelling?.removeAttribute("data-wait");
      dwelling = next;
      if (!next || !away.current?.carry?.opens(next)) return;
      next.setAttribute("data-wait", "");
      dwell = window.setTimeout(() => {
        next.removeAttribute("data-wait");
        const carry = away.current?.carry;
        if (!carry?.opens(next)) return;
        if (!copy) {
          // l'elemento vero torna al suo posto e mostra la schermata nuova
          copy = document.createElement("img");
          copy.className = "carried";
          copy.alt = "";
          if (picture) copy.src = picture;
          copy.style.width = `${origin.width}px`;
          copy.style.height = `${origin.height}px`;
          document.body.appendChild(copy);
          follow(x, y);
          setDrag(null);
        }
        carry.open(next, index);
      }, DWELL_MS);
    };
    const over = (next: HTMLElement | null) => {
      place.current?.removeAttribute("data-over");
      next?.setAttribute("data-over", "");
      place.current = next;
    };
    const move = (event: PointerEvent) => {
      if (copy) {
        follow(event.clientX, event.clientY);
        const zone = find(event.clientX, event.clientY, away.current?.carry?.selector ?? "");
        over(zone);
        wait(zone, event.clientX, event.clientY);
        return;
      }
      const x = mode === "list" ? 0 : event.clientX - startX;
      const y = event.clientY - startY;
      if (!current && Math.hypot(event.clientX - startX, y) < THRESHOLD) return;
      const cx = origin.left + origin.width / 2 + x;
      const cy = origin.top + origin.height / 2 + y;
      const distance = slots.current.map((s) => Math.hypot(s.left + s.width / 2 - cx, s.top + s.height / 2 - cy));
      let to = distance.indexOf(Math.min(...distance));
      // nello scambio, lasciare lontano da tutti non fa niente
      if (mode === "swap" && distance[to] > slots.current[to].width * 0.75) to = index;
      // sopra il centro di un posto che accoglie (una cartella) si entra, senza spostare nessuno
      let host: number | null = null;
      if (inside.current) {
        const at = slots.current.findIndex((s, i) => {
          const gx = s.width * 0.1;
          const gy = s.height * 0.1;
          return i !== index && event.clientX > s.left + gx && event.clientX < s.right - gx && event.clientY > s.top + gy && event.clientY < s.bottom - gy;
        });
        if (at >= 0 && inside.current.can(index, at)) host = at;
      }
      const node = host === null ? null : (nodes.current[host] ?? null);
      if (node !== hosting.current) {
        hosting.current?.removeAttribute("data-into");
        node?.setAttribute("data-into", "");
        hosting.current = node;
      }
      if (host !== null) to = index;
      // l'elemento trascinato sta sotto il puntatore: si guarda tutto quello che c'è in quel punto
      const zone = away.current?.can(index) ? find(event.clientX, event.clientY, away.current.selector) : null;
      over(zone);
      wait(zone, event.clientX, event.clientY);
      if (zone) to = index;
      current = { from: index, to, x, y, phase: "drag", into: host };
      setDrag(current);
      document.body.style.cursor = "grabbing";
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("blur", cancel);
      window.removeEventListener("keydown", escape);
      window.clearTimeout(dwell);
      dwelling?.removeAttribute("data-wait");
      hosting.current?.removeAttribute("data-into");
      copy?.remove();
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
    };
    const cancel = () => {
      end();
      over(null);
      setDrag(null);
      if (copy) away.current?.carry?.onDrop(index, null);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") cancel();
    };
    const up = () => {
      end();
      if (!current) return;
      dragged.current = true;
      // clic e doppio clic del rilascio arrivano subito: dopo, anche Invio sul controllo deve valere
      window.setTimeout(() => (dragged.current = false), 0);
      const { from, to } = current;
      const zone = place.current;
      over(null);
      if (copy) return away.current?.carry?.onDrop(from, zone);
      if (zone && away.current) {
        // resta dov'è finché arriva la schermata nuova
        setDrag({ ...current, to: from, phase: "settled", into: null });
        away.current.onDrop(from, zone);
        timer.current = window.setTimeout(() => setDrag(null), GIVE_UP_MS);
        return;
      }
      if (current.into !== null) {
        // rientra nel posto che lo accoglie, poi la schermata nuova lo mostra al suo interno
        const host = current.into;
        hosting.current = null;
        setDrag({ ...current, phase: "drop" });
        timer.current = window.setTimeout(() => {
          setDrag((d) => d && { ...d, phase: "settled" });
          inside.current?.onDrop(from, host);
          timer.current = window.setTimeout(() => setDrag(null), GIVE_UP_MS);
        }, DROP_MS);
        return;
      }
      const [x, y] = offset(mode, slots.current, from, from, to);
      setDrag({ from, to, x, y, phase: "drop", into: null });
      timer.current = window.setTimeout(() => {
        if (from === to) return setDrag(null);
        setDrag((d) => d && { ...d, phase: "settled" });
        drop.current(from, to);
        timer.current = window.setTimeout(() => setDrag(null), GIVE_UP_MS);
      }, DROP_MS);
    };

    window.clearTimeout(timer.current);
    stop.current = end;
    document.body.style.userSelect = "none";
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("blur", cancel);
    window.addEventListener("keydown", escape);
  };

  const style = (index: number): CSSProperties | undefined => {
    if (!drag || !slots.current[index]) return undefined;
    const own = index === drag.from;
    const [x, y] = own ? [drag.x, drag.y] : offset(mode, slots.current, index, drag.from, drag.to);
    const still = drag.phase === "settled" || (own && drag.phase === "drag");
    if (own && drag.into !== null) {
      // sopra una cartella l'elemento si rimpicciolisce; lasciato, vi scivola dentro e sparisce
      const host = slots.current[drag.into];
      const here = slots.current[index];
      const entering = drag.phase !== "drag";
      const [tx, ty] = entering ? [host.left + host.width / 2 - here.left - here.width / 2, host.top + host.height / 2 - here.top - here.height / 2] : [x, y];
      return {
        translate: `${tx}px ${ty}px`,
        scale: entering ? 0.2 : 0.7,
        opacity: entering ? 0 : 1,
        transition: drag.phase === "settled" ? "none" : entering ? `translate ${DROP_MS}ms ${EASE}, scale ${DROP_MS}ms ${EASE}, opacity ${DROP_MS}ms ${EASE}` : `scale 160ms ${EASE}`,
      };
    }
    // lo scalare 0.7 di sopra torna a 1 senza scatti se si esce dalla cartella
    const base = own && drag.phase === "drag" ? "scale 160ms " + EASE : "";
    const move = still ? "none" : `translate ${own ? DROP_MS : SHIFT_MS}ms ${EASE}`;
    return { translate: `${x}px ${y}px`, transition: still ? base || "none" : base ? `${move}, ${base}` : move };
  };

  const swallow = (e: SyntheticEvent) => {
    if (!dragged.current) return;
    e.preventDefault();
    e.stopPropagation();
  };

  /** Da mettere sull'elemento in posizione `index`; `style` va unito a quello che ha già. */
  const item = (index: number) => ({
    ref: (node: HTMLElement | null) => {
      nodes.current[index] = node;
    },
    onPointerDown: start(index),
    onClickCapture: swallow,
    onDoubleClickCapture: swallow,
    "data-lifted": (drag?.from === index && drag.phase !== "settled") || undefined,
    style: style(index),
  });

  /** Il posto verso cui sta andando l'elemento `index` in uno scambio. */
  const heading = (index: number) => (drag && index === drag.from ? drag.to : drag && index === drag.to ? drag.from : index);

  return { item, heading };
}
