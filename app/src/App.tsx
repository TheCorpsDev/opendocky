import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import { pictureName, putImage, send } from "./commands";
import { Brightness } from "./components/Brightness";
import { Device } from "./components/Device";
import { Glide } from "./components/Glide";
import { DeviceView } from "./components/DeviceView";
import { PluginsView } from "./components/PluginsView";
import { type Tab } from "./components/Editor";
import { Icons } from "./components/drop";
import { Popover } from "./components/Popover";
import { canPut, first, Library, natural, type Slot } from "./components/Library";
import { Palette, type PaletteItem } from "./components/Palette";
import { ProfileIcon } from "./components/ProfileIcon";
import { Profiles } from "./components/Profiles";
import { Osd } from "./components/Osd";
import { useUpdate } from "./useUpdate";
import { ProfilePanel } from "./components/ProfilePanel";
import { placeOf, sheetOf } from "./place";
import type { Change, Command, FolderAt, Gesture, Screen, Target } from "./types";
import { entryOf, entryValue, fresh, SCROLL, type Entry, catalogue } from "./actions";
import { useDrag } from "./useDrag";
import { useSecondClick } from "./useSecondClick";
import { useTilt } from "./useTilt";
import { useEngine } from "./useEngine";
import { Icon } from "./components/kit";
import { Tour, type TourStep } from "./components/Tour";
import { locale, setLang, t } from "./i18n";

