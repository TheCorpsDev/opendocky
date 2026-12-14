import type { PluginId } from "./types";

export interface Plugin {
  id: PluginId;
  name: string;
  category: "Musica" | "Voce" | "Sviluppo";
  icon: string;
  color: string;
  desc: string;
}

export const PLUGINS: Plugin[] = [
  { id: "spotify", name: "Spotify", category: "Musica", icon: "music", color: "#14502A", desc: "Casuale, ripeti, mi piace, salti nel brano e playlist." },
  { id: "discord", name: "Discord", category: "Voce", icon: "chat", color: "#4752C4", desc: "Muto e audio con le scorciatoie di Discord." },
  { id: "orbital", name: "Orbital", category: "Sviluppo", icon: "orbit", color: "#2346D6", desc: "PR, controlli falliti, Dependabot e task sul tasto." },
  { id: "claude", name: "Claude Code", category: "Sviluppo", icon: "spark", color: "#B4532A", desc: "Quante sessioni lavorano e quante ti aspettano." },
];

export const pluginName = (id: PluginId) => PLUGINS.find((p) => p.id === id)!.name;
