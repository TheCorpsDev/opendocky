import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent, type SyntheticEvent } from "react";
import { flushSync } from "react-dom";

import { centre, landing, offset, position, type Host, type Landing, type Mode } from "./dragRules";
import { calm } from "./motion";

/* Il trascinamento è quello delle task di Orbital: con i pointer event, l'elemento vero segue il
 * puntatore, gli altri gli fanno posto scorrendo e al rilascio si adagia nella sua casella.
 *
 * Mentre si muove React non ridisegna: lo spostamento è in due numeri CSS dell'elemento (`--tx` e
 * `--ty`, dichiarati in `styles.css`), e lo stato cambia solo quando cambia il posto d'arrivo. Sono in
 * proporzione al riquadro `within`: se cambia grandezza mentre l'elemento si adagia (il menu che si
 * chiude), lui e gli altri restano al loro posto. Al rilascio il comando parte subito; finché l'elemento
 * non si è adagiato si continua a mostrare la schermata di prima (`shown`), così quella nuova arriva
 * nel momento in cui le cose sono già al loro posto. */

/** Pixel oltre i quali un clic diventa un trascinamento. */
const THRESHOLD = 5;
const SHIFT_MS = 220;
const DROP_MS = 200;
/** Se la schermata nuova non arriva, dopo questo tempo si torna a com'era. */
const GIVE_UP_MS = 800;
/** Fermandosi così tanto su una miniatura si apre quella pagina (come in `styles.css`). */
const DWELL_MS = 700;
const EASE = "cubic-bezier(0.2, 0.8, 0.2, 1)";
/** Quanto si rimpicciolisce sopra una cartella, e quanto quando ci è dentro. */
const HOVERING = 0.7;
const INSIDE = 0.2;

interface Drag extends Landing {
  from: number;
  /** Il punto da cui lo si tiene, dentro l'elemento: verso lì si rimpicciolisce. */
  grip: string;
  /** Lasciato: di quanto è spostato il suo punto d'arrivo, e se ci sparisce dentro. */
  drop: { x: number; y: number; inside: boolean } | null;
}

/** Lasciato e non ancora a posto: manca l'animazione, la schermata nuova, o tutte e due. */
interface Pending {
  landed: boolean;
  arrived: boolean;
  signature: string;
  /** Dove sta, dopo, quello che si vede adesso nel posto `i`; `null` se non c'è più. */
  map: (i: number) => number | null;
  /** Il posto rimasto vuoto: ricompare sfumando. */
  emptied: HTMLElement | null;
}

interface Options<T> {
  mode: Mode;
  onDrop: (from: number, to: number) => void;
  /** Quello che si sta mostrando. */
  value: T;
  /** Cambia quando cambia l'ordine o il contenuto degli elementi, non per un orologio che avanza. */
  signature: string;
  disabled?: boolean;
  /** Il contenitore (CSS `container-type`) con cui gli elementi cambiano grandezza; senza, contano i pixel. */
  within?: string;
  /** Elementi che ne accolgono un altro lasciato sopra, come una cartella sul telefono: invece di
   * scambiarsi, l'elemento trascinato vi rientra. */
  into?: {
    host: (from: number, to: number) => Host;
    onDrop: (from: number, to: number) => void;
  };
  /** Posti fuori dall'elenco dove si può lasciare un elemento (le miniature delle pagine). */
  outside?: {
    selector: string;
    /** `true` se quell'elemento si può portare fuori. */
    can: (from: number) => boolean;
    host: (place: HTMLElement, from: number) => Host;
    onDrop: (from: number, place: HTMLElement) => void;
    /** Fermandosi su certi posti si apre un'altra schermata: da lì si porta una copia. */
    carry?: {
      opens: (place: HTMLElement, from: number) => boolean;
      open: (place: HTMLElement, from: number) => void;
      /** Dove si può lasciare la copia. */
      selector: string;
      /** `yes`: ci entra dentro; `no`: si scambia con quello che c'è. */
      host: (place: HTMLElement) => Host;
      /** `null`: lasciata nel vuoto o annullata. */
      onDrop: (from: number, place: HTMLElement | null) => void;
    };
  };
}

