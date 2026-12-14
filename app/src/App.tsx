import { invoke } from "@tauri-apps/api/core";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { putImage, send } from "./commands";
import { Brightness } from "./components/Brightness";
import { Device } from "./components/Device";
import { DeviceView } from "./components/DeviceView";
import { PluginsView } from "./components/PluginsView";
import { Editor, type Tab } from "./components/Editor";
import { canPut, Library, natural, type Slot } from "./components/Library";
import { Palette, type PaletteItem } from "./components/Palette";
import { Profiles } from "./components/Profiles";
import { Osd } from "./components/Osd";
import { useUpdate } from "./useUpdate";
import { ProfilePanel } from "./components/ProfilePanel";
import { Wall } from "./components/Wall";
import type { Change, Command, Gesture, Screen, Target } from "./types";
import { entryOf, entryValue, fresh, SCROLL, type Entry, catalogue } from "./actions";
import { useDrag } from "./useDrag";
import { useTilt } from "./useTilt";
import { useEngine } from "./useEngine";

export function App() {
  const { screen, status, log, motion, level, dials, turnDial } = useEngine();
  const [selected, setSelected] = useState<Target | null>(null);
  const [tab, setTab] = useState<Tab>("actions");
  const [icons, setIcons] = useState<[string, string][]>([]);
  const [profileOpen, setProfileOpen] = useState(false);
  const [side, setSide] = useState<"props" | "library">("props");
  const [error, setError] = useState("");
  // la scelta segue il controllo spostato, ma solo insieme alla schermata nuova: prima la cornice
  // tornerebbe per un attimo al posto di partenza
  const swapped = useRef<[Target, Target] | null>(null);
  useLayoutEffect(() => {
    if (!swapped.current) return;
    const [a, b] = swapped.current;
    swapped.current = null;
    const is = (x: Target | null, y: Target) => x?.kind === y.kind && x.index === y.index;
    setSelected((s) => (is(s, a) ? b : is(s, b) ? a : s));
  }, [screen]);
  const tilt = useTilt();
  const [view, setView] = useState<"configure" | "device" | "plugins">("configure");
  const updates = useUpdate(screen?.check_updates ?? false);
  const [searching, setSearching] = useState(false);
  const pageDrag = useDrag({
    mode: "grid",
    version: screen,
    disabled: !screen,
    onDrop: (from, to) => screen && send({ type: "move_page", profile: screen.profile, from, to }),
  });
  const profileDrag = useDrag({
    mode: "list",
    version: screen,
    onDrop: (from, to) => screen && send({ type: "move_profile", profile: screen.profiles[from].id, to }),
  });

  useEffect(() => {
    invoke<[string, string][]>("icon_list").then(setIcons);
  }, []);

  const logEnd = useRef<HTMLLIElement>(null);
  // le graffe servono: nei Chromium recenti scrollIntoView restituisce una Promise, che React
  // scambierebbe per la funzione di pulizia dell'effetto.
  useEffect(() => {
    logEnd.current?.scrollIntoView({ block: "nearest" });
  }, [log, view]);

  useEffect(() => {
    const shortcut = (e: KeyboardEvent) => {
      // se è aperto un elenco o un riquadro, Esc chiude quello e basta
      if (e.key === "Escape" && !document.querySelector("select:open, :popover-open, dialog[open]")) {
        setSelected(null);
        setProfileOpen(false);
      }
      // nei campi di testo Ctrl+Z annulla quello che si sta scrivendo
      const typing = e.target instanceof HTMLTextAreaElement || (e.target instanceof HTMLInputElement && ["text", "password", "search"].includes(e.target.type));
      const key = e.key.toLowerCase();
      // la ricerca si apre da ovunque, anche scrivendo
      if (e.ctrlKey && key === "k") {
        e.preventDefault();
        setSearching(true);
      }
      if (!e.ctrlKey || typing) return;
      if (key === "z" || key === "y") {
        e.preventDefault();
        send({ type: key === "y" || e.shiftKey ? "redo" : "undo" });
      }
    };
    window.addEventListener("keydown", shortcut);
    return () => window.removeEventListener("keydown", shortcut);
  }, []);

  // il menu del tasto destro è quello del browser: qui serve solo nei campi di testo
  useEffect(() => {
    const menu = (e: MouseEvent) => {
      if (!(e.target instanceof HTMLTextAreaElement || (e.target instanceof HTMLInputElement && e.target.type === "text"))) e.preventDefault();
    };
    window.addEventListener("contextmenu", menu);
    return () => window.removeEventListener("contextmenu", menu);
  }, []);

  const profile = screen?.profiles.find((p) => p.id === screen.profile);
  const go = (page: number, folders: string[], id = screen?.profile ?? "") => send({ type: "goto", profile: id, page, folders });
  const at = screen?.location;

  /** Un'azione del catalogo messa su un controllo, toccandola o trascinandola. */
  const put = (entry: Entry, target: Target, slot: Slot) => {
    const gesture: Gesture = slot === "rotate" ? "tap" : slot;
    if (!screen) return;
    const run = (command: Command) => send(command).catch((e) => setError(String(e)));
    // Un tasto senza un aspetto suo prende icona e colore della scheda; se ha ancora quelli di
    // un'azione messa prima, li cambia. Nome, immagine e icone scelte a mano restano. Le manopole
    // no: la loro icona segue già quello che regolano.
    const key = target.kind === "key" ? screen.keys[target.index] : undefined;
    const button = target.kind === "button" ? screen.buttons[target.index] : undefined;
    const now = key ?? button;
    const icon = key ? key.icon : button?.icon_name;
    const color = key ? key.color : button?.color_name;
    const earlier = now && entryOf(now.press);
    const untouched = !!now && !now.title && !icon && !color;
    const automatic = !!earlier && icon === earlier.icon && (!color || color === earlier.color);
    const plain = slot === "tap" && !(key ? key.has_image : button?.image) && (untouched || automatic);
    const edit = (change: Change) => run({ type: "edit", at: screen.location, target, change });
    setSelected(target);
    setProfileOpen(false);
    // quello che va completato (quale app, quale indirizzo…) si apre nelle proprietà
    let more = false;
    if (slot === "rotate") {
      if (!entry.rotate) return;
      edit({ field: "rotate", value: entry.rotate === "volume_app" ? { type: "volume_app", apps: [] } : entry.rotate === "actions" ? SCROLL : { type: entry.rotate } });
      more = entry.rotate === "volume_app";
    } else if (entry.type === "open_folder") {
      run({ type: "new_folder", at: screen.location, target, trigger: gesture });
    } else if (entry.type) {
      const action = entry.key ? { type: "media" as const, key: entry.key } : fresh(entryValue(entry), screen);
      edit(plain ? { field: "dressed", value: { trigger: gesture, action, icon: entry.icon, color: entry.color } } : { field: "action", value: { trigger: gesture, action } });
      more = ["open_app", "open_url", "hotkey", "text", "password", "play_sound", "page_goto", "switch_profile", "toggle", "flow"].includes(entry.type) || entry.op === "move";
    }
    if (more) {
      setSide("props");
      setTab("actions");
    }
  };

  const commands = (): PaletteItem[] => {
    if (!screen) return [];
    const configure = (then: () => void) => () => {
      setView("configure");
      then();
    };
    const profiles = screen.profiles.map((p) => ({
      label: `Profilo: ${p.name}`,
      hint: p.app ? (p.app_name ?? p.app) : "manuale",
      icon: p.icon ?? (p.id === screen.default_profile ? "monitor" : "grid"),
      run: configure(() => go(0, [], p.id)),
    }));
    const pages = Array.from({ length: screen.pages }, (_, i) => ({
      label: `Vai alla pagina ${i + 1}`,
      hint: "di questo profilo",
      icon: "grid",
      run: configure(() => go(i, [])),
    }));
    const own: PaletteItem[] = [
      { label: "Aggiungi pagina", hint: "comando", icon: "grid", run: configure(() => send({ type: "add_page", profile: screen.profile })) },
      { label: "Apri le azioni", hint: "comando", icon: "grid", words: "catalogo libreria", run: configure(() => setSide("library")) },
      { label: "Vista Configura", hint: "vista", icon: "grid", run: () => setView("configure") },
      { label: "Vista Dispositivo", hint: "vista", icon: "monitor", words: "luminosità avvio impostazioni aggiornamenti versione", run: () => setView("device") },
      { label: "Vista Plugin", hint: "vista", icon: "plug", words: "spotify discord orbital claude integrazioni", run: () => setView("plugins") },
      { label: "Annulla", hint: "Ctrl+Z", icon: "back", run: () => send({ type: "undo" }) },
      { label: "Ripristina", hint: "Ctrl+Y", icon: "back", run: () => send({ type: "redo" }) },
    ];
    const actions = catalogue(screen.plugins_off).flatMap((g) =>
      g.entries
        .filter((e) => !e.soon && (e.type || e.rotate))
        .map((e) => {
          const slot = selected && natural(e, selected);
          const fits = !!selected && !!slot && canPut(e, selected, slot);
          return {
            label: `Metti ${e.name ?? e.label}`,
            // il gruppo distingue le voci con lo stesso nome (finestra dell'app o in primo piano)
            hint: g.group,
            icon: e.icon,
            words: e.desc ?? "",
            unfit: !!selected && !fits,
            run: configure(() => (fits && selected && slot ? put(e, selected, slot) : setSide("library"))),
          };
        }),
    ).filter((c) => !c.unfit);
    return [...profiles, ...own, ...pages, ...actions];
  };

  return (
    <div className={`app view-${view}`}>
      <header>
        <div className="brand">
          <svg viewBox="0 0 32 32" aria-hidden="true">
            <circle cx="16" cy="16" r="13" fill="none" stroke="#ff9f38" strokeWidth="2.4" strokeDasharray="62 20" strokeLinecap="round" transform="rotate(130 16 16)" />
            <circle cx="16" cy="16" r="6.5" fill="#e9ebf1" />
          </svg>
          OpenDocky
        </div>
        <div className={`status${status.connected ? " ok" : ""}`} role="status">
          <i />
          {status.message}
        </div>
        {updates.found?.available && (
          <button type="button" className="btn primary" onClick={() => setView("device")}>
            C'è la versione {updates.found.available}
          </button>
        )}
        <span className="spacer" />
        <button type="button" className="btn search" onClick={() => setSearching(true)}>
          Cerca <kbd>Ctrl K</kbd>
        </button>
        {screen && <Brightness value={screen.brightness} />}
        <button type="button" className="btn" disabled={!screen?.can_undo} title="Ctrl+Z" onClick={() => send({ type: "undo" })}>
          ↶ Annulla
        </button>
        <button type="button" className="btn" disabled={!screen?.can_redo} title="Ctrl+Y" onClick={() => send({ type: "redo" })}>
          ↷ Ripristina
        </button>
      </header>

      <div className="rail" role="navigation" aria-label="Sezioni">
        <button type="button" aria-label="Configura" title="Configura" aria-current={view === "configure" ? "page" : undefined} onClick={() => setView("configure")}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z" />
          </svg>
        </button>
        <button type="button" aria-label="Plugin" title="Plugin" aria-current={view === "plugins" ? "page" : undefined} onClick={() => setView("plugins")}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M9 3v5M15 3v5M7 8h10v3a5 5 0 0 1-10 0zM12 16v5" />
          </svg>
        </button>
        <button type="button" aria-label="Dispositivo" title="Dispositivo" aria-current={view === "device" ? "page" : undefined} onClick={() => setView("device")}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M3 7h18v10H3zM7 12h.01M12 12h.01M17 12h.01" />
          </svg>
        </button>
      </div>

      <nav aria-label="Profili">
        {screen && (
          <Profiles
            screen={screen}
            drag={profileDrag}
            icons={new Map(icons)}
            settings={profileOpen && side === "props"}
            onPick={(id) => {
              if (id !== screen.profile) setProfileOpen(false);
              go(0, [], id);
            }}
            onOpen={() => {
              setProfileOpen(true);
              setSide("props");
            }}
            onNew={(name) => {
              setProfileOpen(true);
              setSide("props");
              send({ type: "new_profile", name }).catch((e) => setError(String(e)));
            }}
            onSettings={() => {
              setProfileOpen(side !== "props" || !profileOpen);
              setSide("props");
            }}
          />
        )}
      </nav>

      <main>
        {screen && (
          <>
            <div className="path">
              <button type="button" onClick={() => go(screen.page, [])}>
                {profile?.name}
              </button>
              {screen.folders.map((name, i) => (
                <button key={i} type="button" onClick={() => go(screen.page, screen.folder_ids.slice(0, i + 1))}>
                  › {name}
                </button>
              ))}
              <Wall at={screen.location} wall={screen.wall} onError={setError} />
            </div>
            <div className="floor" {...tilt}>
              <div className="tilt">
                <Device
                  screen={screen}
                  motion={motion}
                  selected={selected}
                  onSelect={(target) => {
                    setProfileOpen(false);
                    setSelected(target);
                  }}
                  onRun={(target) => send({ type: "press", target })}
                  // a display spenti il primo giro li riaccende soltanto
                  onTurn={(knob, points, degrees) => turnDial(knob, screen.dark ? 0 : points, degrees)}
                  level={level}
                  dials={dials}
                  onSwap={(a, b) => {
                    swapped.current = [a, b];
                    // se i due erano uguali non arriva nessuna schermata: non deve valere per la prossima
                    window.setTimeout(() => (swapped.current = null), 800);
                    send({ type: "swap", at: screen.location, a, b }).catch((e) => setError(String(e)));
                  }}
                  onMoveKey={(at, key, to, slot) => {
                    // lì non c'è più quello che si stava modificando
                    setSelected((s) => (s?.kind === "key" ? null : s));
                    send({ type: "move_key", at, key, to, slot }).catch((e) => setError(String(e)));
                  }}
                  onOpenPage={(page) => {
                    setSelected((s) => (s?.kind === "key" ? null : s));
                    go(page, []);
                  }}
                  onDropImage={(target, file) => {
                    setSelected(target);
                    setSide("props");
                    setTab("look");
                    putImage(screen.location, target, file).catch((e) => setError(String(e)));
                  }}
                />
              </div>
              {level && <Osd level={level} control={level.knob === null ? undefined : screen.knobs[level.knob]} />}
            </div>
            <div className="pages">
              {screen.folders.length > 0 && (
                <button type="button" className="btn leave" onClick={() => go(screen.page, screen.folder_ids.slice(0, -1))}>
                  ↶ Esci dalla cartella
                </button>
              )}
              {screen.folders.length === 0 && screen.page_colors.map((colors, i) => (
                <div key={i} className="page movable" {...pageDrag.item(i)}>
                  <button
                    type="button"
                    className="thumb"
                    aria-label={`Pagina ${i + 1}`}
                    aria-current={i === screen.page ? "page" : undefined}
                    title={i === screen.page ? "Trascina per spostare la pagina" : "Trascina per spostare la pagina; portaci un tasto per metterlo qui, o fermati per aprirla e scegliere dove"}
                    data-page-drop={i}
                    onClick={() => go(i, [])}
                  >
                    {colors.map((color, k) => (
                      <i key={k} style={{ background: color }} />
                    ))}
                    <span className="n">{i + 1}</span>
                  </button>
                  {screen.pages > 1 && (
                    <button
                      type="button"
                      className="del"
                      data-nodrag
                      aria-label={`Elimina la pagina ${i + 1}`}
                      title={`Elimina la pagina ${i + 1} (Ctrl+Z la riporta)`}
                      onClick={() => {
                        setSelected(null);
                        send({ type: "remove_page", profile: screen.profile, page: i });
                      }}
                    >
                      <svg viewBox="0 0 8 8" width="8" height="8" aria-hidden="true">
                        <path d="M1 1l6 6M7 1L1 7" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
                      </svg>
                    </button>
                  )}
                </div>
              ))}
              {screen.folders.length === 0 && (
                <button type="button" className="thumb add" data-page-drop="new" aria-label="Aggiungi pagina" title="Aggiungi pagina (o portaci un tasto)" disabled={screen.pages >= 99} onClick={() => send({ type: "add_page", profile: screen.profile })}>
                  <svg viewBox="0 0 14 14" width="14" height="14" aria-hidden="true">
                    <path d="M7 1.5v11M1.5 7h11" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
                  </svg>
                </button>
              )}
            </div>
          </>
        )}
      </main>

      <aside aria-label="Modifica">
        <div className="tabs" role="tablist">
          <button type="button" role="tab" aria-selected={side === "props"} onClick={() => setSide("props")}>
            Proprietà
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={side === "library"}
            onClick={() => {
              setProfileOpen(false);
              setSide("library");
            }}
          >
            Azioni
          </button>
        </div>
        <div className="pane" key={side}>
        {error && (
          <button type="button" className="error" onClick={() => setError("")}>
            {error} ✕
          </button>
        )}
        {screen && side === "library" ? (
          <Library
            screen={screen}
            selected={selected}
            icons={new Map(icons)}
            onPut={put}
            onClear={(target, slot) => {
              const change: Change = slot === "rotate" ? { field: "rotate", value: { type: "none" } } : { field: "action", value: { trigger: slot, action: { type: "none" } } };
              send({ type: "edit", at: screen.location, target, change }).catch((e) => setError(String(e)));
            }}
          />
        ) : screen && profileOpen ? (
          <ProfilePanel screen={screen} icons={icons} onClose={() => setProfileOpen(false)} onError={setError} />
        ) : screen && at && selected ? (
          <Editor
            key={`${at.profile}/${at.page}/${at.folder}/${selected.kind}/${selected.index}`}
            screen={screen}
            at={at}
            target={selected}
            tab={tab}
            onTab={setTab}
            icons={icons}
            onError={setError}
          />
        ) : (
          <p className="muted">Clicca un tasto, un tasto tondo o una manopola per scegliere cosa fa e come appare. Doppio clic per eseguirlo; le ghiere si girano trascinandole o con la rotella.</p>
        )}
        </div>
      </aside>

      <section className="log" aria-label="Eventi">
        <h2>Eventi</h2>
        <ol>
          {log.map((line, i) => (
            <LogEntry key={i} at={line.at} text={line.text} />
          ))}
          <li ref={logEnd} />
        </ol>
      </section>

      {searching && <Palette commands={commands()} icons={new Map(icons)} onClose={() => setSearching(false)} />}

      {view === "plugins" && screen && <PluginsView screen={screen} icons={new Map(icons)} />}

      {view === "device" && screen && (
        <DeviceView
          screen={screen}
          updates={updates}
          status={status}
          icons={new Map(icons)}
          preview={<Device screen={switchedOff(screen)} motion={motion} selected={null} onSelect={() => {}} onRun={() => {}} onTurn={() => {}} level={null} dials={dials} onDropImage={() => {}} onSwap={() => {}} />}
        />
      )}
    </div>
  );
}

/** I display come li lascia «Spegni i display»: neri, o con le porzioni dell'immagine scelta. */
function switchedOff(screen: Screen): Screen {
  const picture = screen.off_preview.length > 0;
  return { ...screen, dark: !picture, picture, keys: screen.keys.map((key, i) => ({ ...key, title: "", image: screen.off_preview[i] ?? BLACK })) };
}

const BLACK = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='1' height='1'%3E%3Crect width='1' height='1'/%3E%3C/svg%3E";

/** Una riga degli eventi: quello tra «» è il soggetto, in grassetto; dopo la tabulazione c'è un
 * suggerimento, in grigio a destra. I nomi sono scritti dall'utente: restano testo. */
function LogEntry({ at, text }: { at: number; text: string }) {
  const [what, hint] = text.split("\t");
  return (
    <li className={/^(ERRORE|Non ries?[cu])/.test(what) ? "bad" : undefined}>
      <time>{new Date(at).toLocaleTimeString("it-IT")}</time>
      <span>{what.split(/«([^«»]*)»/).map((part, i) => (i % 2 ? <b key={i}>{part}</b> : part))}</span>
      {hint && <small>{hint}</small>}
    </li>
  );
}