export function App() {
  const { screen, status, log, motion, level, dials, turnDial } = useEngine();
  // la lingua la dice il motore: va impostata prima di disegnare qualsiasi frase
  if (screen) setLang(screen.lang);
  const [tour, setTour] = useState(false);
  /** Com'era la colonna delle azioni prima che la guida l'aprisse. */
  const sideBeforeTour = useRef<boolean | null>(null);
  const [selected, setSelected] = useState<Target | null>(null);
  const [tab, setTab] = useState<Tab>("actions");
  const [icons, setIcons] = useState<[string, string][]>([]);
  const [profileDialog, setProfileDialog] = useState(false);
  const [open, setOpen] = useState(false);
  /** La riga del menu aperta nel suo dettaglio; nessuna finché non la scegli tu. */
  const [lit, setLit] = useState<Slot | null>(null);
  const [menu, setMenu] = useState<"profiles" | "brightness" | null>(null);
  const [drawer, setDrawer] = useState(false);
  /** Con «Modifica» accesa un controllo si apre per cambiarlo; spenta si usa e basta. */
  const [editing, setEditing] = useState(false);
  /** La colonna delle azioni è aperta o ridotta a una maniglia: a ogni avvio parte ridotta. */
  const [side, setSide] = useState(false);
  /** Sceglie un controllo e apre il suo menu. */
  const pick = (target: Target) => {
    if (!open || selected?.kind !== target.kind || selected.index !== target.index) {
      setLit(null);
      setTab("actions");
    }
    setSelected(target);
    setOpen(true);
  };
  /** Eseguire il controllo, come toccandolo sul dispositivo. */
  const press = (target: Target) => send({ type: "press", target });
  // prima degli altri ascoltatori della finestra: quel clic non deve chiudere il menu
  const mayDouble = useSecondClick(press);
  const toggleSide = () => setSide((open) => !open);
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
  const [topic, setTopic] = useState("display");
  // la vista Dispositivo si riapre dall'inizio, tranne quando ci si va per gli aggiornamenti
  useEffect(() => {
    if (view !== "device") setTopic("display");
  }, [view]);
  const showUpdates = useCallback(() => {
    setTopic("updates");
    setView("device");
  }, []);
  useEffect(() => {
    const unlisten = listen("show-updates", showUpdates);
    return () => void unlisten.then((stop) => stop());
  }, [showUpdates]);
  const [searching, setSearching] = useState(false);
  const pageDrag = useDrag({
    mode: "grid",
    value: screen,
    signature: screen ? JSON.stringify([screen.location, screen.page_colors]) : "",
    disabled: !screen,
    onDrop: (from, to) => screen && send({ type: "move_page", profile: screen.profile, folder: screen.location.folder?.id ?? null, from, to }),
  });
  const profileDrag = useDrag({
    mode: "list",
    value: screen?.profiles ?? [],
    signature: screen ? screen.profiles.map((p) => p.id).join() : "",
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
  }, [log, view, drawer]);

  useEffect(() => {
    const shortcut = (e: KeyboardEvent) => {
      // se è aperto un elenco o un riquadro, Esc chiude quello e basta
      if (e.key === "Escape" && !document.querySelector("select:open, :popover-open, dialog[open]")) {
        setOpen(false);
        setProfileDialog(false);
        setMenu(null);
        setDrawer(false);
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

  // cambiando pagina, cartella o profilo il menu si chiude, prima di far vedere quello che c'è lì
  const where = screen ? placeOf(screen.location) : "";
  useLayoutEffect(() => setOpen(false), [where]);

  // cliccando fuori si chiudono tendine e menu
  useEffect(() => {
    const away = (event: PointerEvent) => {
      const from = event.target as HTMLElement;
      if (!from.closest("header .anchor, .path .anchor, .veil")) setMenu(null);
      if (!from.closest(".pop, .zones, main [data-control], aside, .veil, dialog, .modal, .palette")) setOpen(false);
    };
    window.addEventListener("pointerdown", away, true);
    return () => window.removeEventListener("pointerdown", away, true);
  }, []);

  const profile = screen?.profiles.find((p) => p.id === screen.profile);
  const go = (page: number, folders: FolderAt[], id = screen?.profile ?? "") => send({ type: "goto", profile: id, page, folders });
  const at = screen?.location;
  const inside = at?.folder ?? null;
  /** Apre una pagina di quelle in vista: della cartella aperta, o del profilo. */
  const openPage = (page: number) => screen && (inside ? go(screen.page, [...screen.folders.slice(0, -1), { id: inside.id, page }]) : go(page, []));
  const addPage = () => screen && send({ type: "add_page", profile: screen.profile, folder: inside?.id ?? null });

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
    setOpen(editing);
    setLit(slot);
    setTab("actions");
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
      if (entry.picture && plain && target.kind !== "knob") {
        // la sua immagine: il tasto la prende insieme all'azione; se non si riesce a salvarla, resta l'icona
        const fallback = () => edit({ field: "dressed", value: { trigger: gesture, action, icon: entry.icon, color: entry.color } });
        pictureName(entry.picture).then((image) => edit({ field: "assign", value: { trigger: gesture, action, title: null, image } }), fallback);
      } else {
        edit(plain ? { field: "dressed", value: { trigger: gesture, action, icon: entry.icon, color: entry.color } } : { field: "action", value: { trigger: gesture, action } });
      }
      more = ["open_app", "open_url", "hotkey", "text", "password", "play_sound", "page_goto", "switch_profile", "toggle", "flow"].includes(entry.type) || entry.op === "move";
    }
    if (more) setOpen(editing);
  };

  const commands = (): PaletteItem[] => {
    if (!screen) return [];
    const configure = (then: () => void) => () => {
      setView("configure");
      then();
    };
    const profiles = screen.profiles.map((p) => ({
      label: t("Profile: {0}", p.name),
      hint: p.app ? (p.app_name ?? p.app) : t("manual"),
      icon: p.icon ?? (p.id === screen.default_profile ? "monitor" : "grid"),
      run: configure(() => go(0, [], p.id)),
    }));
    const pages = Array.from({ length: screen.pages }, (_, i) => ({
      label: t("Go to page {0}", i + 1),
      hint: t("of this profile"),
      icon: "grid",
      run: configure(() => go(i, [])),
    }));
    const own: PaletteItem[] = [
      { label: t("Add page"), hint: t("command"), icon: "grid", run: configure(addPage) },
      { label: t("Open the Log"), hint: t("command"), icon: "grid", words: t("events log"), run: () => setDrawer(true) },
      { label: t("Configure view"), hint: t("view"), icon: "grid", run: () => setView("configure") },
      { label: t("Device view"), hint: t("view"), icon: "monitor", words: t("brightness startup settings updates version"), run: () => setView("device") },
      { label: t("Plugins view"), hint: t("view"), icon: "plug", words: t("spotify discord orbital claude integrations"), run: () => setView("plugins") },
      { label: t("Undo"), hint: "Ctrl+Z", icon: "back", run: () => send({ type: "undo" }) },
      { label: t("Redo"), hint: "Ctrl+Y", icon: "back", run: () => send({ type: "redo" }) },
    ];
    const actions = catalogue(screen.plugins_off).flatMap((g) =>
      g.entries
        .filter((e) => !e.soon && (e.type || e.rotate))
        .map((e) => {
          const slot = selected && natural(e, selected);
          const fits = !!selected && !!slot && canPut(e, selected, slot);
          return {
            label: t("Put {0}", t(e.name ?? e.label)),
            // il gruppo distingue le voci con lo stesso nome (finestra dell'app o in primo piano)
            hint: t(g.group),
            icon: e.icon,
            words: e.desc ? t(e.desc) : "",
            unfit: !!selected && !fits,
            run: configure(() => (fits && selected && slot ? put(e, selected, slot) : setOpen(false))),
          };
        }),
    ).filter((c) => !c.unfit);
    return [...profiles, ...own, ...pages, ...actions];
  };

  const glyphs = new Map(icons);
  const glyph = (name: string) => <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: glyphs.get(name) ?? "" }} />;
  const shown = open ? selected : null;

  return (
    <Icons.Provider value={glyphs}>
    <div className={`app view-${view}${shown && view === "configure" ? " popped" : ""}${side ? "" : " no-side"}`}>
      <Glide side={side} menu={!!shown && view === "configure"} />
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
          <button type="button" className="btn primary" onClick={showUpdates}>
            {t("Version {0} is out", updates.found.available)}
          </button>
        )}
        <span className="spacer" />
        <button type="button" className="btn search" onClick={() => setSearching(true)}>
          {t("Search")} <kbd>Ctrl K</kbd>
        </button>
        {screen && (
          <div className="anchor">
            <button type="button" className="btn" aria-label={t("Brightness")} title={t("Brightness")} aria-expanded={menu === "brightness"} onClick={() => setMenu(menu === "brightness" ? null : "brightness")}>
              {glyph("sun")}
              {screen.brightness}%
            </button>
            {menu === "brightness" && (
              <div className="wall-menu drop-menu right">
                <Brightness value={screen.brightness} />
              </div>
            )}
          </div>
        )}
        <button type="button" className="btn ico tip" aria-label={t("Undo")} data-tip={t("Undo (Ctrl+Z)")} disabled={!screen?.can_undo} onClick={() => send({ type: "undo" })}>
          <Icon name="undo" />
        </button>
        <button type="button" className="btn ico tip" aria-label={t("Redo")} data-tip={t("Redo (Ctrl+Y)")} disabled={!screen?.can_redo} onClick={() => send({ type: "redo" })}>
          <Icon name="redo" />
        </button>
        <button type="button" className="btn" aria-expanded={drawer} onClick={() => setDrawer(!drawer)}>
          Log
        </button>
      </header>

      <div className="rail" role="navigation" aria-label={t("Sections")}>
        <button type="button" aria-label={t("Configure")} data-tip={t("Configure")} data-view="configure" aria-current={view === "configure" ? "page" : undefined} onClick={() => setView("configure")}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z" />
          </svg>
        </button>
        <button type="button" aria-label={t("Plugins")} data-tip={t("Plugins")} data-view="plugins" aria-current={view === "plugins" ? "page" : undefined} onClick={() => setView("plugins")}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M9 3v5M15 3v5M7 8h10v3a5 5 0 0 1-10 0zM12 16v5" />
          </svg>
        </button>
        <button type="button" aria-label={t("Device")} data-tip={t("Device")} data-view="device" aria-current={view === "device" ? "page" : undefined} onClick={() => setView("device")}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M3 7h18v10H3zM7 12h.01M12 12h.01M17 12h.01" />
          </svg>
        </button>
      </div>

      <main>
        {screen && (
          <>
            <div className="path">
              {/* il profilo si sceglie qui, dove prima c'era solo il suo nome */}
              <div className="anchor who">
                <button type="button" className="btn" aria-label={t("Profiles")} aria-expanded={menu === "profiles"} onClick={() => setMenu(menu === "profiles" ? null : "profiles")}>
                  {profile && <ProfileIcon profile={profile} system={screen.profile === screen.default_profile} icons={glyphs} />}
                  {profile?.name}
                  <Icon name="chevron" />
                </button>
                {menu === "profiles" && (
                  <div className="wall-menu drop-menu">
                    <div className="profiles">
                      <Profiles
                        screen={screen}
                        drag={profileDrag}
                        icons={glyphs}
                        settings={profileDialog}
                        onPick={(id) => {
                          setMenu(null);
                          go(0, [], id);
                        }}
                        onOpen={() => {
                          setMenu(null);
                          setProfileDialog(true);
                        }}
                        onNew={(name) => {
                          setMenu(null);
                          setProfileDialog(true);
                          send({ type: "new_profile", name }).catch((e) => setError(String(e)));
                        }}
                        onSettings={() => {
                          setMenu(null);
                          setProfileDialog(true);
                        }}
                      />
                    </div>
                  </div>
                )}
              </div>
              {screen.folders.map((folder, i) => (
                <button key={i} type="button" onClick={() => go(screen.page, screen.folders.slice(0, i + 1))}>
                  › {folder.name}
                </button>
              ))}
              <button
                type="button"
                className={`btn ico edit tip tip-end${editing ? " on" : ""}`}
                aria-label={t("Edit")}
                aria-pressed={editing}
                data-tip={editing ? t("Edit is on: press it to use the keys without opening their menu") : t("Edit: turn it on to change the controls")}
                onClick={() => {
                  setEditing(!editing);
                  setOpen(false);
                }}
              >
                <Icon name="pencil" />
              </button>
            </div>
            <div className="floor" {...tilt}>
              <div className="tilt">
                {editing && (
                  <div className="edit-flag" role="status">
                    {t("Edit mode is on")}
                  </div>
                )}
                <Device
                  screen={screen}
                  motion={motion}
                  selected={shown}
                  // con «Modifica» spenta un clic preme il controllo, come sul dispositivo
                  onSelect={(target) => {
                    if (!editing) return press(target);
                    if (!open) mayDouble(target);
                    pick(target);
                  }}
                  // girando si sceglie il controllo, ma non lo si preme mai: ogni scatto sarebbe una pressione
                  onPick={(target) => editing && pick(target)}
                  // il doppio clic serve a «Modifica» accesa; spenta, i due clic hanno già premuto
                  onRun={(target) => editing && press(target)}
                  // a display spenti il primo giro li riaccende soltanto
                  onTurn={(knob, points, degrees) => turnDial(knob, screen.dark ? 0 : points, degrees)}
                  level={level}
                  dials={dials}
                  onSwap={(a, b) => {
                    setOpen(false);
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
                  onPutInFolder={(at, key, folder) => {
                    // lì non c'è più quello che si stava modificando
                    setSelected((s) => (s?.kind === "key" ? null : s));
                    send({ type: "put_in_folder", at, key, folder }).catch((e) => setError(String(e)));
                  }}
                  onTakeOut={(at, key, folder, to, slot) => {
                    // lì non c'è più quello che si stava modificando
                    setSelected((s) => (s?.kind === "key" ? null : s));
                    send({ type: "take_out", at, key, folder, to, slot }).catch((e) => setError(String(e)));
                  }}
                  onGo={(page, folders) => {
                    setSelected((s) => (s?.kind === "key" ? null : s));
                    go(page, folders);
                  }}
                  onDropImage={(target, file) => {
                    setSelected(target);
                    setOpen(editing);
                    setTab("look");
                    putImage(screen.location, target, file).catch((e) => setError(String(e)));
                  }}
                />
              </div>
              {level && <Osd level={level} control={level.knob === null ? undefined : screen.knobs[level.knob]} />}
            </div>
            <div className="pages">
              {inside && (
                <button type="button" className="btn leave" data-leave title={t("Bring a key here to take it out of the folder, or rest to leave with it and choose where")} onClick={() => go(screen.page, screen.folders.slice(0, -1))}>
                  <Icon name="undo" />
                  {t("Leave the folder")}
                </button>
              )}
              {(pageDrag.shown ?? screen).page_colors.map((colors, i) => (
                <div key={i} className="page movable" {...pageDrag.item(i)}>
                  <button
                    type="button"
                    className="thumb"
                    aria-label={t("Page {0}", i + 1)}
                    aria-current={i === sheetOf((pageDrag.shown ?? screen).location) ? "page" : undefined}
                    title={i === sheetOf(screen.location) ? t("Drag to move the page") : t("Drag to move the page; bring a key here to put it on this page, or rest to open it and choose where")}
                    data-page-drop={i}
                    onClick={() => openPage(i)}
                  >
                    {colors.map((color, k) => (
                      <i key={k} style={{ background: color }} />
                    ))}
                    <span className="n">{i + 1}</span>
                  </button>
                  {screen.page_colors.length > 1 && (
                    <button
                      type="button"
                      className="del"
                      data-nodrag
                      aria-label={t("Delete page {0}", i + 1)}
                      title={t("Delete page {0} (Ctrl+Z brings it back)", i + 1)}
                      onClick={() => {
                        setSelected(null);
                        send({ type: "remove_page", profile: screen.profile, folder: inside?.id ?? null, page: i });
                      }}
                    >
                      <svg viewBox="0 0 8 8" width="8" height="8" aria-hidden="true">
                        <path d="M1 1l6 6M7 1L1 7" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
                      </svg>
                    </button>
                  )}
                </div>
              ))}
              <button type="button" className="thumb add" data-page-drop="new" aria-label={t("Add page")} title={t("Add page (or bring a key here)")} disabled={screen.page_colors.length >= 99} onClick={addPage}>
                <svg viewBox="0 0 14 14" width="14" height="14" aria-hidden="true">
                  <path d="M7 1.5v11M1.5 7h11" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
                </svg>
              </button>
            </div>
          </>
        )}
      </main>

      {!side && view === "configure" && (
        <button type="button" className="side-handle" aria-label={t("Open the actions")} onClick={toggleSide}>
          <Icon name="chevron" />
          <span>{t("Actions")}</span>
        </button>
      )}

      <aside aria-label={t("Actions")}>
        <button type="button" className="side-toggle tip" aria-label={side ? t("Collapse the actions") : t("Open the actions")} aria-expanded={side} data-tip={side ? t("Collapse the actions") : t("Open the actions")} onClick={toggleSide}>
          <Icon name="panel" />
        </button>
        <div className="pane">
          {error && (
            <button type="button" className="error" onClick={() => setError("")}>
              {error} ✕
            </button>
          )}
          {screen && <Library screen={screen} selected={shown} lit={lit ?? first(shown)} icons={glyphs} onPut={put} onClear={() => {}} />}
        </div>
      </aside>

      {screen && at && shown && view === "configure" && (
        <Popover
          screen={screen}
          target={shown}
          lit={lit}
          onLit={setLit}
          tab={tab}
          onTab={setTab}
          icons={icons}
          onClose={() => setOpen(false)}
          onError={setError}
        />
      )}

      {profileDialog && screen && (
        <div className="veil" onPointerDown={(e) => e.target === e.currentTarget && setProfileDialog(false)}>
          <div className="dialog" role="dialog" aria-label={t("Profile settings")}>
            <ProfilePanel screen={screen} icons={icons} onClose={() => setProfileDialog(false)} onError={setError} />
          </div>
        </div>
      )}

      {drawer && (
        <section className="log drawer" aria-label="Log">
          <div className="log-head">
            <h2>Log</h2>
            <button type="button" className="btn" onClick={() => setDrawer(false)}>
              {t("Close")}
            </button>
          </div>
          <ol>
            {log.map((line, i) => (
              <LogEntry key={i} at={line.at} text={line.text} />
            ))}
            <li ref={logEnd} />
          </ol>
        </section>
      )}

      {searching && <Palette commands={commands()} icons={new Map(icons)} onClose={() => setSearching(false)} />}

      {view === "plugins" && screen && <PluginsView screen={screen} />}

      {screen && (tour || !screen.tour_seen) && (
        <Tour
          steps={tourSteps(
            () =>
              setSide((open) => {
                sideBeforeTour.current ??= open;
                return true;
              }),
            setView,
          )}
          onClose={() => {
            setTour(false);
            setView("configure");
            // la guida rimette la colonna com'era: di partenza è ridotta
            if (sideBeforeTour.current !== null) setSide(sideBeforeTour.current);
            sideBeforeTour.current = null;
            if (!screen.tour_seen) send({ type: "set_tour_seen", on: true }).catch((e) => setError(String(e)));
          }}
        />
      )}

      {view === "device" && screen && (
        <DeviceView
          onTour={() => {
            setView("configure");
            setTour(true);
          }}
          screen={screen}
          updates={updates}
          at={topic}
          onAt={setTopic}
          status={status}
          icons={new Map(icons)}
          preview={<Device screen={emptyBoard(screen)} motion={motion} selected={null} onSelect={() => {}} onPick={() => {}} onRun={() => {}} onTurn={() => {}} level={null} dials={[null, null, null]} onDropImage={() => {}} onSwap={() => {}} />}
        />
      )}
    </div>
    </Icons.Provider>
  );
}

