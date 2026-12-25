import { useCallback, useEffect, useState } from "react";
import { locale } from "./i18n";
import { invoke } from "@tauri-apps/api/core";

interface Found {
  current: string;
  available: string | null;
  installable: boolean;
}

export type Updates = ReturnType<typeof useUpdate>;

const HOUR = 60 * 60 * 1000;
/** Dopo un controllo non riuscito: appena acceso, il PC può non avere ancora la rete. */
const RETRY = 5 * 60 * 1000;
/** L'ultima versione di cui l'utente è già stato avvisato. */
const TOLD = "update-told";

/** Ripete il controllo finché non lo si ferma con la funzione restituita. `look` dice se è riuscito. */
export function keepChecking(look: () => Promise<boolean>) {
  let timer: ReturnType<typeof setTimeout>;
  let stopped = false;
  const round = async () => {
    const answered = await look();
    if (!stopped) timer = setTimeout(round, answered ? HOUR : RETRY);
  };
  void round();
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
}

/** Controlla se c'è una versione nuova: da sé all'avvio e una volta all'ora (se l'utente lo lascia
 *  acceso), o quando lo chiede. La annuncia una volta sola e installa solo su richiesta. */
export function useUpdate(automatic: boolean) {
  // la copia del Microsoft Store si aggiorna da lì: qui non si controlla niente. `null` finché non si sa
  const [store, setStore] = useState<boolean | null>(null);
  useEffect(() => {
    invoke<boolean>("update_from_store").then(setStore, () => setStore(false));
  }, []);
  const [found, setFound] = useState<Found | null>(null);
  const [busy, setBusy] = useState<"check" | "install" | null>(null);
  const [error, setError] = useState("");
  // l'ora dell'ultima risposta: senza, un controllo che trova le cose come prima pare non aver fatto niente
  const [checked, setChecked] = useState("");

  const look = useCallback(async () => {
    const answer = await invoke<Found>("update_check");
    setFound(answer);
    setChecked(new Date().toLocaleTimeString(locale()));
    return answer.available;
  }, []);

  const check = useCallback(() => {
    setBusy("check");
    setError("");
    look()
      // chi l'ha chiesto la sta già guardando: niente notifica
      .then((version) => version && localStorage.setItem(TOLD, version))
      .catch((problem) => setError(String(problem)))
      .finally(() => setBusy(null));
  }, [look]);

  useEffect(() => {
    if (!automatic || store !== false) return;
    // non chiesto: se non riesce resta in silenzio, e non tocca `busy`, che è dei pulsanti
    return keepChecking(async () => {
      try {
        const version = await look();
        if (version && localStorage.getItem(TOLD) !== version) {
          invoke("update_notify", { version }).then(
            () => localStorage.setItem(TOLD, version),
            // senza notifica resta il pulsante in alto nella finestra
            () => {},
          );
        }
        return true;
      } catch {
        return false;
      }
    });
  }, [automatic, look, store]);

  const install = useCallback(() => {
    setBusy("install");
    setError("");
    invoke("update_install")
      .catch((problem) => setError(String(problem)))
      .finally(() => setBusy(null));
  }, []);

  return { store, found, busy, error, checked, check, install };
}
