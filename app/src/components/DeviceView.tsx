import { Segments } from "./Appearance";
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
import { t, type Msg } from "../i18n";

interface Props {
  /** Riapre la guida al primo avvio. */
  onTour: () => void;
  screen: Screen;
  status: Status;
  icons: Map<string, string>;
  /** Il disegno del dispositivo, solo da guardare. */
  preview: ReactNode;
  updates: UpdateState;
  /** L'argomento aperto. */
  at: string;
  onAt: (at: string) => void;
}

const GROUPS: [Msg, [string, Msg, string][]][] = [
  ["Screen", [["display", "Display", "monitor"], ["screensaver", "Screensaver", "moon"], ["appearance", "Appearance", "brush"]]],
  ["Application", [["language", "Language", "comment"], ["startup", "Startup", "rocket"], ["popup", "Volume popup", "speaker"], ["updates", "Updates", "refresh"]]],
  ["Data", [["backup", "Backup", "save"], ["info", "Information", "device"]]],
];

/** Sotto ogni titolo, a cosa serve la pagina. */
const LEDE: Record<string, Msg> = {
  display: "Display brightness and what happens when the PC locks.",
  screensaver: "What the displays show when you are not touching the device.",
  appearance: "The single wallpaper across the keys of the page (or folder) you have open in Configure.",
  language: "The language of the window and of the text OpenDocky writes on the keys.",
  startup: "How OpenDocky starts when you turn the computer on.",
  popup: "The little window that shows on the PC when you change the volume of an app.",
  updates: "The installed version and how the new ones arrive.",
  backup: "A file with your profiles, to keep safe or to move to another PC.",
  info: "The connected device and its controls.",
};

