// src/lib/types.ts — frontend and backend MUST match this exactly (Rust structs use serde camelCase)

export type Game = {
  id: string;
  title: string;
  source: "custom" | "lutris" | "drive";
  launchCmd: string;
  workingDir?: string;
  env?: Record<string, string>;
  useGamescope: boolean;
  gamescopeArgs?: string;
  art: {
    grid?: string;
    hero?: string;
    logo?: string;
    music?: string;
  }; // local file URLs
  playtimeMinutes: number;
  lastPlayed?: string; // ISO date
};

export type MediaApp = {
  id: string;
  name: string;
  launchCmd: string;
  icon?: string;
};

export type SystemStatus = {
  volume: number;
  muted: boolean;
  wifi: { connected: boolean; ssid?: string; strength?: number };
  battery?: { percent: number; charging: boolean };
  controller?: { connected: boolean; battery?: number; name: string };
};

export type NowPlaying = {
  title: string;
  artist?: string;
  art?: string;
  playing: boolean;
} | null;

export type WakeTheme = "cobalt" | "aurora" | "violet" | "ember";

export type Settings = {
  accentColor: string;
  soundVolume: number;
  steamGridDbKey?: string;
  startFullscreen: boolean;
  homeMusic: boolean;
  wakeTheme: WakeTheme;
  effects?: "system" | "full" | "reduced" | "off";
};

export type FoundGame = {
  title: string;
  path: string;
  suggestedCmd: string;
};

// Derived helper types for strict command/event typing (do not alter core contract types above)
export type NewGameInput = Omit<Game, "id" | "playtimeMinutes">;
export type MediaControlAction = "play" | "pause" | "next" | "prev";
export type PowerAction = "sleep" | "restart" | "shutdown" | "exitToDesktop";
export type ControllerButton =
  | "cross"
  | "circle"
  | "square"
  | "triangle"
  | "up"
  | "down"
  | "left"
  | "right"
  | "l1"
  | "r1"
  | "l2"
  | "r2"
  | "options"
  | "share"
  | "ps";

export type ControllerLink = "idle" | "searching" | "connecting" | "connected" | "keyboard" | "unpaired" | "unavailable";

export type TrackedGame = { id: string; mapped: boolean; waiting: boolean };

export type ConsolePlusEventMap = {
  "controller:link": ControllerLink;
  "game:overlay": boolean;
  "game:home": boolean;
  "game:recovered": TrackedGame;
  "game:waiting": string;
  "game:launch-ended": { id: string; closed: boolean };
  "game:started": { id: string };
  "game:exited": { id: string; sessionMinutes: number };
  "input:button": { button: ControllerButton; pressed: boolean };
  "system:status": SystemStatus;
  "media:nowPlaying": NowPlaying;
  "drive:gameFound": FoundGame;
  "deck:shown": boolean;
  "session:locked": boolean;
  "bluetooth:confirm": string;
  "display:expired": string;
  "desktop:notification": { id: number; app: string; title: string; body: string };
  "desktop:notification-closed": number;
};
