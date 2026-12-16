import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { t } from "../i18n";

/** Un passo della guida: `target` è il selettore CSS del pezzo da illuminare (senza, la nuvola sta al centro). */
export type TourStep = { target?: string; title: string; body: string; before?: () => void };

type Box = { left: number; top: number; width: number; height: number };

const PAD = 8;
const CARD_W = 380;

/** Il riquadro di un elemento, se c'è e si vede. */
function boxOf(selector?: string): Box | null {
  if (!selector) return null;
  const node = document.querySelector(selector);
  if (!node) return null;
  const r = node.getBoundingClientRect();
  if (r.width === 0 && r.height === 0) return null;
  return { left: r.left - PAD, top: r.top - PAD, width: r.width + PAD * 2, height: r.height + PAD * 2 };
}

/** Dove mettere la nuvola: dal lato dove c'è più spazio, tenuta dentro la finestra. */
function place(box: Box | null, cardHeight: number): { left: number; top: number } {
  const w = window.innerWidth;
  const h = window.innerHeight;
  const clampX = (x: number) => Math.max(12, Math.min(w - CARD_W - 12, x));
  const clampY = (y: number) => Math.max(12, Math.min(h - cardHeight - 12, y));
  if (!box) return { left: (w - CARD_W) / 2, top: Math.max(12, (h - cardHeight) / 2) };
  const room = { right: w - (box.left + box.width), left: box.left, below: h - (box.top + box.height), above: box.top };
  const gap = 16;
  if (room.right >= CARD_W + gap + 12) return { left: box.left + box.width + gap, top: clampY(box.top + box.height / 2 - cardHeight / 2) };
  if (room.left >= CARD_W + gap + 12) return { left: box.left - gap - CARD_W, top: clampY(box.top + box.height / 2 - cardHeight / 2) };
  if (room.below >= cardHeight + gap + 12) return { left: clampX(box.left + box.width / 2 - CARD_W / 2), top: box.top + box.height + gap };
  return { left: clampX(box.left + box.width / 2 - CARD_W / 2), top: clampY(box.top - gap - cardHeight) };
}

/** La guida al primo avvio: lo schermo si oscura e una nuvola indica un pezzo dell'app alla volta. */
export function Tour({ steps, onClose }: { steps: TourStep[]; onClose: () => void }) {
  const [at, setAt] = useState(0);
  const [box, setBox] = useState<Box | null>(null);
  const [spot, setSpot] = useState({ left: 0, top: 0 });
  const card = useRef<HTMLDivElement>(null);
  const next = useRef<HTMLButtonElement>(null);
  const step = steps[at];
  const last = at === steps.length - 1;

  // prima di mostrare il passo, l'app lo prepara (apre la colonna delle azioni, per dire)
  useEffect(() => {
    step.before?.();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [at]);

  // il riquadro si rimisura a ogni passo, al ridimensionare e poco dopo (la colonna si apre con un'animazione)
  useLayoutEffect(() => {
    const measure = () => {
      const found = boxOf(step.target);
      setBox(found);
      setSpot(place(found, card.current?.offsetHeight ?? 170));
    };
    measure();
    const timers = [60, 250, 500].map((ms) => window.setTimeout(measure, ms));
    window.addEventListener("resize", measure);
    return () => {
      timers.forEach(window.clearTimeout);
      window.removeEventListener("resize", measure);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [at]);

  useEffect(() => {
    next.current?.focus();
  }, [at]);

  const go = (delta: number) => {
    const to = at + delta;
    if (to < 0) return;
    if (to >= steps.length) onClose();
    else setAt(to);
  };

  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (e.key === "ArrowRight") go(1);
      else if (e.key === "ArrowLeft") go(-1);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", keys, true);
    return () => window.removeEventListener("keydown", keys, true);
  });

  return (
    <div className="tour" role="dialog" aria-modal="true" aria-label={t("First-run guide")}>
      {box ? <div className="tour-hole" style={box} /> : <div className="tour-dim" />}
      <div className="tour-card" ref={card} style={{ left: spot.left, top: spot.top, width: CARD_W }}>
        <span className="tour-count">
          {t("Step {0} of {1}", at + 1, steps.length)}
        </span>
        <h2>{step.title}</h2>
        <p>{step.body}</p>
        <div className="tour-actions">
          {last ? (
            <span />
          ) : (
            <button type="button" className="tour-skip" onClick={onClose}>
              {t("Skip")}
            </button>
          )}
          <span className="tour-nav">
            {at > 0 && (
              <button type="button" className="btn" onClick={() => go(-1)}>
                {t("Back")}
              </button>
            )}
            <button type="button" className="btn primary" ref={next} onClick={() => go(1)}>
              {last ? t("Done") : t("Next")}
            </button>
          </span>
        </div>
      </div>
    </div>
  );
}