/** I passi della guida al primo avvio: ognuno illumina un pezzo dell'app. */
function tourSteps(openSide: () => void, setView: (view: "configure" | "plugins" | "device") => void): TourStep[] {
  const configure = () => setView("configure");
  return [
    { title: t("Welcome to OpenDocky"), body: t("A one-minute guide: I show you where things are. Close it whenever you like with “Skip” or Esc, and see it again from Device."), before: configure },
    { target: ".device", title: t("These are your keys"), body: t("Six keys with a screen, three round ones and three knobs, like on the device. To change one, turn Edit on first (the pencil): while it is off, a click really presses it."), before: configure },
    { target: "aside", title: t("The actions are here"), body: t("Take a card from the catalogue and drag it onto the key you want."), before: () => (configure(), openSide()) },
    { target: ".path .btn.edit", title: t("Edit"), body: t("Off, a click really presses the key. On, it selects it so you can change it."), before: configure },
    { target: ".rail button[data-view=plugins]", title: t("Plugins"), body: t("Spotify, Discord, Orbital and the others: turn them on here and they connect to the keys."), before: configure },
    { target: ".rail button[data-view=device]", title: t("Device"), body: t("Wallpaper, brightness, screensaver, language, volume popup, updates and backup."), before: configure },
    { title: t("All set"), body: t("To run this guide again: Device › Information › “Replay the guide”. Have fun!"), before: configure },
  ];
}

