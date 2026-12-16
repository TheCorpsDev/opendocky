// Le due lingue dell'interfaccia. Il codice è scritto in inglese: la frase inglese è la chiave,
// `lang/it.ts` la traduce. Il compilatore rifiuta una chiave che non ha la sua traduzione.
import { it } from "./lang/it";

export type Msg = keyof typeof it;
export type Lang = "it" | "en";

let current: Lang = "it";

/** La lingua la decide il motore (impostazione, o quella di Windows): arriva con la schermata. */
export function setLang(lang: Lang) {
  current = lang;
  if (typeof document !== "undefined") document.documentElement.lang = lang;
}

export const lang = () => current;
export const locale = () => (current === "it" ? "it-IT" : "en-GB");

export function t(key: Msg, ...args: (string | number | null | undefined)[]): string {
  // «^…» distingue due frasi uguali in inglese e diverse in italiano: non si legge
  const text: string = current === "it" ? it[key] : key.split("^")[0];
  return args.length ? text.replace(/\{(\d)\}/g, (_, i) => String(args[Number(i)] ?? "")) : text;
}
