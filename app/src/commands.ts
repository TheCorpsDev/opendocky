import { invoke } from "@tauri-apps/api/core";

import type { Command, Location, Target } from "./types";
import { t } from "./i18n";

export const send = (command: Command) => invoke<void>("command", { command });

/** Salva l'immagine nella cartella dei dati e la mette sul controllo. */
export async function putImage(at: Location, target: Target, file: File) {
  const name = await invoke<string>("import_image", new Uint8Array(await file.arrayBuffer()));
  await send({ type: "edit", at, target, change: { field: "image", value: name } });
}

const pictures = new Map<string, Promise<string>>();

/** Salva nella cartella dei dati un'immagine che viene con l'app e ne dà il nome (la stessa cosa una volta sola). */
export function pictureName(url: string): Promise<string> {
  let name = pictures.get(url);
  if (!name) {
    // dall'immagine già caricata nella pagina: la politica di sicurezza non lascia usare fetch
    name = new Promise<Blob>((done, fail) => {
      const image = new Image();
      image.onload = () => {
        const canvas = document.createElement("canvas");
        canvas.width = image.naturalWidth;
        canvas.height = image.naturalHeight;
        canvas.getContext("2d")?.drawImage(image, 0, 0);
        canvas.toBlob((blob) => (blob ? done(blob) : fail(new Error(t("unreadable picture")))), "image/png");
      };
      image.onerror = () => fail(new Error(t("picture not found")));
      image.src = url;
    })
      .then((blob) => blob.arrayBuffer())
      .then((bytes) => invoke<string>("import_image", new Uint8Array(bytes)));
    name.catch(() => pictures.delete(url));
    pictures.set(url, name);
  }
  return name;
}