/** La vista «Dispositivo»: a sinistra il menu a gruppi, a destra un argomento alla volta. */
export function DeviceView({ screen, preview, updates, onTour, at, onAt }: Props) {
  const icons = useContext(Icons);
  const [error, setError] = useState("");
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [version, setVersion] = useState("");
  useEffect(() => {
    invoke<boolean>("autostart").then(setAutostart);
    getVersion().then(setVersion, () => {});
  }, []);
  const backup = useBackup();
  const title = t(GROUPS.flatMap(([, items]) => items).find(([id]) => id === at)![1]);

  return (
    <div className="device-view menu-view">
      <section className="card menu" aria-label={t("Device")}>
        <ul className="profile-list">
          {GROUPS.map(([group, items]) => [
            <li key={group} className="group">
              <h2>{t(group)}</h2>
            </li>,
            ...items.map(([id, label, icon]) => (
              <li key={id} className={at === id ? "on" : ""}>
                <button type="button" className="pick" onClick={() => onAt(id)}>
                  <span className="pi">
                    <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icons.get(icon) ?? "" }} />
                  </span>
                  <span className="text">
                    <span className="pn">{t(label)}</span>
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
            <Lede>{t(LEDE[at])}</Lede>
          </div>
          {error && (
            <button type="button" className="error" onClick={() => setError("")}>
              {error} ✕
            </button>
          )}
          {at === "appearance" && (
            <Group>
              <Row stack title={t("Single wallpaper")} desc={t("One picture split across the 6 keys: it replaces their colours, icons and titles stay on top.")}>
                <Wall inline at={screen.location} wall={screen.wall} onError={setError} />
              </Row>
            </Group>
          )}
          {at === "display" && (
            <>
              <Group>
                <Row title={t("Brightness")} desc={t("Applies to all 6 displays.")}>
                  <Brightness value={screen.brightness} label={false} />
                </Row>
                <SwitchRow
                  title={t("Turn the displays off when the PC is locked")}
                  desc={t("With the PC locked the keys go dark; when you unlock they come back as before.")}
                  checked={screen.sleep_when_locked}
                  onChange={(on) => send({ type: "set_sleep_when_locked", on })}
                />
              </Group>
              <ScreenOffImage chosen={screen.screen_off_image} onError={setError} />
            </>
          )}
          {at === "screensaver" && <ScreensaverSettings chosen={screen.screensaver} minutes={screen.screensaver_minutes} onError={setError} />}
          {at === "language" && (
            <Group>
              <Row title={t("Language")} desc={t("Changes the window, the text on the keys, the messages and the menu next to the clock. The names you gave to keys and profiles stay as they are.")}>
                <Segments
                  options={[["", t("Automatic")], ["it", "Italiano"], ["en", "English"]]}
                  value={screen.language}
                  onChange={(language) => send({ type: "set_language", language }).catch((e) => setError(String(e)))}
                />
              </Row>
            </Group>
          )}
          {at === "popup" && (
            <>
              <p className="demo-cap">{t("This is how it looks on the PC")}</p>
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
                  title={t("Show it over full-screen games and apps too")}
                  desc={t("Games in “exclusive” full screen cover it anyway.")}
                  checked={screen.popup_over_games}
                  onChange={(on) => send({ type: "set_popup_over_games", on })}
                />
                <Row
                  icon="speaker"
                  title={t("When it shows")}
                  desc={t("When you turn or press, on the device, a knob that controls an app. Switch it off knob by knob, in Configure. The master volume uses the Windows one.")}
                />
              </Group>
            </>
          )}
          {at === "startup" && (
            <Group>
              <SwitchRow
                title={t("Start with Windows")}
                desc={t("Starts by itself at power on, in the notification area.")}
                disabled={autostart === null}
                checked={autostart ?? false}
                onChange={(on) =>
                  invoke("set_autostart", { on })
                    .then(() => setAutostart(on))
                    .catch((problem) => setError(String(problem)))
                }
              />
              <Row icon="app" title={t("Closing the window")} desc={t("OpenDocky stays next to the clock. To quit completely, right-click its icon.")} />
            </Group>
          )}
          {at === "updates" && <UpdateCard updates={updates} automatic={screen.check_updates} version={version} />}
          {at === "backup" && (
            <>
              <Group>
                <Row title={t("Export all profiles")} desc={t("A file with keys, pages, folders and images. If there are passwords you can leave them out or put them in a protected file.")}>
                  <button type="button" className="btn" onClick={() => void backup.exportProfiles("", [])}>
                    <Icon name="download" />
                    {t("Export")}
                  </button>
                </Row>
                <Row title={t("Import from a file")} desc={t("First you see what is in the file and choose whether to merge or replace. A protected file can be imported even after reinstalling Windows or on another PC.")}>
                  <button type="button" className="btn" onClick={() => void backup.importProfiles()}>
                    <Icon name="upload" />
                    {t("Import")}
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
                <Row title={t("Model")}>
                  <span className="val">AKP03E rev. 2</span>
                </Row>
                <Row title="USB">
                  <span className="val mono">0300:3002</span>
                </Row>
                <Row title={t("Controls")}>
                  <span className="val">{t("6 LCD keys, 3 round buttons, 3 knobs")}</span>
                </Row>
                <Row title={t("OpenDocky version")}>
                  <span className="val mono">{version || updates.found?.current}</span>
                </Row>
                <Row title={t("First-run guide")} desc={t("A tour of the app, one part at a time.")}>
                  <button type="button" className="btn replay" onClick={onTour}>
                    <Icon name="refresh" />
                    {t("Replay the guide")}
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

/** La copia del Microsoft Store: le versioni nuove le installa lui. */
function StoreCard({ version }: { version: string }) {
  return (
    <div className="status-card ok" role="status">
      <span className="sc-ic">
        <Icon name="check" />
      </span>
      <div className="sc-tx">
        <b>{t("The Microsoft Store keeps it up to date")}</b>
        <small>{t("You have {0}. New versions arrive on their own; your profiles stay.", version)}</small>
      </div>
      <div className="sc-go">
        <button type="button" className="btn" onClick={() => void invoke("update_page")}>
          {t("Open the Store")}
        </button>
      </div>
    </div>
  );
}

/** Come stai: ultima versione, nuova versione da installare, oppure ancora niente di controllato. */
function UpdateCard({ updates, automatic, version }: { updates: UpdateState; automatic: boolean; version: string }) {
  const { store, found, busy, checked, check, install, error } = updates;
  const next = found?.available;
  const current = found?.current ?? version;
  const when = checked ? t(", checked at {0}", checked.slice(0, 5)) : "";
  if (store) return <StoreCard version={version} />;
  const checkNow = (
    <button type="button" className="btn" disabled={busy !== null} onClick={check}>
      <Icon name="refresh" />
      {busy === "check" ? t("Checking") : t("Check now")}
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
            <b>{t("Version {0} is out", next)}</b>
            <small>
              {found.installable
                ? t("You have {0}. “Install” downloads it, closes the app and restarts it updated; your profiles stay.", current)
                : t("You have {0}. This copy is not installed, so it cannot update itself.", current)}
            </small>
          </div>
          <div className="sc-go">
            {found.installable ? (
              <button type="button" className="btn primary" disabled={busy !== null} onClick={install}>
                <Icon name="download" />
                {busy === "install" ? t("Downloading") : t("Install {0}", next)}
              </button>
            ) : (
              <button type="button" className="btn primary" onClick={() => void invoke("update_page")}>
                <Icon name="download" />
                {t("Download {0}", next)}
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
            <b>{found ? t("You have the latest version") : t("I have not checked yet")}</b>
            <small>
              {found ? `${current}${when}` : t("You have {0}. The check reads a file on GitHub, without sending anything of yours.", current)}
            </small>
          </div>
          <div className="sc-go">{checkNow}</div>
        </div>
      )}
      {error && <p className="status-line">{error}</p>}
      <Group>
        <SwitchRow
          title={t("Check for new versions on its own")}
          desc={t("Every hour it reads a file on GitHub, without sending anything of yours, and a Windows notification tells you when there is one. It installs only when you say so.")}
          checked={automatic}
          onChange={(on) => send({ type: "set_check_updates", on })}
        />
      </Group>
    </>
  );
}
