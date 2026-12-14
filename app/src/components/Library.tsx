import { useLayoutEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { flushSync } from "react-dom";

import { catalogue, entryValue, type Entry } from "../actions";
import type { Gesture, Screen, Target, PluginId } from "../types";
import { BUTTON_NAMES, KNOB_NAMES, RoundPreview } from "./Editor";

/** Pixel oltre i quali un clic diventa un trascinamento. */
const THRESHOLD = 5;
const SHIFT_MS = 220;
const BACK_MS = 200;
const EASE = "cubic-bezier(0.2, 0.8, 0.2, 1)";

export function cardId(e: Entry) {
  if (e.key) return `media:${e.key}`;
  if (!e.type) return `rotate:${e.rotate}`;
  return entryValue(e);
}

/** La riga che riceve un'azione: un gesto, o la rotazione delle manopole. */
export type Slot = Gesture | "rotate";

/** Se l'azione può andare in quella riga del controllo: la rotazione prende solo volume e
 * luminosità, i gesti il resto. */
export function canPut(entry: Entry, target: Target, slot: Slot) {
  if (slot === "rotate") return target.kind === "knob" && !!entry.rotate;
  if (entry.lcd && (target.kind !== "key" || slot !== "tap")) return false;
  return !!entry.type && !(target.kind === "knob" && slot === "double");
}

/** La riga che prende un'azione portata su un controllo senza sceglierne una. */
export const natural = (entry: Entry, target: Target): Slot => (target.kind === "knob" && entry.rotate ? "rotate" : "tap");

/** La riga accesa appena si sceglie un controllo: la prima. */
const first = (target: Target | null): Slot => (target?.kind === "knob" ? "rotate" : "tap");

/** Per cercare senza badare a maiuscole e accenti. */
export const plain = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();

const still = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

export function search(query: string, off: PluginId[] = []) {
  const words = plain(query).split(/\s+/).filter(Boolean);
  return catalogue(off).map((g) => ({
    group: g.group,
    entries: g.entries.filter((e) => {
      const text = plain(`${e.name ?? e.label} ${e.label} ${e.desc ?? ""} ${g.group}`);
      return words.every((w) => text.includes(w));
    }),
  })).filter((g) => g.entries.length);
}

interface Props {
  screen: Screen;
  /** Il controllo che riceve le azioni toccate. */
  selected: Target | null;
  icons: Map<string, string>;
  onPut: (entry: Entry, target: Target, slot: Slot) => void;
  /** Toglie quello che c'è in una riga. */
  onClear: (target: Target, slot: Slot) => void;
}

const GESTURES: [Gesture, string, string][] = [
  ["tap", "Tocco", "press"],
  ["double", "Doppio tocco", "double"],
  ["hold", "Pressione lunga", "hold"],
];

/** Il catalogo delle azioni: si toccano per metterle sul controllo scelto, o si trascinano sul dispositivo. */
export function Library({ screen, selected, icons, onPut, onClear }: Props) {
  const [query, setQuery] = useState("");
  const [lit, setLit] = useState<Slot>(() => first(selected));
  const [put, setPut] = useState("");
  const [lifted, setLifted] = useState<{ entry: Entry; width: number } | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const ghost = useRef<HTMLDivElement>(null);
  /** Dove stavano schede e titoli prima di filtrare. */
  const before = useRef(new Map<string, DOMRect>());
  const dragged = useRef(false);

  // scelto un altro controllo si ricomincia dalla prima riga
  const chosen = selected ? `${selected.kind}${selected.index}` : "";
  const [shown, setShown] = useState(chosen);
  if (shown !== chosen) {
    setShown(chosen);
    setLit(first(selected));
  }

  const knob = selected?.kind === "knob";
  const groups = search(query, screen.plugins_off);

  const filter = (next: string) => {
    // si misura adesso, comprese le animazioni a metà: si riparte da dove le cose si vedono
    before.current = new Map([...(list.current?.querySelectorAll<HTMLElement>("[data-flip]") ?? [])].map((e) => [e.dataset.flip!, e.getBoundingClientRect()]));
    setQuery(next);
  };

  // quello che resta scorre al suo nuovo posto, quello che torna compare
  useLayoutEffect(() => {
    if (!before.current.size || still()) return;
    for (const element of list.current?.querySelectorAll<HTMLElement>("[data-flip]") ?? []) {
      element.getAnimations().forEach((a) => a.cancel());
      const old = before.current.get(element.dataset.flip!);
      if (!old) {
        element.animate([{ opacity: 0, scale: "0.92" }, {}], { duration: SHIFT_MS, easing: EASE });
        continue;
      }
      const now = element.getBoundingClientRect();
      const x = old.left - now.left;
      const y = old.top - now.top;
      if (Math.abs(x) > 0.5 || Math.abs(y) > 0.5) element.animate([{ translate: `${x}px ${y}px` }, { translate: "0px 0px" }], { duration: SHIFT_MS, easing: EASE });
    }
    before.current = new Map();
  }, [query]);

  const apply = (entry: Entry, target: Target, slot: Slot) => {
    onPut(entry, target, slot);
    setPut(cardId(entry));
    window.setTimeout(() => setPut(""), 500);
  };

  /* Il trascinamento: una copia della scheda segue il puntatore, il controllo sotto si illumina. */
  const start = (entry: Entry) => (e: ReactPointerEvent<HTMLButtonElement>) => {
    dragged.current = false;
    if (e.button !== 0 || lifted) return;
    const card = e.currentTarget;
    const box = card.getBoundingClientRect();
    const offset = { x: e.clientX - box.left, y: e.clientY - box.top };
    const from = { x: e.clientX, y: e.clientY };
    let over: { element: HTMLElement; target: Target; slot: Slot } | null = null;
    let moving = false;

    const light = (next: typeof over) => {
      if (over?.element === next?.element) return;
      over?.element.removeAttribute("data-drop");
      next?.element.setAttribute("data-drop", "");
      over = next;
    };
    const move = (event: PointerEvent) => {
      if (!moving && Math.hypot(event.clientX - from.x, event.clientY - from.y) < THRESHOLD) return;
      if (!moving) {
        moving = true;
        // la copia serve subito, per poterla muovere
        flushSync(() => setLifted({ entry, width: box.width }));
        document.body.style.cursor = "grabbing";
      }
      // senza ridisegnare: solo la posizione, così segue il puntatore senza scatti
      if (ghost.current) ghost.current.style.translate = `${event.clientX - offset.x}px ${event.clientY - offset.y}px`;
      const element = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>("[data-control], [data-slot]") ?? null;
      const row = element?.dataset.slot as Slot | undefined;
      let hit: typeof over = null;
      if (element && row) {
        if (selected && canPut(entry, selected, row)) hit = { element, target: selected, slot: row };
      } else if (element) {
        const [kind, index] = element.dataset.control!.split(":");
        const target = { kind: kind as Target["kind"], index: Number(index) };
        // sul controllo scelto vale la riga accesa, se l'azione ci può andare
        const same = target.kind === selected?.kind && target.index === selected.index;
        const slot = same && canPut(entry, target, lit) ? lit : natural(entry, target);
        if (canPut(entry, target, slot)) hit = { element, target, slot };
      }
      light(hit);
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("blur", cancel);
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
    };
    /** La copia raggiunge il punto d'arrivo e sparisce. */
    const settle = (to: DOMRect, vanish: boolean) => {
      const copy = ghost.current;
      if (!copy || still()) return setLifted(null);
      const size = copy.getBoundingClientRect();
      const x = to.left + (vanish ? (to.width - size.width) / 2 : 0);
      const y = to.top + (vanish ? (to.height - size.height) / 2 : 0);
      copy.animate([{}, { translate: `${x}px ${y}px`, scale: vanish ? "0.4" : "1", rotate: "0deg", opacity: vanish ? 0 : 0.6 }], { duration: BACK_MS, easing: EASE, fill: "forwards" }).onfinish = () => setLifted(null);
    };
    const cancel = () => {
      end();
      light(null);
      if (moving) settle(card.getBoundingClientRect(), false);
    };
    const up = () => {
      end();
      if (!moving) return;
      dragged.current = true;
      window.setTimeout(() => (dragged.current = false), 0);
      const hit = over;
      light(null);
      if (!hit) return settle(card.getBoundingClientRect(), false);
      apply(entry, hit.target, hit.slot);
      settle(hit.element.getBoundingClientRect(), true);
    };

    document.body.style.userSelect = "none";
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("blur", cancel);
  };

  const face = (entry: Entry) => (
    <>
      <span className="ii" style={{ background: entry.color }}>
        {/* icone integrate nell'app, non provengono dall'esterno */}
        <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icons.get(entry.icon) ?? "" }} />
      </span>
      <span className="text">
        <span className="in">{entry.name ?? entry.label}</span>
        {entry.desc && <span className="id">{entry.desc}</span>}
      </span>
    </>
  );

  const key = selected?.kind === "key" ? screen.keys[selected.index] : undefined;
  const round = selected?.kind === "button" ? screen.buttons[selected.index] : knob ? screen.knobs[selected!.index] : undefined;
  const data = key ?? round;

  const row = (slot: Slot, label: string, icon: string, text: string) => {
    const on = slot === lit;
    const content = (
      <>
        <span className="gi">
          <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icons.get(icon) ?? "" }} />
        </span>
        <span className="text">
          <span className="gn">{label}</span>
          {/* cambiando testo rinasce, e si vede che è arrivato */}
          <span key={text} className={`gv${text ? "" : " empty"}`}>
            {text || (slot === "rotate" ? "Niente (volume o luminosità)" : "Niente")}
          </span>
        </span>
      </>
    );
    return (
      <div key={slot} className={`slot${on ? " on" : ""}`} data-slot={slot}>
        <button type="button" className="slot-pick" role="radio" aria-checked={on} onClick={() => setLit(slot)}>
          {content}
        </button>
        {text && selected && (
          <button type="button" className="slot-clear" aria-label={`Togli: ${label}`} title="Togli" onClick={() => onClear(selected, slot)}>
            ×
          </button>
        )}
      </div>
    );
  };

  return (
    <div className="library">
      <div className="library-head">
        <div className="search">
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="11" cy="11" r="7" />
            <path d="m20 20-4-4" />
          </svg>
          <input
            aria-label="Cerca un'azione"
            placeholder="Cerca un'azione"
            autoComplete="off"
            spellCheck={false}
            value={query}
            onChange={(e) => filter(e.target.value)}
            onKeyDown={(e) => {
              if (e.key !== "Escape" || !query) return;
              e.stopPropagation();
              filter("");
            }}
          />
        </div>

        {selected && data ? (
          <div className="target">
            <div className="target-head">
              {key ? <img src={key.image} alt="" /> : <RoundPreview control={round!} />}
              <div>
                <b>{selected.kind === "key" ? `Tasto ${selected.index + 1}` : (selected.kind === "button" ? BUTTON_NAMES : KNOB_NAMES)[selected.index]}</b>
                <small>Tocca un'azione: va nella riga accesa.</small>
              </div>
            </div>
            <div className="slots" role="radiogroup" aria-label="Dove va l'azione">
              {knob && row("rotate", "Rotazione", "rotate", round!.rotate && round!.rotate.type !== "none" ? round!.action : "")}
              {GESTURES.filter(([g]) => !(knob && g === "double")).map(([g, label, icon]) => row(g, knob && g === "tap" ? "Pressione" : label, icon, data.texts[["tap", "double", "hold"].indexOf(g)]))}
            </div>
          </div>
        ) : (
          <p className="libhint">Seleziona un controllo sul dispositivo per vedere cosa fa, oppure trascinaci sopra un'azione.</p>
        )}
      </div>

      <div className="cats" ref={list}>
        {groups.map((g) => (
          <section key={g.group} className="cat" aria-label={g.group}>
            <h4 data-flip={`group:${g.group}`}>
              {g.group}
              <span>{g.entries.length}</span>
            </h4>
            <div className="items">
              {g.entries.map((entry) => {
                const id = cardId(entry);
                const off = !!selected && !canPut(entry, selected, lit);
                return (
                  <button
                    key={id}
                    type="button"
                    data-flip={id}
                    className={`item${put === id ? " put" : ""}${lifted && cardId(lifted.entry) === id ? " away" : ""}`}
                    title={off ? (entry.type ? "Si mette su un'altra riga" : "Si regola girando una manopola: riga «Rotazione»") : (entry.desc ?? entry.label)}
                    // non «disabled»: si deve poter trascinare lo stesso su un controllo adatto
                    aria-disabled={off || undefined}
                    onPointerDown={start(entry)}
                    onClick={() => {
                      if (!dragged.current && selected && !off) apply(entry, selected, lit);
                    }}
                  >
                    {face(entry)}
                  </button>
                );
              })}
            </div>
          </section>
        ))}
        {!groups.length && <p className="muted none">Nessuna azione per «{query.trim()}».</p>}
      </div>

      {lifted && (
        <div className="item ghost" ref={ghost} style={{ width: lifted.width }} aria-hidden="true">
          {face(lifted.entry)}
        </div>
      )}
    </div>
  );
}
