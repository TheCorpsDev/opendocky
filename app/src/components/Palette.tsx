import { useEffect, useRef, useState } from "react";

import { plain } from "./Library";
import { t } from "../i18n";

export interface PaletteItem {
  label: string;
  /** Piccolo, a destra: di cosa si tratta. */
  hint: string;
  /** Nome di un'icona integrata. */
  icon: string;
  /** Parole in più con cui trovarla. */
  words?: string;
  run: () => void;
}

interface Props {
  commands: PaletteItem[];
  icons: Map<string, string>;
  onClose: () => void;
}

/** La ricerca di Ctrl+K: profili, comandi e azioni da mettere sul controllo scelto. */
export function Palette({ commands, icons, onClose }: Props) {
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const dialog = useRef<HTMLDialogElement>(null);
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
  }, []);

  const words = plain(query).split(/\s+/).filter(Boolean);
  const found = commands.filter((c) => {
    const text = plain(`${c.label} ${c.hint} ${c.words ?? ""}`);
    return words.every((w) => text.includes(w));
  });
  const on = Math.min(index, found.length - 1);
  useEffect(() => {
    list.current?.children[on]?.scrollIntoView({ block: "nearest" });
  }, [on]);

  const choose = (command: PaletteItem | undefined) => {
    if (!command) return;
    onClose();
    command.run();
  };

  return (
    <dialog
      className="palette"
      aria-label={t("Search")}
      ref={dialog}
      onClose={onClose}
      // un clic sullo sfondo arriva al riquadro stesso
      onClick={(e) => e.target === e.currentTarget && onClose()}
    >
      <input
        type="text"
        autoFocus
        placeholder={t("Search actions, profiles, commands")}
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setIndex(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            setIndex(Math.max(0, Math.min(found.length - 1, on + (e.key === "ArrowDown" ? 1 : -1))));
          }
          if (e.key === "Enter") {
            e.preventDefault();
            choose(found[on]);
          }
        }}
      />
      <ul ref={list} role="listbox">
        {found.map((c, i) => (
          <li key={`${i} ${c.label}`} role="option" aria-selected={i === on}>
            <button type="button" tabIndex={-1} onPointerMove={() => setIndex(i)} onClick={() => choose(c)}>
              <span>
                {/* icone integrate nell'app, non provengono dall'esterno */}
                <svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: icons.get(c.icon) ?? "" }} />
              </span>
              <b>{c.label}</b>
              <small>{c.hint}</small>
            </button>
          </li>
        ))}
      </ul>
      {found.length === 0 && <p>{t("No results.")}</p>}
    </dialog>
  );
}
