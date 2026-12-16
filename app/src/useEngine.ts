import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";

import { send } from "./commands";

import type { EngineEvent, InputNote, Level, LogLine, Screen, Status } from "./types";
import { t } from "./i18n";

const LOG_LINES = 60;
/** Quanto resta in vista un livello dopo l'ultimo cambio. */
const LEVEL_MS = 1500;
/** Dopo aver girato una ghiera, per quanto vale il valore della finestra e non quello letto. */
const HOLD_MS = 600;
/** Ogni quanto, al massimo, si manda il valore mentre la ghiera gira. */
/** Gradi di uno scatto della manopola nella finestra. */
const NOTCH = 15;
const SEND_MS = 40;

/** Controlli premuti e rotazione delle manopole, per le animazioni. */
export interface Motion {
  pressed: ReadonlySet<string>;
  rotation: number[];
  turning: ReadonlySet<number>;
}

export function useEngine() {
  const [screen, setScreen] = useState<Screen | null>(null);
  const [status, setStatus] = useState<Status>({ connected: false, message: t("Starting…") });
  const [log, setLog] = useState<LogLine[]>([]);
  const [motion, setMotion] = useState<Motion>({
    pressed: new Set(),
    rotation: [-20, 30, 80],
    turning: new Set(),
  });
  const turnTimers = useRef<number[]>([]);
  /** Gradi girati e non ancora diventati uno scatto. */
  const loose = useRef([0, 0, 0]);
  const [level, setLevel] = useState<Level | null>(null);
  const levelTimer = useRef(0);
  /** A che punto è ogni ghiera; `null` per quelle che non regolano niente. */
  const [dials, setDialState] = useState<(Level | null)[]>([null, null, null]);
  // la stessa cosa leggibile subito: durante un trascinamento arrivano più movimenti per disegno
  const dialsNow = useRef(dials);
  const heldUntil = useRef([0, 0, 0]);
  const outbox = useRef(new Map<number, number>());
  const sending = useRef(0);

  const setDials = useCallback((next: (Level | null)[]) => {
    // i valori letti arrivano di continuo: si ridisegna solo se è cambiato qualcosa
    if (JSON.stringify(dialsNow.current) === JSON.stringify(next)) return;
    dialsNow.current = next;
    setDialState(next);
  }, []);

  const showLevel = useCallback((next: Level) => {
    setLevel(next);
    window.clearTimeout(levelTimer.current);
    levelTimer.current = window.setTimeout(() => setLevel(null), LEVEL_MS);
  }, []);

  /** La ghiera si illumina; quelle senza un valore da mostrare girano anche. */
  const spin = useCallback((index: number, degrees: number) => {
    setMotion((m) => {
      const rotation = m.rotation.map((r, i) => (i === index ? r + degrees : r));
      return { ...m, rotation, turning: new Set(m.turning).add(index) };
    });
    window.clearTimeout(turnTimers.current[index]);
    turnTimers.current[index] = window.setTimeout(() => {
      setMotion((m) => {
        const turning = new Set(m.turning);
        turning.delete(index);
        return { ...m, turning };
      });
    }, 700);
  }, []);

  const flush = useCallback(() => {
    for (const [knob, percent] of outbox.current) send({ type: "dial", knob, percent });
    outbox.current.clear();
    sending.current = window.setTimeout(() => {
      sending.current = 0;
      if (outbox.current.size) flush();
    }, SEND_MS);
  }, []);

  /** Sposta un valore prima che il computer risponda, e per un po' non dà retta a quello letto. */
  const predict = useCallback(
    (knob: number, points: number) => {
      const dial = dialsNow.current[knob];
      if (!dial || dial.missing) return dial;
      const percent = Math.min(100, Math.max(dial.min, dial.percent + points));
      // alzando si toglie il muto, come fa Windows
      const next = { ...dial, percent, muted: dial.muted && points <= 0 };
      heldUntil.current[knob] = performance.now() + HOLD_MS;
      setDials(dialsNow.current.map((old, i) => (i === knob ? next : old)));
      return next;
    },
    [setDials],
  );

  /** Ghiera girata nella finestra: si muove subito, e il computer la segue. */
  const turnDial = useCallback(
    (knob: number, points: number, degrees: number) => {
      spin(knob, degrees);
      const next = predict(knob, points);
      if (!next) {
        // senza un valore da regolare ogni scatto è un giro della manopola
        const total = loose.current[knob] + degrees;
        const notches = Math.trunc(total / NOTCH);
        loose.current[knob] = total - notches * NOTCH;
        for (let i = 0; i < Math.abs(notches); i++) send({ type: "turn", knob, direction: Math.sign(notches) });
        return;
      }
      showLevel(next);
      // a un'app che non suona si manda comunque: la risposta spiega perché non si muove
      outbox.current.set(knob, Math.round(next.percent));
      if (!sending.current) flush();
    },
    [spin, predict, showLevel, flush],
  );

  useEffect(() => {
    const input = (note: InputNote) => {
      if (note.event === "turn") return spin(note.index, note.direction * 15);
      const id = `${note.control}-${note.index}`;
      setMotion((m) => {
        const pressed = new Set(m.pressed);
        if (note.event === "down") pressed.add(id);
        else pressed.delete(id);
        return { ...m, pressed };
      });
    };

    /** La finestra sta girando quella ghiera: quello che arriva è già vecchio. */
    const held = (knob: number) => performance.now() < heldUntil.current[knob];

    let active = true;
    const unlisten = listen<EngineEvent>("engine", ({ payload }) => {
      switch (payload.type) {
        case "screen":
          setScreen(payload);
          break;
        case "status":
          setStatus({ connected: payload.connected, message: payload.message });
          break;
        case "input":
          input(payload);
          break;
        case "dials":
          setDials([0, 1, 2].map((i) => (held(i) ? dialsNow.current[i] : (payload.levels.find((l) => l.knob === i) ?? null))));
          break;
        case "turned": {
          // scatto della ghiera fisica: il pallino si muove subito
          const next = predict(payload.knob, payload.points);
          if (next && !next.missing) showLevel(next);
          break;
        }
        case "level":
          if (payload.knob !== null) {
            // mentre gira, la risposta è già vecchia; il muto cambiato invece va mostrato
            if (held(payload.knob) && !payload.missing && payload.muted === dialsNow.current[payload.knob]?.muted) break;
            setDials(dialsNow.current.map((old, i) => (i === payload.knob ? payload : old)));
          }
          showLevel(payload);
          break;
        case "log":
          setLog((lines) => [...lines, { at: payload.at, text: payload.text }].slice(-LOG_LINES));
          break;
      }
    });

    // quello che è successo prima che la finestra si mettesse in ascolto
    unlisten
      .then(() => invoke<import("./types").Snapshot>("snapshot"))
      .then((s) => {
        if (!active) return;
        if (s.screen) setScreen(s.screen);
        if (s.status.message) setStatus(s.status);
        setLog(s.log);
      });

    return () => {
      active = false;
      unlisten.then((stop) => stop());
    };
  }, [spin, setDials, showLevel, predict]);

  return { screen, status, log, motion, level, dials, turnDial };
}
