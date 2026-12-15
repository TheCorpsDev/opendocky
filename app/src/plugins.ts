import type { PluginId } from "./types";

export interface Plugin {
  id: PluginId;
  name: string;
  category: "Musica" | "Voce" | "Sviluppo" | "Sistema";
  /** Lo sfondo del riquadro col logo. */
  color: string;
  desc: string;
}

export const PLUGINS: Plugin[] = [
  { id: "spotify", name: "Spotify", category: "Musica", color: "#000000", desc: "Casuale, ripeti, mi piace, salti nel brano e playlist." },
  { id: "discord", name: "Discord", category: "Voce", color: "#5865F2", desc: "Muto, audio e webcam con le scorciatoie di Discord." },
  { id: "orbital", name: "Orbital", category: "Sviluppo", color: "#2346D6", desc: "PR, controlli falliti, Dependabot e task sul tasto." },
  { id: "claude", name: "Claude Code", category: "Sviluppo", color: "#D97757", desc: "Quante sessioni lavorano e quante ti aspettano." },
  { id: "windows", name: "Impostazioni di Windows", category: "Sistema", color: "#0078D4", desc: "Le pagine delle Impostazioni e il mixer del volume." },
];

export const pluginName = (id: PluginId) => PLUGINS.find((p) => p.id === id)!.name;
