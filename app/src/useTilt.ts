import type { PointerEvent } from "react";

import { calm } from "./motion";

/** Il dispositivo si inclina un poco seguendo il puntatore, come nel prototipo. Da mettere sul piano
 * che lo contiene; l'inclinazione va all'elemento `.tilt` al suo interno. */
export function useTilt() {
  // direttamente sull'elemento: una variabile CSS passerebbe a tutto il dispositivo, da ricalcolare a ogni movimento
  const set = (floor: HTMLElement, x: number, y: number) => {
    const tilt = floor.querySelector<HTMLElement>(":scope > .tilt");
    if (tilt) tilt.style.transform = `rotateX(${y.toFixed(2)}deg) rotateY(${x.toFixed(2)}deg)`;
  };
  return {
    onPointerMove: (e: PointerEvent<HTMLElement>) => {
      // mentre si trascina qualcosa sta fermo: ghiere e spostamenti misurano da dove sono partiti
      if (e.buttons !== 0 || calm()) return;
      const box = e.currentTarget.getBoundingClientRect();
      set(e.currentTarget, ((e.clientX - box.left) / box.width - 0.5) * 6, -((e.clientY - box.top) / box.height - 0.5) * 5);
    },
    onPointerLeave: (e: PointerEvent<HTMLElement>) => set(e.currentTarget, 0, 0),
  };
}
