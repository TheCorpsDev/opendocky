import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";

import type { Action, AppRef, Change } from "../types";
import { Icon } from "./kit";
import { t } from "../i18n";

/** Prefisso con cui sono salvate le app scelte dall'elenco (vedi opendocky-apps). */
const PREFIX = "shell:AppsFolder\\";

interface Entry {
  id: string;
  name: string;
}

interface Props {
  path: string;
  name: string;
  onChange: (action: Action) => void;
  onAssign?: (action: Action, title: string, image: string) => void;
  /** Si può scegliere anche una cartella da aprire. */
  folders?: boolean;
}

export function AppChooser({ path, name, onChange, onAssign, folders }: Props) {
  const [choosing, setChoosing] = useState(false);

  /** Sul gesto principale l'app porta con sé icona e nome; poi si cambiano da "Aspetto". */
  const assign = async (path: string, name: string) => {
    const action: Action = { type: "open_app", path, name, show_running: true };
    if (!onAssign) return onChange(action);
    try {
      onAssign(action, name, await invoke<string>("app_image", { path }));
    } catch {
      onChange(action); // senza icona l'app si sceglie lo stesso
    }
  };

  const pick = (app: Entry) => {
    setChoosing(false);
    assign(PREFIX + app.id, app.name);
  };

  const file = async () => {
    const chosen = await open({ multiple: false, title: t("Choose a program or a file") });
    if (typeof chosen === "string") assign(chosen, fileName(chosen));
  };

  const folder = async () => {
    const chosen = await open({ directory: true, title: t("Choose a folder to open") });
    if (typeof chosen === "string") assign(chosen, chosen.split(/[\\/]/).filter(Boolean).pop() ?? chosen);
  };

  return (
    <>
      {path && (
        <div className="chosen app-card" title={path}>
          {hasIcon(path) ? <AppIcon path={path} name={name} /> : <span className="app-icon ph">{(name || path).slice(0, 1).toUpperCase()}</span>}
          <span className="name">{name || path}</span>
        </div>
      )}
      <div className="row">
        <button type="button" className="btn" onClick={() => setChoosing(true)}>
          <Icon name="app" />
          {path ? t("Change app") : t("Choose an app")}
        </button>
        <button type="button" className="btn" onClick={file}>
          <Icon name="file" />
          {t("Other file")}
        </button>
        {folders && (
          <button type="button" className="btn" onClick={folder}>
            <Icon name="folder" />
            {t("Folder")}
          </button>
        )}
      </div>
      {onAssign && <small className="muted">{t("The control takes the icon and name of the app. Change them whenever you like from “Appearance”.")}</small>}
      {choosing && <AppList onPick={pick} onClose={() => setChoosing(false)} />}
    </>
  );
}

const MAX_APPS = 8;

interface VolumeProps {
  apps: AppRef[];
  /** Se la manopola ha già un nome o un'immagine suoi: quelli non si toccano. */
  titled: boolean;
  pictured: boolean;
  edit: (change: Change) => void;
}

