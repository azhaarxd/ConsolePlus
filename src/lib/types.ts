// src/lib/types.ts — frontend and backend MUST match this exactly (Rust structs use serde camelCase)

export type Game = {
  id: string;
  title: string;
  source: GameSource;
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
  /** Emulated games: the console (`gba`, `ps2`…), emulator, and ROM file. */
  platform?: string;
  emulatorId?: string;
  romPath?: string;
  /** Cloud games: the service (`geforcenow`, `xcloud`, `luna`, `boosteroid`). */
  cloudService?: string;
  steamAppId?: number;
  raGameId?: number;
};

export type GameSource = "custom" | "lutris" | "drive" | "emulator" | "cloud" | "steam";

export type MediaApp = {
  id: string;
  name: string;
  launchCmd: string;
  icon?: string;
  /** "library" entries open Console+'s own video and music library. */
  kind?: "app" | "web" | "library";
  url?: string;
  /** Needs protected video (Widevine). */
  drm?: boolean;
  windowClass?: string;
  /** Remote mode types the controller's buttons into it as keys. */
  remoteKeys?: boolean;
};

export type SystemStatus = {
  volume: number;
  muted: boolean;
  wifi: { connected: boolean; ssid?: string; strength?: number };
  battery?: { percent: number; charging: boolean };
  controller?: { connected: boolean; battery?: number; name: string; family?: ControllerFamily };
};

export type NowPlaying = {
  title: string;
  artist?: string;
  art?: string;
  playing: boolean;
  /** The player's own name ("Spotify", "Console+"). */
  player?: string;
  /** Where playback was when this was sent, and the track's length. */
  positionMs?: number;
  lengthMs?: number;
  canSeek?: boolean;
} | null;

export type WakeTheme = "cobalt" | "aurora" | "violet" | "ember";

/** What Console+ is set up for; see `deck.setMode`. */
export type ConsoleMode = "gaming" | "entertainment" | "productivity";
export interface PowerProfiles {
  active: string;
  available: string[];
}

export type Settings = {
  accentColor: string;
  soundVolume: number;
  steamGridDbKey?: string;
  steamApiKey?: string | null;
  raUsername?: string | null;
  raApiKey?: string | null;
  startFullscreen: boolean;
  homeMusic: boolean;
  wakeTheme: WakeTheme;
  effects?: "system" | "full" | "reduced" | "off";
  mode?: ConsoleMode;
  buttonPrompts?: "auto" | ControllerFamily;
  confirmButton?: "auto" | "south" | "east";
  /** Percent, 100 to 150. */
  textScale?: number;
  highContrast?: boolean;
  lightweight?: boolean;
  /** MangoHud over games; per game where it differs. */
  perfOverlay?: OverlayPreset;
  perfOverlayGames?: Record<string, OverlayPreset>;
  /** Control Center layout, in order; absent means the default. */
  ccDock?: string[] | null;
  ccCards?: string[] | null;
  /** Library sources: installed Steam games, and ROMs for installed emulators. */
  librarySteam?: boolean;
  libraryEmulators?: boolean;
  /** ROM folders besides the usual ones. */
  romFolders?: string[];
  /** The emulator for each console, where chosen. */
  emulatorChoices?: Record<string, string>;
  /** The controller types keys into a focused media app while Console+ is hidden. */
  remoteMode?: boolean;
  /** The phone remote's web server. */
  phoneRemote?: boolean;
  /** The installed theme in use, or none for the built-in look. */
  theme?: string | null;
  /** Plugins turned on. */
  plugins?: string[];
  /** Marketplace catalogs (index.json addresses). */
  marketplaceCatalogs?: string[];
};

export type OverlayPreset = "off" | "fps" | "compact" | "full";

export type ControllerFamily = "playstation" | "xbox" | "nintendo" | "generic";

/** A gamepad SDL has no button layout for. */
export type UnmappedPad = { id: number; name: string; guid: string };
/** Raw input from an unmapped pad, in SDL mapping syntax (b3, h0.4, +a1, a2). */
export type RawPadInput = { id: number; input: string };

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
  "game:exited": { id: string; sessionMinutes: number; unlocks?: Achievement[] };
  "input:button": { button: ControllerButton; pressed: boolean };
  "controller:unmapped": UnmappedPad[];
  "controller:raw": RawPadInput;
  /** Desktop mode started (true) or ended (false), in the Console+ session. */
  "desktop:mode": boolean;
  "system:status": SystemStatus;
  "media:nowPlaying": NowPlaying;
  "remote:changed": null;
  "media:action": MediaControlAction | "toggle";
  "drive:gameFound": FoundGame;
  "deck:shown": boolean;
  "session:locked": boolean;
  "bluetooth:confirm": string;
  "display:expired": string;
  "desktop:notification": { id: number; app: string; title: string; body: string };
  "desktop:notification-closed": number;
  "apps:boxes": BoxesView;
  "apps:box-menu": string;
  "apps:box-closed": { name: string; opened: boolean };
  "polkit:request": PolkitRequest;
  "polkit:prompt": { cookie: string; text: string; echo: boolean };
  "polkit:message": { cookie: string; text: string; error: boolean };
  "polkit:done": { cookie: string; success: boolean };
  "osk:visible": boolean;
};

/** polkit asking for a password (or other PAM answer) before a privileged change. */
export interface PolkitRequest {
  cookie: string;
  actionId: string;
  /** What it's for, written by the program that asked. */
  message: string;
  iconName: string;
  /** The account whose password is asked for, and its full name. */
  user: string;
  userName: string;
}

/** How a desktop app's window sits in Console+: in a frame, full screen, snapped to one half
 *  of the screen, or (outside the Console+ session) back on the desktop as a normal window. */
export type BoxLayout = "boxed" | "full" | "left" | "right" | "desktop";
export interface AppBox {
  unit: string; appId: string; name: string; icon: string | null;
  /** The app's window, once it has opened one. */
  address: string | null;
  layout: BoxLayout;
}
export interface BoxesView {
  /** In the order they were opened. */
  boxes: AppBox[];
  /** Units on screen, the active one first; two when a pair is snapped side by side. */
  shown: string[];
}
export interface FrameRect { x: number; y: number; width: number; height: number }

export type TrophyRank = "platinum" | "gold" | "silver" | "bronze";
export interface Achievement {
  gameId: string | null;
  source: "console" | "steam" | "retro";
  id: string;
  title: string;
  description: string;
  rank: TrophyRank;
  unlocked: boolean;
  icon: string | null;
  rarityPct: number | null;
}
export interface DailyPlay { date: string; minutes: number }
export interface GameStats {
  totalMs: number;
  sessions: number;
  averageMs: number;
  longestMs: number;
  firstPlayed: string | null;
  lastPlayed: string | null;
  daily: DailyPlay[];
}
export interface ActivitySummary {
  totalMs: number;
  sessions: number;
  gamesPlayed: number;
  currentStreak: number;
  mostPlayed: { id: string; title: string; totalMs: number }[];
  daily: DailyPlay[];
}
