import type { Location } from "./types";

/** La pagina in vista tra quelle delle miniature: della cartella aperta, o del profilo. */
export const sheetOf = (at: Location) => at.folder?.page ?? at.page;

/** Il nome di un posto: cambia a ogni cambio di profilo, pagina, cartella o pagina della cartella. */
export const placeOf = (at: Location) => `${at.profile}/${at.page}/${at.folder ? `${at.folder.id}/${at.folder.page}` : ""}`;
