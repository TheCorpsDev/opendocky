import { invoke } from "@tauri-apps/api/core";

import type { Command, Location, Target } from "./types";

export const send = (command: Command) => invoke<void>("command", { command });

/** Salva l'immagine nella cartella dei dati e la mette sul controllo. */
export async function putImage(at: Location, target: Target, file: File) {
  const name = await invoke<string>("import_image", new Uint8Array(await file.arrayBuffer()));
  await send({ type: "edit", at, target, change: { field: "image", value: name } });
}
