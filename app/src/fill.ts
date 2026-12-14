import type { CSSProperties } from "react";

/** La parte piena di un cursore: il motore web non la disegna da sé. */
export const fill = (value: number, min: number, max: number) => ({ "--fill": `${((value - min) / (max - min)) * 100}%` }) as CSSProperties;
