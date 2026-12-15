import { useState } from "react";

import { CATALOGUE } from "../actions";
import { send } from "../commands";
import { PLUGINS, type Plugin } from "../plugins";
import { PluginLogo } from "./PluginLogo";
import type { PluginId, Screen } from "../types";
import { ClaudeSettings, DiscordSettings } from "./PluginSettings";
import { OrbitalSettings } from "./OrbitalSettings";
import { Icon, SwitchRow } from "./kit";

interface Props {
  screen: Screen;
}

const FILTERS = ["Tutti", "Accesi", "Spenti", ...new Set(PLUGINS.map((p) => p.category))];

/** La sezione «Plugin»: le schede a sinistra, a destra quello scelto con le sue impostazioni. */
export function PluginsView({ screen }: Props) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState("Tutti");
  // chiuso di partenza: i dettagli si aprono scegliendo una scheda
  const [chosen, setChosen] = useState<PluginId | null>(null);
  const on = (p: Plugin) => !screen.plugins_off.includes(p.id);
  const words = query.trim().toLowerCase();
  const shown = PLUGINS.filter((p) => filter === "Tutti" || (filter === "Accesi" && on(p)) || (filter === "Spenti" && !on(p)) || p.category === filter).filter((p) => `${p.name} ${p.desc}`.toLowerCase().includes(words));
  const plugin = PLUGINS.find((p) => p.id === chosen);

  return (
    <div className="device-view plugins-view">
      <section className="card" aria-label="Plugin">
        <div className="vhead">
          <div>
            <h1>Plugin</h1>
            <p className="note">Aggiungono azioni al catalogo. Si accendono e spengono senza riavviare.</p>
          </div>
          <label className="searchbox">
            <Icon name="search" />
            <input type="search" aria-label="Cerca un plugin" placeholder="Cerca un plugin" value={query} onChange={(e) => setQuery(e.target.value)} />
          </label>
        </div>
        <div className="filters">
          {FILTERS.map((name) => (
            <button key={name} type="button" aria-pressed={filter === name} onClick={() => setFilter(name)}>
              {name}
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
                <b>{p.name}</b>
                <small>{p.desc}</small>
                <span className="tags">
                  <i className={on(p) ? "on" : undefined}>{on(p) ? "Acceso" : "Spento"}</i>
                  <i>{p.category}</i>
                </span>
              </span>
            </button>
          ))}
          {!shown.length && <p className="note">Nessun plugin trovato.</p>}
        </div>
      </section>

      <section className="card" aria-label="Dettagli del plugin">
        {plugin ? (
          <div className="detail" key={plugin.id}>
            <span className="pic big" style={{ background: plugin.color }}>
              <PluginLogo id={plugin.id} />
            </span>
            <div>
              <h1>{plugin.name}</h1>
              <p className="note">Incluso in OpenDocky</p>
            </div>
            <p className="note">{plugin.desc}</p>
            <div className="set-group">
              <SwitchRow title="Acceso" desc="Spento, le sue azioni escono dal catalogo." checked={on(plugin)} onChange={(value) => send({ type: "set_plugin", plugin: plugin.id, on: value })} />
            </div>
            {!on(plugin) && <p className="note">Le sue azioni sono fuori dal catalogo e i suoi tasti, segnati «Spento», non fanno niente. Riaccendendolo tornano come prima.</p>}
            <h2>Azioni che aggiunge</h2>
            <ul className="chips">
              {CATALOGUE.filter((g) => g.plugin === plugin.id)
                .flatMap((g) => g.entries)
                .map((e) => (
                  <li key={e.label}>{e.name ?? e.label}</li>
                ))}
            </ul>
            <h2>Impostazioni</h2>
            {plugin.id === "spotify" && <p className="note">Niente da impostare: funziona con Spotify installato su questo PC, senza accessi.</p>}
            {plugin.id === "discord" && <DiscordSettings mute={screen.discord_mute} deafen={screen.discord_deafen} camera={screen.discord_camera} />}
            {plugin.id === "orbital" && <OrbitalSettings url={screen.orbital_url} connected={screen.orbital_connected} />}
            {plugin.id === "claude" && <ClaudeSettings />}
            {plugin.id === "windows" && <p className="note">Niente da impostare: ogni azione apre la sua pagina di Windows.</p>}
          </div>
        ) : (
          <p className="note">Scegli un plugin per vedere cosa aggiunge e come si imposta.</p>
        )}
      </section>
    </div>
  );
}
