import type { Msg } from "./i18n";
import type { PluginId } from "./types";

export interface Plugin {
  id: PluginId;
  name: Msg;
  category: "Music" | "Voice" | "Development" | "Home" | "System";
  /** Lo sfondo del riquadro col logo. */
  color: string;
  desc: Msg;
}

export const PLUGINS: Plugin[] = [
  { id: "spotify", name: "Spotify", category: "Music", color: "#000000", desc: "Shuffle, repeat, like, jumps inside the track and playlists." },
  { id: "discord", name: "Discord", category: "Voice", color: "#5865F2", desc: "Mute, deafen and webcam with the Discord shortcuts." },
  { id: "orbital", name: "Orbital", category: "Development", color: "#2346D6", desc: "PRs, failed checks, Dependabot and tasks on a key." },
  { id: "claude", name: "Claude Code", category: "Development", color: "#D97757", desc: "How many sessions are working and how many are waiting for you." },
  { id: "tapo", name: "Tapo", category: "Home", color: "#FFFFFF", desc: "Turns your Tapo smart plugs on and off, on your home network." },
  { id: "windows", name: "Windows settings", category: "System", color: "#0078D4", desc: "The Settings pages and the volume mixer." },
];

export const pluginName = (id: PluginId) => PLUGINS.find((p) => p.id === id)!.name;