/** Il dispositivo com'è di fabbrica: tasti spenti, tondi e manopole senza segni né nomi, niente di quello che hai assegnato. */
function emptyBoard(screen: Screen): Screen {
  const bare = <T extends Screen["buttons"][number]>(c: T): T => ({ ...c, title: "", icon: null, image: null, color_name: null, icon_name: null });
  return { ...screen, dark: true, picture: false, keys: screen.keys.map((key) => ({ ...key, title: "", image: BLACK })), buttons: screen.buttons.map(bare), knobs: screen.knobs.map(bare) };
}

const BLACK = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='1' height='1'%3E%3Crect width='1' height='1'/%3E%3C/svg%3E";

/** Una riga degli eventi: quello tra «» è il soggetto, in grassetto; dopo la tabulazione c'è un
 * suggerimento, in grigio a destra. I nomi sono scritti dall'utente: restano testo. */
function LogEntry({ at, text }: { at: number; text: string }) {
  const [what, hint] = text.split("\t");
  return (
    <li className={/^(ERRORE|ERROR|Non ries?[cu]|Could not|Cannot)/.test(what) ? "bad" : undefined}>
      <time>{new Date(at).toLocaleTimeString(locale())}</time>
      <span>{what.split(/«([^«»]*)»/).map((part, i) => (i % 2 ? <b key={i}>{part}</b> : part))}</span>
      {hint && <small>{hint}</small>}
    </li>
  );
}
