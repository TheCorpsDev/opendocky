import { Icon } from "./kit";
import { useLayoutEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { createPortal, flushSync } from "react-dom";

import { catalogue, entryValue, type Entry, type Group } from "../actions";
import { PLUGINS } from "../plugins";
import { PluginLogo } from "./PluginLogo";
import type { Gesture, Screen, Target, PluginId } from "../types";
import type { Into } from "./drop";
import { calm } from "../motion";
import { t } from "../i18n";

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
export const first = (target: Target | null): Slot => (target?.kind === "knob" ? "rotate" : "tap");

/** Per cercare senza badare a maiuscole e accenti. */
export const plain = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();

export function search(query: string, off: PluginId[] = [], withDesc = true) {
  const words = plain(query).split(/\s+/).filter(Boolean);
  return catalogue(off).map((g) => ({
    ...g,
    entries: g.entries.filter((e) => {
      const shown = t(e.name ?? e.label);
      // il nome del gruppo conta sempre: «tapo» o «spotify» mostrano tutte le azioni di quel gruppo
      const text = plain(withDesc ? `${shown} ${t(e.label)} ${e.desc ? t(e.desc) : ""} ${t(g.group)}` : `${shown} ${t(g.group)}`);
      return words.every((w) => text.includes(w));
    }),
  })).filter((g) => g.entries.length);
}

/** Le zone che compaiono sopra un controllo mentre gli si porta un'azione. */
interface Zones {
  target: Target;
  box: DOMRect;
  active: Slot | null;
  entry: Entry;
}

export function zonesFor(target: Target): [Slot, string][] {
  if (target.kind === "knob") return [["rotate", t("Rotate")], ["tap", t("Press")], ["hold", t("Long")]];
  return [["tap", t("Tap")], ["double", t("Double")], ["hold", t("Long")]];
}

interface Props {
  screen: Screen;
  /** La riga accesa nel menu del controllo aperto. */
  lit: Slot;
  /** Il controllo che riceve le azioni toccate. */
  selected: Target | null;
  icons: Map<string, string>;
  onPut: (entry: Entry, target: Target, slot: Slot) => void;
  /** Toglie quello che c'è in una riga. */
  onClear: (target: Target, slot: Slot) => void;
}

/** Il catalogo delle azioni: si toccano per metterle sul controllo scelto, o si trascinano sul dispositivo. */
export function Library({ screen, selected, icons, onPut, lit }: Props) {
  const [query, setQuery] = useState("");
  const [zones, setZones] = useState<Zones | null>(null);
  const [put, setPut] = useState("");
  /** La descrizione della scheda su cui si sosta, in una nuvola. */
  const [tip, setTip] = useState<{ text: string; left: number; top?: number; bottom?: number } | null>(null);
  const tipTimer = useRef(0);
  const hideTip = () => {
    window.clearTimeout(tipTimer.current);
    setTip(null);
  };
  const showTip = (entry: Entry, card: HTMLElement) => {
    window.clearTimeout(tipTimer.current);
    if (!entry.desc) return;
    tipTimer.current = window.setTimeout(() => {
      const r = card.getBoundingClientRect();
      const left = Math.min(Math.max(8, r.left), window.innerWidth - 238);
      const below = r.bottom + 110 < window.innerHeight;
      setTip({ text: entry.desc ? t(entry.desc) : "", left, ...(below ? { top: r.bottom + 6 } : { bottom: window.innerHeight - r.top + 6 }) });
    }, 280);
  };
  const [lifted, setLifted] = useState<{ entry: Entry; width: number } | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const ghost = useRef<HTMLDivElement>(null);
  /** Dove stavano schede e titoli prima di filtrare. */
  const before = useRef(new Map<string, DOMRect>());
  const dragged = useRef(false);

  /** Di partenza si cerca solo nei titoli; le descrizioni su richiesta. */
  const [inDesc, setInDesc] = useState(false);
  const groups = search(query, screen.plugins_off, inDesc);
  const more = !groups.length && !inDesc && query.trim() ? search(query, screen.plugins_off, true).length : 0;

  const filter = (next: string) => {
    // si misura adesso, comprese le animazioni a metà: si riparte da dove le cose si vedono
    before.current = new Map([...(list.current?.querySelectorAll<HTMLElement>("[data-flip]") ?? [])].map((e) => [e.dataset.flip!, e.getBoundingClientRect()]));
    setQuery(next);
    setInDesc(false);
  };

  // quello che resta scorre al suo nuovo posto, quello che torna compare
  useLayoutEffect(() => {
    if (!before.current.size || calm()) return;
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
    let over: { element: HTMLElement; target: Target; slot: Slot; into?: Into } | null = null;
    let open: { target: Target; element: HTMLElement } | null = null;
    let moving = false;

    /** Le zone cambiano solo passando a un altro controllo o a un'altra zona: ridisegnarle a ogni movimento ridisegna tutto il catalogo. */
    const aim = (target: Target, element: HTMLElement, active: Slot | null) =>
      setZones((z) => (z && z.target.kind === target.kind && z.target.index === target.index ? (z.active === active ? z : { ...z, active }) : { target, box: element.getBoundingClientRect(), active, entry }));
    const light = (next: typeof over) => {
      if (over?.element === next?.element) {
        over = next;
        return;
      }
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
        document.body.classList.add("dragging");
      }
      // senza ridisegnare: solo la posizione, così segue il puntatore senza scatti
      const under = document.elementFromPoint(event.clientX, event.clientY);
      const element = under?.closest<HTMLElement>("[data-zone], [data-into], [data-slot], [data-control]:not(.device-still *)") ?? null;
      const targetOf = (name: string) => {
        const [kind, index] = name.split(":");
        return { kind: kind as Target["kind"], index: Number(index) };
      };
      let hit: typeof over = null;
      if (element?.dataset.zone && open) {
        const slot = element.dataset.zone as Slot;
        if (canPut(entry, open.target, slot)) hit = { element: open.element, target: open.target, slot };
        aim(open.target, open.element, hit ? slot : null);
      } else if (element?.dataset.into !== undefined) {
        const into = (element as HTMLElement & { into?: Into }).into;
        if (into && selected && into.accepts(entry)) hit = { element, target: selected, slot: "tap", into };
        open = null;
        setZones(null);
      } else if (element?.dataset.slot) {
        const row = element.dataset.slot as Slot;
        if (selected && canPut(entry, selected, row)) hit = { element, target: selected, slot: row };
        open = null;
        setZones(null);
      } else if (element?.dataset.control) {
        const target = targetOf(element.dataset.control);
        const slot = natural(entry, target);
        const fits = canPut(entry, target, slot);
        if (fits) hit = { element, target, slot };
        open = { target, element };
        aim(target, element, fits ? slot : null);
      } else if (open) {
        // tra il controllo e le sue zone c'è un filo di spazio: non devono sparire
        const a = open.element.getBoundingClientRect();
        const b = document.querySelector(".zones")?.getBoundingClientRect() ?? a;
        const x = event.clientX, y = event.clientY, pad = 10;
        if (x < Math.min(a.left, b.left) - pad || x > Math.max(a.right, b.right) + pad || y < Math.min(a.top, b.top) - pad || y > Math.max(a.bottom, b.bottom) + pad) {
          open = null;
          setZones(null);
        }
      }
      light(hit);
      if (ghost.current) {
        ghost.current.style.translate = open ? `${event.clientX + 8}px ${event.clientY + 16}px` : `${event.clientX - offset.x}px ${event.clientY - offset.y}px`;
        ghost.current.style.scale = open ? "0.72" : "";
      }
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("blur", cancel);
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
      document.body.classList.remove("dragging");
      setZones(null);
    };
    /** La copia raggiunge il punto d'arrivo e sparisce. */
    const settle = (to: DOMRect, vanish: boolean) => {
      const copy = ghost.current;
      if (!copy || calm()) return setLifted(null);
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
      if (hit.into) hit.into.put(entry);
      else apply(entry, hit.target, hit.slot);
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
      <span className={`ii${entry.picture ? " pic" : ""}`} style={{ background: entry.color }}>
        {entry.picture ? (
          <img src={entry.picture} alt="" draggable={false} />
        ) : (
          /* icone integrate nell'app, non provengono dall'esterno */
          <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icons.get(entry.icon) ?? "" }} />
        )}
      </span>
      <span className="text">
        <span className="in">{t(entry.name ?? entry.label)}</span>
        {entry.desc && <span className="id">{t(entry.desc)}</span>}
      </span>
    </>
  );

  return (
    <div className="library">
      <div className="library-head">
        <div className="search">
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="11" cy="11" r="7" />
            <path d="m20 20-4-4" />
          </svg>
          <input
            aria-label={t("Search for an action")}
            placeholder={t("Search for an action")}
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
      </div>

      <div className="cats" ref={list} onScroll={hideTip}>
        {groups.map((g) => (
          <section key={g.group} className="cat" aria-label={t(g.group)}>
            <h4 data-flip={`group:${g.group}`}>
              <GroupLogo group={g} icons={icons} />
              {t(g.group)}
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
                    title={off ? (entry.type ? t("It goes on another row") : t("It is set by turning a knob: the “Rotate” row")) : undefined}
                    aria-description={entry.desc && t(entry.desc)}
                    // non «disabled»: si deve poter trascinare lo stesso su un controllo adatto
                    aria-disabled={off || undefined}
                    onPointerDown={(e) => {
                      hideTip();
                      start(entry)(e);
                    }}
                    onPointerEnter={(e) => e.pointerType === "mouse" && showTip(entry, e.currentTarget)}
                    onPointerLeave={hideTip}
                    onFocus={(e) => e.currentTarget.matches(":focus-visible") && showTip(entry, e.currentTarget)}
                    onBlur={hideTip}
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
        {!groups.length && (
          <div className="none">
            <p>{more ? t("No result in the titles.") : t("No action for “{0}”.", query.trim())}</p>
            {more > 0 && (
              <button type="button" className="btn" onClick={() => setInDesc(true)}>
                <Icon name="search" />
                {t("Search the descriptions too")}
              </button>
            )}
          </div>
        )}
      </div>

      {tip && (
        <div className="card-tip" role="tooltip" style={{ left: tip.left, top: tip.top, bottom: tip.bottom }}>
          {tip.text}
        </div>
      )}

      {lifted && (
        <div className="item ghost" ref={ghost} style={{ width: lifted.width }} aria-hidden="true">
          {face(lifted.entry)}
        </div>
      )}

      {zones && createPortal(<ZonePills zones={zones} screen={screen} />, document.body)}
    </div>
  );
}

/** Il riquadro accanto al titolo di un gruppo: il logo del plugin, o un'icona su fondo grigio. */
function GroupLogo({ group, icons }: { group: Group; icons: Map<string, string> }) {
  const plugin = PLUGINS.find((p) => p.id === group.plugin);
  if (plugin)
    return (
      <span className="pic mini" style={{ background: plugin.color }}>
        <PluginLogo id={plugin.id} />
      </span>
    );
  return (
    <span className="pic mini plain">
      {/* icone integrate nell'app, non provengono dall'esterno */}
      <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icons.get(group.icon ?? "") ?? "" }} />
    </span>
  );
}

/** Sopra il controllo: una zona per gesto, con quello che fa adesso. */
function ZonePills({ zones, screen }: { zones: Zones; screen: Screen }) {
  const { target, box, active, entry } = zones;
  const list = zonesFor(target);
  const control = target.kind === "key" ? screen.keys[target.index] : target.kind === "button" ? screen.buttons[target.index] : screen.knobs[target.index];
  const now = (slot: Slot) => {
    if (slot === "rotate") return "rotate" in control && control.rotate.type !== "none" ? control.action.replace(t("Turn: "), "") : "";
    return control.texts[["tap", "double", "hold"].indexOf(slot)];
  };
  const width = 336;
  const left = Math.max(8, Math.min(box.left + box.width / 2 - width / 2, window.innerWidth - width - 8));
  const above = box.top - 66;
  return (
    <div className="zones" style={{ left, top: above < 8 ? box.bottom + 8 : above, width }}>
      {list.map(([slot, label]) => (
        <div key={slot} data-zone={slot} className={`zone${active === slot ? " on" : ""}${canPut(entry, target, slot) ? "" : " no"}`}>
          <b>{label}</b>
          <small>{now(slot) || t("Nothing")}</small>
        </div>
      ))}
    </div>
  );
}
