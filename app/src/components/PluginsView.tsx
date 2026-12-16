import { useState } from "react";

import { CATALOGUE } from "../actions";
import { send } from "../commands";
import { PLUGINS, type Plugin } from "../plugins";
import { PluginLogo } from "./PluginLogo";
import type { PluginId, Screen } from "../types";
import { ClaudeSettings, DiscordSettings } from "./PluginSettings";
import { OrbitalSettings } from "./OrbitalSettings";
import { TapoSettings } from "./TapoSettings";
import { Icon, SwitchRow } from "./kit";
import { t, type Msg } from "../i18n";

interface Props {
  screen: Screen;
}

const FILTERS = ["All", "On^all", "Off^all", ...new Set(PLUGINS.map((p) => p.category))] as const;

/** La sezione «Plugin»: le schede a sinistra, a destra quello scelto con le sue impostazioni. */
export function PluginsView({ screen }: Props) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Msg>("All");
  // chiuso di partenza: i dettagli si aprono scegliendo una scheda
  const [chosen, setChosen] = useState<PluginId | null>(null);
  const on = (p: Plugin) => !screen.plugins_off.includes(p.id);
  const words = query.trim().toLowerCase();
  const shown = PLUGINS.filter((p) => filter === "All" || (filter === "On^all" && on(p)) || (filter === "Off^all" && !on(p)) || p.category === filter).filter((p) => `${t(p.name)} ${t(p.desc)}`.toLowerCase().includes(words));
  const plugin = PLUGINS.find((p) => p.id === chosen);

  return (
    <div className="device-view plugins-view">
      <section className="card" aria-label={t("Plugins")}>
        <div className="vhead">
          <div>
            <h1>{t("Plugins")}</h1>
            <p className="note">{t("They add actions to the catalogue. They turn on and off without restarting.")}</p>
          </div>
          <label className="searchbox">
            <Icon name="search" />
            <input type="search" aria-label={t("Search for a plugin")} placeholder={t("Search for a plugin")} value={query} onChange={(e) => setQuery(e.target.value)} />
          </label>
        </div>
        <div className="filters">
          {FILTERS.map((name) => (
            <button key={name} type="button" aria-pressed={filter === name} onClick={() => setFilter(name)}>
              {t(name)}
            </button>
          ))}
        </div>
        <div className="pgrid">
          {shown.map((p) => (
            <button key={p.id} type="button" className="pcard" aria-pressed={chosen === p.id} onClick={() => setChosen(p.id)}>
              <span className="pic" style={{ background: p.color }}>
                <PluginLogo id={p.id} />
              </span>
              <span>
                <b>{t(p.name)}</b>
                <small>{t(p.desc)}</small>
                <span className="tags">
                  <i className={on(p) ? "on" : undefined}>{on(p) ? t("On") : t("Off")}</i>
                  <i>{t(p.category)}</i>
                </span>
              </span>
            </button>
          ))}
          {!shown.length && <p className="note">{t("No plugin found.")}</p>}
        </div>
      </section>

      <section className="card" aria-label={t("Plugin details")}>
        {plugin ? (
          <div className="detail" key={plugin.id}>
            <span className="pic big" style={{ background: plugin.color }}>
              <PluginLogo id={plugin.id} />
            </span>
            <div>
              <h1>{t(plugin.name)}</h1>
              <p className="note">{t("Included in OpenDocky")}</p>
            </div>
            <p className="note">{t(plugin.desc)}</p>
            <div className="set-group">
              <SwitchRow title={t("On")} desc={t("Off: its actions leave the catalogue.")} checked={on(plugin)} onChange={(value) => send({ type: "set_plugin", plugin: plugin.id, on: value })} />
            </div>
            {!on(plugin) && <p className="note">{t("Its actions are out of the catalogue and its keys, marked “Off”, do nothing. Turn it on again and they come back as before.")}</p>}
            <h2>{t("Actions it adds")}</h2>
            <ul className="chips">
              {CATALOGUE.filter((g) => g.plugin === plugin.id)
                .flatMap((g) => g.entries)
                .map((e) => (
                  <li key={e.label}>{t(e.name ?? e.label)}</li>
                ))}
            </ul>
            <h2>{t("Settings")}</h2>
            {plugin.id === "spotify" && <p className="note">{t("Nothing to set up: it works with Spotify installed on this PC, without signing in.")}</p>}
            {plugin.id === "discord" && <DiscordSettings mute={screen.discord_mute} deafen={screen.discord_deafen} camera={screen.discord_camera} />}
            {plugin.id === "orbital" && <OrbitalSettings url={screen.orbital_url} connected={screen.orbital_connected} />}
            {plugin.id === "claude" && <ClaudeSettings />}
            {plugin.id === "tapo" && <TapoSettings email={screen.tapo_email} connected={screen.tapo_connected} plugs={screen.tapo_plugs} />}
            {plugin.id === "windows" && <p className="note">{t("Nothing to set up: each action opens its Windows page.")}</p>}
          </div>
        ) : (
          <p className="note">{t("Pick a plugin to see what it adds and how to set it up.")}</p>
        )}
      </section>
    </div>
  );
}
