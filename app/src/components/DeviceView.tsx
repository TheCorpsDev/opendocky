import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";

import { useBackup } from "../useBackup";
import type { Updates as UpdateState } from "../useUpdate";
import { send } from "../commands";
import type { Screen, Status } from "../types";
import { Brightness } from "./Brightness";
import { OrbitalSettings } from "./OrbitalSettings";
import { ProfileIcon } from "./ProfileIcon";
import { ScreenOffImage } from "./ScreenOffImage";
import { ScreensaverSettings } from "./Screensaver";
import { Updates } from "./Updates";

interface Props {
  screen: Screen;
  status: Status;
  icons: Map<string, string>;
  /** Il disegno del dispositivo, solo da guardare. */
  preview: ReactNode;
  updates: UpdateState;
}

/** La vista «Dispositivo»: cos'è collegato e le impostazioni che non stanno su un controllo. */
export function DeviceView({ screen, status, icons, preview, updates }: Props) {
  const [error, setError] = useState("");
  const [autostart, setAutostart] = useState<boolean | null>(null);
  useEffect(() => {
    invoke<boolean>("autostart").then(setAutostart);
  }, []);
  const withApp = screen.profiles.filter((p) => p.app);
  const backup = useBackup();
  const system = screen.profiles.find((p) => p.id === screen.default_profile)?.name;

  return (
    <div className="device-view">
      <section className="card" aria-label="Dispositivo">
        <div>
          <h1>AKP03E</h1>
          <p className="note">{status.message}</p>
        </div>
        <div className="device-still" ref={(node) => node?.setAttribute("inert", "")}>
          {preview}
        </div>
        <p className="note still-note">I display come li lascia «Spegni i display»</p>
        <h2>Informazioni</h2>
        <dl>
          <dt>Modello</dt>
          <dd>AKP03E rev. 2</dd>
          <dt>USB</dt>
          <dd>0300:3002</dd>
          <dt>Controlli</dt>
          <dd>6 tasti LCD, 3 tasti tondi, 3 manopole</dd>
        </dl>
      </section>

      <section className="card" aria-label="Impostazioni">
        <h2>Display</h2>
        <Brightness value={screen.brightness} />
        <label className="check">
          <input type="checkbox" checked={screen.sleep_when_locked} onChange={(e) => send({ type: "set_sleep_when_locked", on: e.target.checked })} />
          Spegni i display quando il PC è bloccato
        </label>
        <ScreenOffImage chosen={screen.screen_off_image} onError={setError} />
        <ScreensaverSettings chosen={screen.screensaver} minutes={screen.screensaver_minutes} onError={setError} />

        <h2>Orbital</h2>
        <OrbitalSettings url={screen.orbital_url} connected={screen.orbital_connected} />

        <h2>Popup del volume</h2>
        <label className="check">
          <input type="checkbox" checked={screen.popup_over_games} onChange={(e) => send({ type: "set_popup_over_games", on: e.target.checked })} />
          Mostralo anche con giochi e app a schermo intero
        </label>
        <p className="note">Compare girando o premendo sul dispositivo una manopola che regola un'app; si spegne manopola per manopola, in Configura. Il volume generale usa quello di Windows. I giochi in schermo intero «esclusivo» lo coprono comunque.</p>

        <h2>Cambio profilo automatico</h2>
        <p className="note">
          {withApp.length > 0
            ? `Quando una di queste app passa in primo piano il profilo cambia da solo; riducendola o chiudendola torna «${system}».`
            : "Nessun profilo ha un'app. Si sceglie in Configura, nel pannello «Profilo»."}
        </p>
        <ul className="rules">
          {withApp.map((p) => (
            <li key={p.id}>
              <ProfileIcon profile={p} system={false} icons={icons} />
              <span>
                <b>{p.name}</b>
                <small>{p.app_name ?? p.app}</small>
              </span>
              <label className="check">
                <input type="checkbox" aria-label={`Cambio automatico per ${p.name}`} checked={p.auto} onChange={(e) => send({ type: "set_profile_auto", profile: p.id, on: e.target.checked })} />
              </label>
            </li>
          ))}
        </ul>

        <h2>Applicazione</h2>
        {error && (
          <button type="button" className="error" onClick={() => setError("")}>
            {error} ✕
          </button>
        )}
        <label className="check">
          <input
            type="checkbox"
            disabled={autostart === null}
            checked={autostart ?? false}
            onChange={(e) => {
              const on = e.target.checked;
              invoke("set_autostart", { on })
                .then(() => setAutostart(on))
                .catch((problem) => setError(String(problem)));
            }}
          />
          Avvia con Windows, ridotta nell'area di notifica
        </label>
        <p className="note">Chiudendo la finestra OpenDocky resta vicino all'orologio; per uscire del tutto, tasto destro sulla sua icona.</p>

        <Updates automatic={screen.check_updates} updates={updates} />

        <h2>Copie dei profili</h2>
        <div className="row">
          <button type="button" className="btn" onClick={() => void backup.exportProfiles("", [])}>
            Esporta tutti
          </button>
          <button type="button" className="btn" onClick={() => void backup.importProfiles()}>
            Importa
          </button>
        </div>
        <p className="note" role="status">
          {backup.message || "Un file con tasti, pagine, cartelle e immagini. Se ci sono password puoi toglierle o portarle in un file protetto, che si importa anche dopo aver reinstallato Windows o su un altro PC. Importando vedi prima cosa c'è nel file e scegli se unire o sostituire."}
        </p>
        {backup.dialog}
      </section>
    </div>
  );
}