export function useDrag<T>({ mode, onDrop, value, signature, disabled, within, outside, into }: Options<T>) {
  const [drag, setDrag] = useState<Drag | null>(null);
  const nodes = useRef<(HTMLElement | null)[]>([]);
  const slots = useRef<DOMRect[]>([]);
  /** Quanti pixel vale un'unità di spostamento. */
  const unit = useRef(1);
  /** Il rilascio di un trascinamento non deve valere come clic. */
  const dragged = useRef(false);
  const stop = useRef<(() => void) | null>(null);
  const timer = useRef(0);
  const pending = useRef<Pending | null>(null);
  const latest = useRef({ onDrop, outside, into, signature });
  latest.current = { onDrop, outside, into, signature };
  /** Il posto fuori su cui si sta passando. */
  const place = useRef<HTMLElement | null>(null);

  const shown = useRef(value);
  if (!drag?.drop) shown.current = value;

  /** Finito tutto si tolgono gli spostamenti, insieme alla schermata nuova: niente salti. */
  const settle = () => {
    const p = pending.current;
    if (!p?.landed || !p.arrived) return false;
    pending.current = null;
    window.clearTimeout(timer.current);
    setDrag(null);
    if (!calm()) p.emptied?.animate([{ opacity: 0 }, {}], { duration: 160, easing: "ease-out" });
    return true;
  };

  useLayoutEffect(() => {
    if (!pending.current || pending.current.signature === signature) return;
    pending.current.arrived = true;
    settle();
  }, [signature]);

  useEffect(
    () => () => {
      stop.current?.();
      window.clearTimeout(timer.current);
    },
    [],
  );

  const start = (pressed: number) => (e: ReactPointerEvent<HTMLElement>) => {
    dragged.current = false;
    if (e.button !== 0 || disabled || stop.current || (e.target as Element).closest("[data-nodrag]")) return;
    const startX = e.clientX;
    const startY = e.clientY;
    const pointer = e.pointerId;
    // preso mentre quello di prima si sta ancora adagiando: vale quello che ci si vede sopra
    const before = pending.current;
    const index = before ? before.map(pressed) : pressed;
    if (index === null) return;

    let current: Drag | null = null;
    let lifted = false;
    let origin = new DOMRect();
    let frame = { x: 0, y: 0 };
    let picture: string | undefined;
    /** La copia che segue il puntatore dopo aver aperto un'altra schermata. */
    let copy: HTMLImageElement | null = null;
    let dwelling: HTMLElement | null = null;
    let dwell = 0;
    /** Il posto su cui ci si è fermati: la schermata aperta può non averlo più. */
    let opened: { place: HTMLElement; box: DOMRect } | null = null;

    /** Dov'è il riquadro che contiene gli elementi: può spostarsi o scorrere mentre si trascina. */
    const corner = () => {
      const parent = nodes.current[index]?.parentElement;
      if (!parent) return frame;
      const box = parent.getBoundingClientRect();
      return { x: box.left - parent.scrollLeft, y: box.top - parent.scrollTop };
    };
    const lift = () => {
      if (before && pending.current === before) {
        before.landed = true;
        let done = false;
        flushSync(() => (done = settle()));
        // la schermata nuova sta arrivando: si parte da quella
        if (!done) return false;
      }
      // il bordo di chi è scelto da tastiera non deve restare acceso mentre si trascina
      if (nodes.current[index]?.contains(document.activeElement)) (document.activeElement as HTMLElement).blur();
      // quello che resta del trascinamento di prima non deve valere per questo
      for (const node of nodes.current) for (const name of ["--tx", "--ty"]) node?.style.removeProperty(name);
      const box = within && nodes.current[index]?.closest(within)?.getBoundingClientRect();
      unit.current = box ? box.width / 100 : 1;
      // le caselle si misurano una volta sola, prima che qualcosa si muova
      slots.current = nodes.current.filter((n) => n !== null).map((n) => n.getBoundingClientRect());
      origin = slots.current[index];
      if (!origin) return false;
      frame = corner();
      picture = nodes.current[index]?.querySelector("img")?.src;
      return (lifted = true);
    };
    const find = (x: number, y: number, selector: string) =>
      document.elementsFromPoint(x, y).map((e) => e.closest<HTMLElement>(selector)).find(Boolean) ?? null;
    const follow = (x: number, y: number) => {
      if (copy) copy.style.translate = `${x - origin.width / 2}px ${y - origin.height / 2}px`;
    };
    /** Il tasto della schermata nuova più vicino alla copia, anche se il mouse è tra due tasti. */
    const nearby = (x: number, y: number, selector: string) => {
      let best: HTMLElement | null = null;
      let least = origin.width * 0.75;
      for (const node of nodes.current) {
        if (!node?.matches(selector)) continue;
        const c = centre(node.getBoundingClientRect());
        const away = Math.hypot(c.x - x, c.y - y);
        if (away < least) [best, least] = [node, away];
      }
      return best;
    };
    const wait = (next: HTMLElement | null, x: number, y: number) => {
      if (next === dwelling) return;
      window.clearTimeout(dwell);
      dwelling?.removeAttribute("data-wait");
      dwelling = next;
      if (!next || !latest.current.outside?.carry?.opens(next, index)) return;
      next.setAttribute("data-wait", "");
      dwell = window.setTimeout(() => {
        next.removeAttribute("data-wait");
        const carry = latest.current.outside?.carry;
        if (!carry?.opens(next, index)) return;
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
        opened = { place: next, box: next.getBoundingClientRect() };
        carry.open(next, index);
      }, DWELL_MS);
    };
    const over = (next: HTMLElement | null, host: Host = "yes") => {
      if (next !== place.current) place.current?.removeAttribute("data-over");
      const kind = host === "full" ? "full" : "yes";
      if (next && next.dataset.over !== kind) next.dataset.over = kind;
      place.current = next;
    };
    const move = (event: PointerEvent) => {
      if (event.pointerId !== pointer) return;
      // lasciato dove la finestra non lo ha saputo: non deve restare attaccato al mouse
      if (event.type === "pointermove" && event.buttons === 0) return cancel();
      const { clientX: px, clientY: py } = event;
      if (copy) {
        const carry = latest.current.outside?.carry;
        const selector = carry?.selector ?? "";
        // finché non ci si sposta vale ancora il posto di prima, non quello comparso sotto il puntatore
        const { place: last, box } = opened ?? {};
        const still = !!last && !last.isConnected && !!box && px >= box.left && px <= box.right && py >= box.top && py <= box.bottom;
        if (last && !last.isConnected && !still) opened = null;
        const zone = still ? last : (find(px, py, selector) ?? nearby(px, py, selector));
        follow(px, py);
        over(zone, zone ? carry?.host(zone) : undefined);
        wait(zone, px, py);
        return;
      }
      if (!lifted && (Math.hypot(px - startX, py - startY) < THRESHOLD || !lift())) return;
      // tutto si misura rispetto al riquadro com'era all'inizio
      const now = corner();
      const at = { x: px - now.x + frame.x, y: py - now.y + frame.y };
      const x = mode === "list" ? 0 : at.x - startX;
      const y = at.y - startY;
      const middle = { x: origin.left + origin.width / 2 + x, y: origin.top + origin.height / 2 + y };
      const { outside, into } = latest.current;
      // l'elemento trascinato sta sotto il puntatore: si guarda tutto quello che c'è in quel punto
      const zone = outside?.can(index) ? find(px, py, outside.selector) : null;
      const next: Landing = zone ? { to: index, into: null, full: false } : landing(mode, slots.current, index, at, middle, (i) => into?.host(index, i) ?? "no", current ?? undefined);
      const node = nodes.current[index];
      node?.style.setProperty("--tx", `${x / unit.current}`);
      node?.style.setProperty("--ty", `${y / unit.current}`);
      over(zone, zone ? outside?.host(zone, index) : undefined);
      wait(zone, px, py);
      if (!current) document.body.style.cursor = "grabbing";
      if (current && current.to === next.to && current.into === next.into && current.full === next.full) return;
      current = { ...next, from: index, grip: `${((startX - origin.left) / origin.width) * 100}% ${((startY - origin.top) / origin.height) * 100}%`, drop: null };
      setDrag(current);
    };
    const end = () => {
      stop.current = null;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("blur", cancel);
      window.removeEventListener("keydown", escape, true);
      window.clearTimeout(dwell);
      dwelling?.removeAttribute("data-wait");
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
    };
    /** Si adagia; se qualcosa è cambiato, resta lì finché arriva la schermata nuova. */
    const land = (drop: NonNullable<Drag["drop"]>, to: number, commit: (() => void) | null, map: Pending["map"]) => {
      if (!current) return;
      const mine: Pending = { landed: calm(), arrived: !commit, signature: latest.current.signature, map, emptied: drop.inside ? nodes.current[index] : null };
      pending.current = mine;
      setDrag({ ...current, to, drop });
      commit?.();
      if (settle()) return;
      timer.current = window.setTimeout(() => {
        mine.landed = true;
        if (settle()) return;
        timer.current = window.setTimeout(() => {
          mine.arrived = true;
          settle();
        }, GIVE_UP_MS);
      }, DROP_MS);
    };
    /** Di quanto spostarlo perché, rimpicciolito, il suo centro finisca al centro di `box`. */
    const toward = (box: DOMRect) => {
      const goal = centre(box);
      const gx = startX - origin.left;
      const gy = startY - origin.top;
      return { x: goal.x - origin.left - gx - (origin.width / 2 - gx) * INSIDE, y: goal.y - origin.top - gy - (origin.height / 2 - gy) * INSIDE, inside: true };
    };
    const back = () => land({ x: 0, y: 0, inside: false }, index, null, (i) => i);
    /** La copia si posa dove la si è lasciata, o svanisce. */
    const leave = (goal: DOMRect | null, inside: boolean) => {
      const old = copy;
      if (!old) return;
      if (calm()) return old.remove();
      const c = goal && centre(goal);
      const target = c ? { translate: `${c.x - origin.width / 2}px ${c.y - origin.height / 2}px` } : {};
      const last = inside ? { ...target, scale: INSIDE, opacity: 0 } : c ? { ...target, scale: 1, opacity: 0.92 } : { scale: 0.8, opacity: 0 };
      old.animate([{}, last], { duration: DROP_MS, easing: EASE, fill: "forwards" }).finished.then(
        () => old.remove(),
        () => old.remove(),
      );
    };
    /** Finché il bottone del mouse non torna su, rilasciarlo non è un clic. */
    const notClick = (released: boolean) => {
      dragged.current = true;
      // clic e doppio clic del rilascio arrivano subito: dopo, anche Invio sul controllo deve valere
      const reset = () => window.setTimeout(() => (dragged.current = false), 0);
      if (released) reset();
      else window.addEventListener("pointerup", reset, { once: true });
    };
    const cancel = () => {
      end();
      over(null);
      if (lifted) notClick(false);
      if (!copy) return back();
      leave(null, false);
      latest.current.outside?.carry?.onDrop(index, null);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || !lifted) return;
      // Esc annulla il trascinamento e basta: non chiude anche il menu
      event.stopPropagation();
      cancel();
    };
    const up = (event: PointerEvent) => {
      if (event.pointerId !== pointer) return;
      // l'ultimo tratto può non essere arrivato come movimento
      move(event);
      end();
      // spostato, ma la schermata di prima non era ancora arrivata: non è comunque un clic
      if (lifted || Math.hypot(event.clientX - startX, event.clientY - startY) >= THRESHOLD) notClick(true);
      if (!lifted) return;
      const zone = place.current;
      const { outside, into } = latest.current;
      const refused = zone?.dataset.over === "full";
      over(null);
      if (copy) {
        const inside = !!zone && outside?.carry?.host(zone) === "yes";
        leave(refused || !zone?.isConnected ? null : zone.getBoundingClientRect(), inside);
        return outside?.carry?.onDrop(index, refused ? null : zone);
      }
      if (!current) return;
      const { to, into: host, full } = current;
      const gone = (i: number) => (i === index ? null : i);
      if (refused) return back();
      if (zone && outside) {
        const box = zone.getBoundingClientRect();
        const now = corner();
        return land(toward(new DOMRect(box.left - now.x + frame.x, box.top - now.y + frame.y, box.width, box.height)), index, () => outside.onDrop(index, zone), gone);
      }
      if (host !== null) return full ? back() : land(toward(slots.current[host]), index, () => into?.onDrop(index, host), gone);
      if (to === index) return back();
      const [x, y] = offset(mode, slots.current, index, index, to);
      land({ x, y, inside: false }, to, () => latest.current.onDrop(index, to), (i) => position(mode, i, index, to));
    };

    stop.current = end;
    document.body.style.userSelect = "none";
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("blur", cancel);
    window.addEventListener("keydown", escape, true);
  };

  const style = (index: number): CSSProperties | undefined => {
    if (!drag || !slots.current[index]) return undefined;
    const step = within ? "1cqw" : "1px";
    // ha un suo livello: spostarlo non ridisegna quello che c'è sotto
    const moving = { translate: `calc(var(--tx) * ${step}) calc(var(--ty) * ${step})`, willChange: "translate" };
    const by = (x: number, y: number) => ({ "--tx": x / unit.current, "--ty": y / unit.current }) as CSSProperties;
    const glide = (ms: number) => `--tx ${ms}ms ${EASE}, --ty ${ms}ms ${EASE}`;
    if (index !== drag.from) return { ...moving, ...by(...offset(mode, slots.current, index, drag.from, drag.to)), transition: glide(SHIFT_MS) };
    const { drop, grip } = drag;
    // sopra una cartella si rimpicciolisce verso il puntatore; lasciato, vi scivola dentro e sparisce
    if (!drop) return { ...moving, scale: drag.into === null ? 1 : HOVERING, transformOrigin: grip, transition: `scale 160ms ${EASE}` };
    return {
      ...moving,
      ...by(drop.x, drop.y),
      scale: drop.inside ? INSIDE : 1,
      opacity: drop.inside ? 0 : 1,
      transformOrigin: grip,
      transition: `${glide(DROP_MS)}, scale ${DROP_MS}ms ${EASE}, opacity ${DROP_MS}ms ${EASE}`,
    };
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
    // sollevato, o già lasciato e in arrivo al suo posto
    "data-lifted": drag?.from === index ? (drag.drop ? "landing" : "held") : undefined,
    "data-into": drag?.into === index ? (drag.full ? "full" : "yes") : undefined,
    style: style(index),
  });

  /** Il posto verso cui sta andando l'elemento `index` in uno scambio. */
  const heading = (index: number) => (drag ? position(mode, index, drag.from, drag.to) : index);

  return { item, heading, shown: shown.current };
}
