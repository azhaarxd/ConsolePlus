// The Control Center's dock items and cards, and their default arrangement.

import { deck } from "../../../state/deck.svelte";

export type DockId =
  | "home" | "switcher" | "notifications" | "gamebase" | "music" | "sound" | "mic"
  | "network" | "display" | "battery" | "performance" | "accessories" | "profile" | "mode" | "power";
export type CardId = "game" | "trophies" | "music" | "status" | "performance";
/** Not a dock item: the sheet Options opens. */
export type SheetId = Exclude<DockId, "home"> | "customise";

export const DOCK_LABELS: Record<DockId, string> = {
  home: "Home",
  switcher: "Switcher",
  notifications: "Notifications",
  gamebase: "Game Base",
  music: "Music",
  sound: "Sound",
  mic: "Mic",
  network: "Network",
  display: "Display",
  battery: "Battery",
  performance: "Performance",
  accessories: "Accessories",
  profile: "Profile",
  mode: "Mode",
  power: "Power",
};

export const CARD_LABELS: Record<CardId, string> = {
  game: "Game Activity",
  trophies: "Trophy Tracker",
  music: "Music",
  status: "Console Status",
  performance: "Performance",
};

export const FIXED_DOCK: DockId[] = ["home", "power"];

/** The default dock; Battery only where there is one. */
export function defaultDock(): DockId[] {
  return [
    "home", "switcher", "notifications", "gamebase", "music", "sound", "mic", "network", "display",
    ...(deck.systemStatus.battery ? (["battery"] as DockId[]) : []),
    "accessories", "profile", "mode", "power",
  ];
}

export function defaultCards(): CardId[] {
  return ["game", "trophies", "music", "status"];
}

/** Options for the Customise sheet's title, and sheets opened from cards. */
export const SHEET_LABELS: Record<SheetId, string> = {
  ...(Object.fromEntries(Object.entries(DOCK_LABELS).filter(([id]) => id !== "home")) as Record<Exclude<DockId, "home">, string>),
  customise: "Customise Control Center",
};
