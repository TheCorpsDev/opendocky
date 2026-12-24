import { Component } from "react";

import { calm } from "../motion";

/* Aprendo la colonna delle azioni o il menu di un tasto, il dispositivo si sposta e cambia grandezza.
 * Ridisporlo a ogni fotogramma vuol dire ridisegnarlo ogni volta: qui la disposizione cambia una
 * volta sola, e quello che è già disegnato scivola dal posto di prima al nuovo. */

const EASE = "cubic-bezier(0.2, 0.8, 0.2, 1)";
const SIDE_MS = 280;
/** Come `menu-in` in `layout.css`: il menu entra mentre il dispositivo gli fa posto. Parte più
 * dolce: il dispositivo fa tanta strada, e di colpo sembrerebbe uno scatto. */
const MENU: KeyframeAnimationOptions = { duration: 260, easing: "cubic-bezier(0.32, 0.72, 0, 1)" };

interface Props {
  /** La colonna delle azioni è aperta. */
  side: boolean;
  /** C'è il menu di un controllo. */
  menu: boolean;
}

interface Place {
  x: number;
  y: number;
  width: number;
}

/** Quello che si sposta; solo il dispositivo cambia anche grandezza. */
const DEVICE = "main .tilt";
const MOVING = [DEVICE, "main .pages", "main .path > .edit"];

const find = (selector: string) => document.querySelector<HTMLElement>(selector);

/** Il centro e la larghezza con cui si vede adesso, anche a metà di un'altra animazione. */
function seen(node: HTMLElement | null): Place | null {
  const parent = node?.parentElement;
  if (!node || !parent || !node.offsetWidth) return null;
  const box = parent.getBoundingClientRect();
  const [left, top] = node.offsetParent === parent ? [0, 0] : [parent.offsetLeft, parent.offsetTop];
  const { translate, scale } = getComputedStyle(node);
  const [x, y] = translate === "none" ? [0, 0] : translate.split(" ").map(parseFloat);
  return {
    x: box.left + node.offsetLeft - left + node.offsetWidth / 2 + x,
    y: box.top + node.offsetTop - top + node.offsetHeight / 2 + (y || 0),
    width: node.offsetWidth * (scale === "none" ? 1 : parseFloat(scale)),
  };
}

export class Glide extends Component<Props> {
  render() {
    return null;
  }

  getSnapshotBeforeUpdate({ side, menu }: Props) {
    if ((side === this.props.side && menu === this.props.menu) || calm()) return null;
    return { places: MOVING.map((selector) => seen(find(selector))), aside: find(".app > aside")?.getBoundingClientRect().left };
  }

  componentDidUpdate({ side }: Props, _: unknown, before: ReturnType<Glide["getSnapshotBeforeUpdate"]>) {
    if (!before) return;
    const moved = side !== this.props.side;
    const timing = moved ? { duration: SIDE_MS, easing: EASE } : MENU;
    for (const [i, selector] of MOVING.entries()) {
      const node = find(selector);
      const old = before.places[i];
      node?.getAnimations().forEach((a) => a.id === "glide" && a.cancel());
      const now = seen(node);
      if (!node || !old || !now) continue;
      const [x, y, scale] = [old.x - now.x, old.y - now.y, selector === DEVICE ? old.width / now.width : 1];
      if (Math.abs(x) < 0.5 && Math.abs(y) < 0.5 && Math.abs(scale - 1) < 0.002) continue;
      node.animate([{ translate: `${x}px ${y}px`, scale }, { translate: "0px 0px", scale: 1 }], { ...timing, id: "glide" });
    }
    const aside = find(".app > aside");
    const app = aside?.parentElement;
    if (!moved || !app || before.aside === undefined) return;
    aside.getAnimations().forEach((a) => a.id === "glide" && a.cancel());
    const x = before.aside - aside.getBoundingClientRect().left;
    // chiudendo si vede finché non è uscita; aprendo, la scheda centrale sembra accorciarsi con lei
    app.dataset.glide = this.props.side ? "in" : "out";
    const slide = aside.animate([{ translate: `${x}px 0px`, visibility: "visible" }, { translate: "0px 0px", visibility: "visible" }], { duration: SIDE_MS, easing: EASE, id: "glide" });
    slide.onfinish = () => delete app.dataset.glide;
  }
}
