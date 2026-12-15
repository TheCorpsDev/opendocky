import { useContext, useEffect, useState, type ReactNode } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";

import { useBackup } from "../useBackup";
import type { Updates as UpdateState } from "../useUpdate";
import { send } from "../commands";
import type { Screen, Status } from "../types";
import { Brightness } from "./Brightness";
import { Icons } from "./drop";
import { Group, Icon, Lede, Row, SwitchRow } from "./kit";
import { ScreenOffImage } from "./ScreenOffImage";
import { ScreensaverSettings } from "./Screensaver";
import { Wall } from "./Wall";

interface Props {
  /** Riapre la guida al primo avvio. */
  onTour: () => void;
  screen: Screen;
  status: Status;
  icons: Map<string, string>;
  /** Il disegno del dispositivo, solo da guardare. */
  preview: ReactNode;
  updates: UpdateState;
}

const GROUPS: [string, [string, string, string][]][] = [
  ["Schermo", [["aspetto", "Aspetto", "brush"], ["display", "Display", "monitor"], ["salva", "Salvaschermo", "moon"], ["popup", "Popup del volume", "speaker"]]],
  ["Applicazione", [["avvio", "Avvio", "rocket"], ["aggiorna", "Aggiornamenti", "refresh"]]],
  ["Dati", [["copie", "Backup", "save"], ["info", "Informazioni", "device"]]],
];

/** Sotto ogni titolo, a cosa serve la pagina. */
const LEDE: Record<string, string> = {
  aspetto: "Lo sfondo unico dei tasti della pagina (o della cartella) che hai aperto in Configura.",
  display: "Luminosità dei display e cosa succede quando il PC si blocca.",
  salva: "Cosa mostrano i display quando non tocchi il dispositivo.",
  popup: "La finestrella che compare sul PC quando regoli il volume di un'app.",
  avvio: "Come parte OpenDocky quando accendi il computer.",
  aggiorna: "La versione installata e come arrivano quelle nuove.",
  copie: "Un file con i tuoi profili, da tenere al sicuro o da portare su un altro PC.",
  info: "Il dispositivo collegato e i suoi controlli.",
};

/** La vista «Dispositivo»: a sinistra il menu a gruppi, a destra un argomento alla volta. */
export function DeviceView({ screen, preview, updates, onTour }: Props) {
  const icons = useContext(Icons);
  const [at, setAt] = useState("aspetto");
  const [error, setError] = useState("");
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [version, setVersion] = useState("");
  useEffect(() => {
    invoke<boolean>("autostart").then(setAutostart);
    getVersion().then(setVersion, () => {});
  }, []);
  const backup = useBackup();
  const title = GROUPS.flatMap(([, items]) => items).find(([id]) => id === at)![1];

  return (
    <div className="device-view menu-view">
      <section className="card menu" aria-label="Dispositivo">
        <ul className="profile-list">
          {GROUPS.map(([group, items]) => [
            <li key={group} className="group">
              <h2>{group}</h2>
            </li>,
            ...items.map(([id, label, icon]) => (
              <li key={id} className={at === id ? "on" : ""}>
                <button type="button" className="pick" onClick={() => setAt(id)}>
                  <span className="pi">
                    <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icons.get(icon) ?? "" }} />
                  </span>
                  <span className="text">
                    <span className="pn">{label}</span>
                  </span>
                </button>
              </li>
            )),
          ])}
        </ul>
      </section>

      <section className="card" aria-label={title}>
        <div className={`page ${at}`} key={at}>
          <div className="ph">
            <h1>{title}</h1>
            <Lede>{LEDE[at]}</Lede>
          </div>
          {error && (
            <button type="button" className="error" onClick={() => setError("")}>
              {error} ✕
            </button>
          )}
          {at === "aspetto" && (
            <Group>
              <Row stack title="Sfondo unico" desc="Un'immagine sola, divisa sui 6 tasti: prende il posto dei colori, icone e titoli restano sopra.">
                <Wall inline at={screen.location} wall={screen.wall} onError={setError} />
              </Row>
            </Group>
          )}
          {at === "display" && (
            <>
              <Group>
                <Row title="Luminosità" desc="Vale per tutti e 6 i display.">
                  <Brightness value={screen.brightness} label={false} />
                </Row>
                <SwitchRow
                  title="Spegni i display quando il PC è bloccato"
                  desc="A PC bloccato i tasti si spengono; allo sblocco tornano come prima."
                  checked={screen.sleep_when_locked}
                  onChange={(on) => send({ type: "set_sleep_when_locked", on })}
                />
              </Group>
              <ScreenOffImage chosen={screen.screen_off_image} onError={setError} />
            </>
          )}
          {at === "salva" && <ScreensaverSettings chosen={screen.screensaver} minutes={screen.screensaver_minutes} onError={setError} />}
          {at === "popup" && (
            <>
              <p className="demo-cap">Così appare sul PC</p>
              <div className="popup-demo" aria-hidden="true">
                <span className="pd-ic">
                  <Icon name="speaker" />
                </span>
                <b>Spotify</b>
                <i className="pd-bar">
                  <i style={{ width: "62%" }} />
                </i>
                <output>62</output>
              </div>
              <Group>
                <SwitchRow
                  title="Mostralo anche con giochi e app a schermo intero"
                  desc="I giochi in schermo intero «esclusivo» lo coprono comunque."
                  checked={screen.popup_over_games}
                  onChange={(on) => send({ type: "set_popup_over_games", on })}
                />
                <Row
                  icon="speaker"
                  title="Quando compare"
                  desc="Girando o premendo sul dispositivo una manopola che regola un'app. Si spegne manopola per manopola, in Configura. Il volume generale usa quello di Windows."
                />
              </Group>
            </>
          )}
          {at === "avvio" && (
            <Group>
              <SwitchRow
                title="Avvia con Windows"
                desc="Parte da sola all'accensione, ridotta nell'area di notifica."
                disabled={autostart === null}
                checked={autostart ?? false}
                onChange={(on) =>
                  invoke("set_autostart", { on })
                    .then(() => setAutostart(on))
                    .catch((problem) => setError(String(problem)))
                }
              />
              <Row icon="app" title="Chiudendo la finestra" desc="OpenDocky resta vicino all'orologio. Per uscire del tutto, tasto destro sulla sua icona." />
            </Group>
          )}
          {at === "aggiorna" && <UpdateCard updates={updates} automatic={screen.check_updates} version={version} />}
          {at === "copie" && (
            <>
              <Group>
                <Row title="Esporta tutti i profili" desc="Un file con tasti, pagine, cartelle e immagini. Se ci sono password puoi toglierle o portarle in un file protetto.">
                  <button type="button" className="btn" onClick={() => void backup.exportProfiles("", [])}>
                    <Icon name="download" />
                    Esporta
                  </button>
                </Row>
                <Row title="Importa da un file" desc="Prima vedi cosa c'è nel file e scegli se unire o sostituire. Un file protetto si importa anche dopo aver reinstallato Windows o su un altro PC.">
                  <button type="button" className="btn" onClick={() => void backup.importProfiles()}>
                    <Icon name="upload" />
                    Importa
                  </button>
                </Row>
              </Group>
              {backup.message && (
                <p className="status-line" role="status">
                  <Icon name="info" />
                  {backup.message}
                </p>
              )}
              {backup.dialog}
            </>
          )}
          {at === "info" && (
            <>
              <div className="device-still" ref={(node) => node?.setAttribute("inert", "")}>
                {preview}
              </div>
              <Group>
                <Row title="Modello">
                  <span className="val">AKP03E rev. 2</span>
                </Row>
                <Row title="USB">
                  <span className="val mono">0300:3002</span>
                </Row>
                <Row title="Controlli">
                  <span className="val">6 tasti LCD, 3 tasti tondi, 3 manopole</span>
                </Row>
                <Row title="Versione di OpenDocky">
                  <span className="val mono">{version || updates.found?.current}</span>
                </Row>
                <Row title="Guida al primo avvio" desc="Un giro dell'app, un pezzo alla volta.">
                  <button type="button" className="btn" onClick={onTour}>
                    Rivedi la guida
                  </button>
                </Row>
              </Group>
            </>
          )}
        </div>
      </section>
    </div>
  );
}

