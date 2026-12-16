import { useCallback, useEffect, useState } from "react";
import { locale } from "./i18n";
import { invoke } from "@tauri-apps/api/core";

interface Found {
  current: string;
  available: string | null;
  installable: boolean;
}

export type Updates = ReturnType<typeof useUpdate>;

/** Controlla se c'è una versione nuova: da sé all'avvio e una volta al giorno (se l'utente lo
 *  lascia acceso), o quando lo chiede. Installa solo su richiesta. */
export function useUpdate(automatic: boolean) {
  const [found, setFound] = useState<Found | null>(null);
  const [busy, setBusy] = useState<"check" | "install" | null>(null);
  const [error, setError] = useState("");
  // l'ora dell'ultima risposta: senza, un controllo che trova le cose come prima pare non aver fatto niente
  const [checked, setChecked] = useState("");

  const check = useCallback((asked: boolean) => {
    setBusy("check");
    setError("");
    invoke<Found>("update_check")
      .then((answer) => {
        setFound(answer);
        setChecked(new Date().toLocaleTimeString(locale()));
      })
      // un controllo non chiesto che non riesce (PC senza rete) resta in silenzio
      .catch((problem) => asked && setError(String(problem)))
      .finally(() => setBusy(null));
  }, []);

  useEffect(() => {
    if (!automatic) return;
    check(false);
    const daily = setInterval(() => check(false), 24 * 60 * 60 * 1000);
    return () => clearInterval(daily);
  }, [automatic, check]);

  const install = useCallback(() => {
    setBusy("install");
    setError("");
    invoke("update_install")
      .catch((problem) => setError(String(problem)))
      .finally(() => setBusy(null));
  }, []);

  return { found, busy, error, checked, check, install };
}
