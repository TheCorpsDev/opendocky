/* Le regole del trascinamento, senza schermo: dove va a finire quello che si porta. */

/**
 * - `list`: colonna di righe anche di altezze diverse; le altre scorrono per fare posto
 * - `grid`: caselle tutte uguali, anche su più righe; le altre scorrono per fare posto
 * - `swap`: posti fissi; quello sotto va al posto del trascinato
 */
export type Mode = "list" | "grid" | "swap";

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface Point {
  x: number;
  y: number;
}

/** Se un posto accoglie quello che si porta, come una cartella; `full`: lo farebbe, ma è pieno. */
export type Host = "no" | "yes" | "full";

export interface Landing {
  to: number;
  /** Il posto in cui si entrerebbe: lui non si sposta, e nemmeno gli altri. */
  into: number | null;
  full: boolean;
}

/** Nello scambio, più lontano di così (in larghezze) da tutti non si va da nessuna parte. */
const REACH = 0.75;
/** Quanto è più facile restare dove si è che cambiare: sui confini non deve lampeggiare. */
const STICKY = 0.06;

export const centre = (b: Box): Point => ({ x: b.left + b.width / 2, y: b.top + b.height / 2 });

const holds = (b: Box, p: Point, margin: number) =>
  p.x > b.left - margin && p.x < b.left + b.width + margin && p.y > b.top - margin && p.y < b.top + b.height + margin;

/**
 * Dove va l'elemento `from`. Si entra in una cartella se ci sta sopra il puntatore **o** se ci sta
 * sopra l'elemento: chi lo prende da un angolo guarda l'elemento, chi lo prende dal centro il mouse.
 * Chi può entrare non la scambia mai, così la cartella non scappa mentre ci si avvicina.
 */
export function landing(mode: Mode, slots: Box[], from: number, pointer: Point, middle: Point, host: (to: number) => Host, now?: Landing): Landing {
  const stay = now?.into ?? now?.to ?? from;
  const away = slots.map((s, i) => {
    const c = centre(s);
    return Math.hypot(c.x - middle.x, c.y - middle.y) - (i === stay ? s.width * STICKY : 0);
  });
  const nearest = away.indexOf(Math.min(...away));
  const under = slots.findIndex((s, i) => i !== from && host(i) !== "no" && holds(s, pointer, i === now?.into ? s.width * STICKY : 0));
  const reached = mode !== "swap" || away[nearest] <= slots[nearest].width * REACH;
  const at = under >= 0 ? under : reached && nearest !== from && host(nearest) !== "no" ? nearest : -1;
  if (at >= 0) return { to: from, into: at, full: host(at) === "full" };
  return { to: reached ? nearest : from, into: null, full: false };
}

/** Dove finisce l'elemento `index` se quello in `from` va in `to`. */
export function position(mode: Mode, index: number, from: number, to: number) {
  if (index === from) return to;
  if (mode === "swap") return index === to ? from : index;
  if (from < to && index > from && index <= to) return index - 1;
  if (to < from && index >= to && index < from) return index + 1;
  return index;
}

/** Di quanto va spostato ogni elemento mentre `from` sta andando in `to`. */
export function offset(mode: Mode, slots: Box[], index: number, from: number, to: number): [number, number] {
  const here = slots[index];
  if (mode === "swap") {
    // tra i centri: i posti possono avere grandezze diverse (le manopole)
    const a = centre(here);
    const b = centre(slots[position(mode, index, from, to)]);
    return [b.x - a.x, b.y - a.y];
  }
  if (mode === "grid") {
    const there = slots[position(mode, index, from, to)];
    return [there.left - here.left, there.top - here.top];
  }
  if (index === from) {
    return [0, to > from ? slots[to].top + slots[to].height - here.top - here.height : slots[to].top - here.top];
  }
  const gap = slots.length > 1 ? slots[1].top - slots[0].top - slots[0].height : 0;
  return [0, (position(mode, index, from, to) - index) * (slots[from].height + gap)];
}
