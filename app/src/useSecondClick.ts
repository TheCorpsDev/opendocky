import { useEffect, useRef } from "react";

import type { Target } from "./types";

/** Entro quanto e quanto vicino due clic sono un doppio clic, come in Windows. */
const DOUBLE_MS = 500;
const NEAR = 5;

interface First {
  target: Target;
  x: number;
  y: number;
  at: number;
}

const near = (e: MouseEvent, first: First) => Math.hypot(e.clientX - first.x, e.clientY - first.y) <= NEAR;

/** Il primo clic su un controllo ne apre il menu, e il dispositivo si sposta: il secondo clic di un
 * doppio clic cade dove il controllo non c'è più, spesso sul menu. Vale lo stesso per quel controllo.
 * Restituisce la funzione da chiamare quando un clic apre il menu. */
export function useSecondClick(onDouble: (target: Target) => void) {
  const latest = useRef(onDouble);
  latest.current = onDouble;
  /** L'ultimo rilascio del mouse. */
  const up = useRef({ x: 0, y: 0, at: -Infinity });
  const opened = useRef<First | null>(null);
  /** Quello del doppio clic in corso: finché non si rilascia, chi sta sotto il mouse non lo sente. */
  const taken = useRef<First | null>(null);

  useEffect(() => {
    const hide = (e: Event) => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    const down = (e: PointerEvent) => {
      const first = opened.current;
      opened.current = taken.current = null;
      if (!first || e.button !== 0 || e.timeStamp - first.at > DOUBLE_MS || !near(e, first)) return;
      // è ancora lì: ci pensa il doppio clic normale
      if ((e.target as Element).closest<HTMLElement>("[data-control]")?.dataset.control === `${first.target.kind}:${first.target.index}`) return;
      taken.current = first;
      hide(e);
    };
    const released = (e: PointerEvent) => {
      up.current = { x: e.clientX, y: e.clientY, at: e.timeStamp };
      if (!taken.current) return;
      hide(e);
      // clic e doppio clic del rilascio arrivano subito; dopo, un Invio su un pulsante deve valere
      window.setTimeout(() => (taken.current = null), 0);
    };
    const rest = (e: MouseEvent) => {
      if (!taken.current) return;
      hide(e);
      if (e.type === "click" && near(e, taken.current)) latest.current(taken.current.target);
    };
    const rests = ["mousedown", "mouseup", "click", "dblclick"] as const;
    window.addEventListener("pointerdown", down, true);
    window.addEventListener("pointerup", released, true);
    for (const type of rests) window.addEventListener(type, rest, true);
    return () => {
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("pointerup", released, true);
      for (const type of rests) window.removeEventListener(type, rest, true);
    };
  }, []);

  return (target: Target) => (opened.current = { target, ...up.current });
}
