import { describe, expect, test } from "vitest";
import { centre, landing, offset, position, type Box, type Host, type Landing, type Point } from "./dragRules";

/* I sei tasti dell'AKP03E, con le proporzioni vere (vedi Device.tsx) su un dispositivo largo 733. */
const U = 7.33;
const SLOTS: Box[] = [0, 1, 2, 3, 4, 5].map((i) => ({ left: (11.1 + (i % 3) * 15.3) * U, top: (10.1 + Math.floor(i / 3) * 14.65) * U, width: 12.1 * U, height: 12.1 * U }));
const FOLDER = 1;
const host = (at: number, kind: Host = "yes") => (i: number): Host => (i === at ? kind : "no");
const GRABS = [0.04, 0.25, 0.5, 0.75, 0.96].flatMap((x) => [0.04, 0.25, 0.5, 0.75, 0.96].map((y) => ({ x, y })));

/** Preso nel punto `grab` (0-1), l'elemento `from` è portato con l'angolo in `corner`. */
function carry(from: number, grab: Point, corner: Point, hosts: (i: number) => Host, now?: Landing) {
  const s = SLOTS[from];
  const pointer = { x: corner.x + s.width * grab.x, y: corner.y + s.height * grab.y };
  return landing("swap", SLOTS, from, pointer, { x: corner.x + s.width / 2, y: corner.y + s.height / 2 }, hosts, now);
}

describe("entrare in una cartella", () => {
  const f = SLOTS[FOLDER];

  test("con il tasto sopra la cartella ci si entra, da qualunque punto lo si sia preso", () => {
    for (const from of [0, 2, 3, 4, 5])
      for (const grab of GRABS) expect(carry(from, grab, { x: f.left, y: f.top }, host(FOLDER)), `${from} preso in ${grab.x},${grab.y}`).toEqual({ to: from, into: FOLDER, full: false });
  });

  test("con il mouse sulla cartella ci si entra, da qualunque punto si sia preso il tasto", () => {
    for (const from of [0, 2, 3, 5])
      for (const grab of GRABS)
        for (const aim of GRABS) {
          const p = { x: f.left + f.width * aim.x, y: f.top + f.height * aim.y };
          expect(carry(from, grab, { x: p.x - f.width * grab.x, y: p.y - f.height * grab.y }, host(FOLDER)).into).toBe(FOLDER);
        }
  });

  test("avvicinandosi la cartella non si sposta mai", () => {
    for (const from of [0, 2, 3, 4, 5])
      for (const grab of GRABS)
        for (let step = 0; step <= 40; step++) {
          const s = SLOTS[from];
          const at = { x: s.left + ((f.left - s.left) * step) / 40, y: s.top + ((f.top - s.top) * step) / 40 };
          expect(carry(from, grab, at, host(FOLDER)).to).not.toBe(FOLDER);
        }
  });

  test("piena: resta ferma e lo dice", () => {
    expect(carry(0, { x: 0.5, y: 0.5 }, { x: f.left, y: f.top }, host(FOLDER, "full"))).toEqual({ to: 0, into: FOLDER, full: true });
  });

  test("oltre la cartella si torna a scambiare con gli altri", () => {
    expect(carry(0, { x: 0.5, y: 0.5 }, { x: SLOTS[2].left, y: SLOTS[2].top }, host(FOLDER))).toEqual({ to: 2, into: null, full: false });
  });

  test("chi non può entrare (una cartella) si scambia", () => {
    expect(carry(0, { x: 0.1, y: 0.1 }, { x: f.left, y: f.top }, () => "no")).toEqual({ to: FOLDER, into: null, full: false });
  });

  test("sul confine non lampeggia: uscire chiede un po' di più che entrare", () => {
    // il tasto 0 a metà strada tra la cartella e il tasto 2, preso da un punto che non tocca la cartella
    const middle = (f.left + SLOTS[2].left) / 2;
    const inside: Landing = { to: 0, into: FOLDER, full: false };
    const grab = { x: 0.96, y: 0.5 };
    expect(carry(0, grab, { x: middle + 1, y: f.top }, host(FOLDER), inside).into).toBe(FOLDER);
    expect(carry(0, grab, { x: middle + 1, y: f.top }, host(FOLDER)).into).toBe(null);
    expect(carry(0, grab, { x: middle + f.width * 0.1, y: f.top }, host(FOLDER), inside).into).toBe(null);
  });
});

describe("scambi e file", () => {
  test("lontano da tutti non si va da nessuna parte", () => {
    expect(carry(0, { x: 0.5, y: 0.5 }, { x: 600, y: 420 }, () => "no")).toEqual({ to: 0, into: null, full: false });
  });

  test("nello scambio si muovono solo quei due", () => {
    expect([0, 1, 2, 3].map((i) => position("swap", i, 0, 2))).toEqual([2, 1, 0, 3]);
    expect(offset("swap", SLOTS, 1, 0, 2)).toEqual([0, 0]);
    const [x] = offset("swap", SLOTS, 0, 0, 2);
    expect(x).toBeCloseTo(centre(SLOTS[2]).x - centre(SLOTS[0]).x);
  });

  test("nelle file gli altri scorrono", () => {
    expect([0, 1, 2, 3].map((i) => position("grid", i, 0, 2))).toEqual([2, 0, 1, 3]);
    expect([0, 1, 2, 3].map((i) => position("grid", i, 3, 1))).toEqual([0, 2, 3, 1]);
    const rows: Box[] = [0, 50, 100].map((top) => ({ left: 0, top, width: 200, height: 40 }));
    expect(offset("list", rows, 0, 0, 2)).toEqual([0, 100]);
    expect(offset("list", rows, 1, 0, 2)).toEqual([0, -50]);
  });
});
