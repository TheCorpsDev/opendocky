import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";

import { send } from "../commands";
import { t } from "../i18n";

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
    setMessage(t("Trying the connection"));
    invoke("orbital_check").then(() => setMessage(t("Orbital answers.")), fail);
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
        <span>{t("Address")}</span>
        <input value={address} placeholder={t("https://orbital.example.com")} onChange={(e) => setAddress(e.target.value)} />
      </label>
      <label className="field">
        <span>{t("Key")}</span>
        <input
          type="password"
          value={connected && !editing ? "••••••••••••••••" : key}
          autoComplete="off"
          placeholder={connected ? t("Type the new key") : t("The Orbital key")}
          onFocus={() => setEditing(true)}
          onBlur={() => !key && setEditing(false)}
          onChange={(e) => setKey(e.target.value)}
        />
      </label>
      <div className="row">
        <button type="button" className="btn" disabled={!address.trim()} onClick={() => void save()}>
          {t("Save")}
        </button>
        <button type="button" className="btn" disabled={!connected} onClick={test}>
          {t("Test connection")}
        </button>
        <button type="button" className="btn" disabled={!url} onClick={forget}>
          {t("Disconnect")}
        </button>
      </div>
      {message && <p className="note">{message}</p>}
      <p className="note">
        {connected ? t("Connected. ") : ""}{t("The key is created in Orbital, “Settings” then “Agents”, read-only. It stays encrypted here; if you change the address it has to be typed again.")}
      </p>
    </div>
  );
}
