import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";

import { send } from "../commands";

/** Indirizzo e chiave di Orbital. La chiave si cifra subito e la finestra non la rivede più. */
export function OrbitalSettings({ url, connected }: { url: string; connected: boolean }) {
  const [address, setAddress] = useState(url);
  const [key, setKey] = useState("");
  /** Salvata, la chiave si vede come puntini finché non si tocca il campo: la finestra non la conosce. */
  const [editing, setEditing] = useState(false);
  const [message, setMessage] = useState("");

  const fail = (e: unknown) => setMessage(String(e));
  const save = async () => {
    setMessage("");
    try {
      const sealed = key.trim() ? await invoke<string>("seal_secret", { plain: key.trim() }) : null;
      await send({ type: "set_orbital", url: address, key: sealed });
      setKey("");
      setEditing(false);
    } catch (e) {
      fail(e);
    }
  };
  const test = () => {
    setMessage("Provo il collegamento");
    invoke("orbital_check").then(() => setMessage("Orbital risponde."), fail);
  };
  const forget = () => {
    setAddress("");
    setKey("");
    setMessage("");
    send({ type: "set_orbital", url: "", key: null }).catch(fail);
  };

  return (
    <div className="plugin-form">
      <label className="field">
        <span>Indirizzo</span>
        <input value={address} placeholder="https://orbital.esempio.it" onChange={(e) => setAddress(e.target.value)} />
      </label>
      <label className="field">
        <span>Chiave</span>
        <input
          type="password"
          value={connected && !editing ? "••••••••••••••••" : key}
          autoComplete="off"
          placeholder={connected ? "Scrivi la nuova chiave" : "La chiave di Orbital"}
          onFocus={() => setEditing(true)}
          onBlur={() => !key && setEditing(false)}
          onChange={(e) => setKey(e.target.value)}
        />
      </label>
      <div className="row">
        <button type="button" className="btn" disabled={!address.trim()} onClick={() => void save()}>
          Salva
        </button>
        <button type="button" className="btn" disabled={!connected} onClick={test}>
          Prova collegamento
        </button>
        <button type="button" className="btn" disabled={!url} onClick={forget}>
          Scollega
        </button>
      </div>
      {message && <p className="note">{message}</p>}
      <p className="note">
        {connected ? "Collegato. " : ""}La chiave si crea in Orbital, «Impostazioni» e poi «Agenti», in sola lettura. Qui resta cifrata; cambiando indirizzo va rimessa.
      </p>
    </div>
  );
}
