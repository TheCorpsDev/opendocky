import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";

import { send } from "../commands";
import { t } from "../i18n";
import type { TapoPlug } from "../types";
import { PasswordInput } from "./PasswordInput";

/** L'account TP-Link delle prese. La password si cifra subito e la finestra non la rivede più; si
 * prova solo quando lo chiede l'utente, perché dopo pochi tentativi sbagliati una presa si blocca. */
export function TapoSettings({ email, connected, plugs }: { email: string; connected: boolean; plugs: TapoPlug[] }) {
  const [address, setAddress] = useState(email);
  const [password, setPassword] = useState("");
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);

  const fail = (e: unknown) => setMessage(String(e));
  /** La password salvata vale solo per l'email con cui è stata salvata. */
  const ready = !!address.trim() && (!!password || (connected && address.trim() === email));

  const search = async () => {
    setBusy(true);
    setMessage(t("Looking for the plugs"));
    try {
      const secret = password ? await invoke<string>("seal_secret", { plain: password }) : null;
      await send({ type: "set_tapo", email: address, password: secret });
      const found = await invoke<TapoPlug[]>("tapo_search", { email: address.trim(), secret });
      await send({ type: "set_tapo_plugs", plugs: found });
      setPassword("");
      setMessage(t("Plugs found: {0}.", found.length));
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };
  const forget = () => {
    setAddress("");
    setPassword("");
    setMessage("");
    send({ type: "set_tapo", email: "", password: null }).catch(fail);
  };

  return (
    <form
      className="plugin-form"
      onSubmit={(e) => {
        e.preventDefault();
        if (ready && !busy) void search();
      }}
    >
      <label className="field">
        <span>{t("TP-Link account email")}</span>
        <input type="email" value={address} autoComplete="off" spellCheck={false} onChange={(e) => setAddress(e.target.value)} />
      </label>
      <label className="field">
        <span>{t("TP-Link account password")}</span>
        <PasswordInput value={password} placeholder={connected ? t("Saved: type to change it") : ""} onChange={(e) => setPassword(e.target.value)} />
      </label>
      <div className="row">
        <button type="submit" className="btn" disabled={!ready || busy}>
          {t("Save and look for plugs")}
        </button>
        <button type="button" className="btn" disabled={!email || busy} onClick={forget}>
          {t("Disconnect")}
        </button>
      </div>
      {message && <p className="note">{message}</p>}
      {plugs.length > 0 && (
        <ul className="chips">
          {plugs.map((plug) => (
            <li key={plug.id} title={`${plug.model} · ${plug.ip}`}>
              {plug.name || plug.model}
            </li>
          ))}
        </ul>
      )}
      <p className="note">{t("The password stays encrypted on this PC and is only used to talk to the plugs on your home network. After a few wrong attempts a plug locks itself for a while.")}</p>
    </form>
  );
}
