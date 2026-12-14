import type { PointerEvent } from "react";

/** Il dispositivo si inclina un poco seguendo il puntatore, come nel prototipo. Da mettere sul piano
 * che lo contiene; l'inclinazione va all'elemento `.tilt` al suo interno. */
export function useTilt() {
  const set = (floor: HTMLElement, x: number, y: number) => {
    const tilt = floor.querySelector<HTMLElement>(".tilt");
    tilt?.style.setProperty("--tx", `${x.toFixed(2)}deg`);
    tilt?.style.setProperty("--ty", `${y.toFixed(2)}deg`);
  };
  return {
    onPointerMove: (e: PointerEvent<HTMLElement>) => {
      // mentre si trascina qualcosa sta fermo: ghiere e spostamenti misurano da dove sono partiti
      if (e.buttons !== 0 || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
      const box = e.currentTarget.getBoundingClientRect();
      set(e.currentTarget, ((e.clientX - box.left) / box.width - 0.5) * 6, -((e.clientY - box.top) / box.height - 0.5) * 5);
    },
    onPointerLeave: (e: PointerEvent<HTMLElement>) => set(e.currentTarget, 0, 0),
  };
}