/** Le app di cui una manopola regola il volume, in ordine di precedenza. */
export function VolumeApps({ apps, titled, pictured, edit }: VolumeProps) {
  const [choosing, setChoosing] = useState(false);
  const save = (apps: AppRef[]) => edit({ field: "rotate", value: { type: "volume_app", apps } });

  const add = async (app: AppRef) => {
    const at = apps.findIndex((a) => (a.path ? a.path.toLowerCase() === app.path.toLowerCase() : a.name.toLowerCase() === app.name.toLowerCase()));
    if (apps[at]?.path) return; // c'è già
    // una scritta a mano lascia il posto alla stessa scelta dall'elenco
    const next = at < 0 ? [...apps, app] : apps.map((a, i) => (i === at ? app : a));
    // la prima app dà alla manopola quello che le manca; poi si cambia da "Aspetto"
    if (next[0] !== app || (titled && pictured)) return save(next);
    let image: string | null = null;
    if (!pictured) {
      try {
        image = await invoke<string>("app_image", { path: app.path });
      } catch {
        // senza icona l'app si sceglie lo stesso
      }
    }
    edit({ field: "app_volume", value: { apps: next, title: titled ? null : app.name, image } });
  };

  const file = async () => {
    const chosen = await open({ multiple: false, title: t("Choose a program"), filters: [{ name: t("Programs"), extensions: ["exe", "lnk"] }] });
    if (typeof chosen === "string") add({ name: fileName(chosen), path: chosen });
  };

  return (
    <>
      {apps.length > 0 && (
        <ul className="volume-apps">
          {apps.map((app, index) => (
            <li key={index} className="chosen" title={app.path || t("Typed by hand: recognised by the program name")}>
              {hasIcon(app.path) ? <AppIcon path={app.path} name={app.name} /> : <span className="app-icon ph">{app.name.slice(0, 1).toUpperCase()}</span>}
              <span className="name">{app.name}</span>
              <button type="button" className="remove" aria-label={t("Remove {0}", app.name)} title={t("Remove")} onClick={() => save(apps.filter((_, i) => i !== index))}>
                ×
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="row">
        <button type="button" className="btn" disabled={apps.length >= MAX_APPS} onClick={() => setChoosing(true)}>
          <Icon name="app" />
          {apps.length ? t("Add app") : t("Choose an app")}
        </button>
        <button type="button" className="btn" disabled={apps.length >= MAX_APPS} onClick={file}>
          <Icon name="file" />
          {t("Other file")}
        </button>
      </div>
      {choosing && (
        <AppList
          onPick={(app) => {
            setChoosing(false);
            add({ name: app.name, path: PREFIX + app.id });
          }}
          onClose={() => setChoosing(false)}
        />
      )}
    </>
  );
}

function fileName(path: string) {
  return (path.split(/[\\/]/).pop() ?? path).replace(/\.(exe|lnk)$/i, "");
}

/** Percorsi veri e app dell'elenco hanno un'icona; "calc.exe" scritto a mano no. */
function hasIcon(path: string) {
  return path.startsWith(PREFIX) || /^[a-z]:\\/i.test(path);
}

function AppList({ onPick, onClose }: { onPick: (app: Entry) => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const [apps, setApps] = useState<Entry[] | null>(null);
  const [error, setError] = useState("");
  const [search, setSearch] = useState("");

  useEffect(() => {
    dialog.current?.showModal();
    // autoFocus agirebbe a finestra ancora chiusa, e il cursore finirebbe su "Chiudi"
    field.current?.focus();
    invoke<Entry[]>("app_list").then(setApps, (e) => setError(String(e)));
  }, []);

  const found = apps?.filter((a) => a.name.toLowerCase().includes(search.trim().toLowerCase()));

  return (
    <dialog
      ref={dialog}
      className="apps"
      aria-label={t("Choose an app")}
      onClose={onClose}
      // Esc chiude l'elenco, non il pannello sotto
      onKeyDown={(e) => e.stopPropagation()}
      onClick={(e) => e.target === dialog.current && onClose()}
    >
      <header>
        <h3>{t("Choose an app")}</h3>
        <button type="button" className="btn ico" aria-label={t("Close")} title={t("Close")} onClick={onClose}>
          <Icon name="x" />
        </button>
      </header>
      <label className="searchbox">
        <Icon name="search" />
        <input
        ref={field}
        placeholder={t("Search for an app")}
        value={search}
        onChange={(e) => setSearch(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && found?.length) onPick(found[0]);
        }}
        />
      </label>
      {!found && <p className="muted">{error || t("Looking for the installed apps")}</p>}
      {found && !found.length && <p className="muted">{t("No app with this name. Try “Other file”.")}</p>}
      <ul>
        {found?.map((app) => (
          <li key={app.id}>
            <button type="button" onClick={() => onPick(app)}>
              <AppIcon path={PREFIX + app.id} name={app.name} />
              <span className="name">{app.name}</span>
            </button>
          </li>
        ))}
      </ul>
    </dialog>
  );
}

const icons = new Map<string, Promise<string>>();

/** L'icona si legge solo quando la riga arriva a vedersi: tutte insieme richiederebbero secondi. */
export function AppIcon({ path, name }: { path: string; name?: string }) {
  const image = useRef<HTMLElement>(null);
  const [source, setSource] = useState<string>();

  useEffect(() => {
    let active = true;
    setSource(undefined);
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return;
      observer.disconnect();
      let icon = icons.get(path);
      if (!icon) icons.set(path, (icon = invoke<string>("app_icon", { path })));
      icon.then(
        (uri) => active && setSource(uri),
        () => icons.delete(path),
      );
    });
    if (image.current) observer.observe(image.current);
    return () => {
      active = false;
      observer.disconnect();
    };
  }, [path]);

  // finché l'icona non c'è (o se Windows non ne ha una) resta un segno con l'iniziale: niente colonna vuota
  return source ? (
    <img ref={image as React.RefObject<HTMLImageElement>} className="app-icon" src={source} alt="" />
  ) : (
    <span ref={image as React.RefObject<HTMLSpanElement>} className="app-icon ph" aria-hidden="true">
      {(name ?? path.split(/[\\/]/).pop() ?? "").slice(0, 1).toUpperCase()}
    </span>
  );
}
