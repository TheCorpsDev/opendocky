import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";

import type { Action } from "../types";
import { Draft } from "./Draft";

const LIKED = "spotify:collection:tracks";
/** Un link intero: a metà mentre si scrive non si chiede niente. */
const COMPLETE = /^spotify:collection:tracks$|(playlist|album|artist|show)[/:][A-Za-z0-9]{22}/;

interface Props {
  action: Extract<Action, { type: "spotify" }>;
  bare?: boolean;
  onChange: (action: Action) => void;
  onAssign?: (action: Action, title: string, image: string | null) => void;
}

/** Il link della playlist da aprire; nome e copertina arrivano da Spotify. */
export function SpotifyLink({ action, bare, onChange, onAssign }: Props) {
  const [message, setMessage] = useState("");
  const link = action.link ?? "";

  const look = async (link: string) => {
    if (!onAssign) return;
    setMessage("Chiedo a Spotify…");
    try {
      const { title, image } = await invoke<{ title: string; image: string | null }>("spotify_look", { link });
      onAssign({ ...action, link }, title, image);
      setMessage("");
    } catch (e) {
      setMessage(String(e));
    }
  };
  const set = (link: string) => {
    onChange({ ...action, link });
    setMessage("");
    // quello che hai messo tu non si sostituisce da solo
    if (bare && COMPLETE.test(link.trim())) look(link);
  };

  return (
    <>
      <Draft label="Link di Spotify" value={link} placeholder="https://open.spotify.com/playlist/…" onCommit={set} />
      <button type="button" className="btn" onClick={() => set(LIKED)}>
        Brani che ti piacciono
      </button>
      {onAssign && COMPLETE.test(link.trim()) && (
        <button type="button" className="btn" onClick={() => look(link)}>
          Prendi nome e copertina
        </button>
      )}
      {message && <p className="note">{message}</p>}
    </>
  );
}