/** Come stai: ultima versione, nuova versione da installare, oppure ancora niente di controllato. */
function UpdateCard({ updates, automatic, version }: { updates: UpdateState; automatic: boolean; version: string }) {
  const { found, busy, checked, check, install, error } = updates;
  const next = found?.available;
  const current = found?.current ?? version;
  const when = checked ? `, controllata alle ${checked.slice(0, 5)}` : "";
  const checkNow = (
    <button type="button" className="btn" disabled={busy !== null} onClick={() => check(true)}>
      <Icon name="refresh" />
      {busy === "check" ? "Controllo" : "Controlla ora"}
    </button>
  );
  return (
    <>
      {next ? (
        <div className="status-card new" role="status">
          <span className="sc-ic">
            <Icon name="download" />
          </span>
          <div className="sc-tx">
            <b>C'è la versione {next}</b>
            <small>
              {found.installable
                ? `Tu hai la ${current}. «Installa» la scarica, chiude l'app e la riavvia aggiornata; i profili restano.`
                : `Tu hai la ${current}. Questa copia non è installata, quindi non si aggiorna da sé.`}
            </small>
          </div>
          <div className="sc-go">
            {found.installable ? (
              <button type="button" className="btn primary" disabled={busy !== null} onClick={install}>
                <Icon name="download" />
                {busy === "install" ? "Scarico" : `Installa la ${next}`}
              </button>
            ) : (
              <button type="button" className="btn primary" onClick={() => void invoke("update_page")}>
                <Icon name="download" />
                Scarica la {next}
              </button>
            )}
            {checkNow}
          </div>
        </div>
      ) : (
        <div className="status-card ok" role="status">
          <span className="sc-ic">
            <Icon name={found ? "check" : "info"} />
          </span>
          <div className="sc-tx">
            <b>{found ? "Hai l'ultima versione" : "Non ho ancora controllato"}</b>
            <small>
              {found ? `${current}${when}` : `Hai la ${current}. Il controllo legge un file su GitHub, senza inviare niente di tuo.`}
            </small>
          </div>
          <div className="sc-go">{checkNow}</div>
        </div>
      )}
      {error && <p className="status-line">{error}</p>}
      <Group>
        <SwitchRow
          title="Controlla da solo se c'è una versione nuova"
          desc="Legge un file su GitHub, senza inviare niente di tuo. Si installa solo quando lo dici tu."
          checked={automatic}
          onChange={(on) => send({ type: "set_check_updates", on })}
        />
      </Group>
    </>
  );
}
