// Types for consoleplus-bridge.js (Console+ bridge, API 1).

export type Button =
  | "cross" | "circle" | "square" | "triangle"
  | "up" | "down" | "left" | "right"
  | "l2" | "r2" | "options" | "share";

export type Game = {
  id: string;
  title: string;
  /** Art addresses; images load in a screen, but can't be fetched. */
  grid?: string;
  hero?: string;
  logo?: string;
  playtimeMinutes: number;
  /** ISO 8601. */
  lastPlayed?: string;
  source?: string;
};

export type ScreenData = {
  /** Most recently played first. */
  games: Game[];
  focusedGameId?: string;
  /** Desktop apps on the Apps screen; media apps on Home and Media. */
  apps: { id: string; name: string; icon?: string }[];
  /** The time as Console+ shows it, such as "9:41 PM". */
  clock: string;
  profileName: string;
  nowPlaying?: { title: string; artist?: string; art?: string; playing: boolean } | null;
};

export type InitMessage =
  | { type: "consoleplus:init"; api: number; kind: "screen"; screen: "home" | "media" | "apps"; data: ScreenData }
  | { type: "consoleplus:init"; api: number; kind: "widget"; slot: "home" | "control-center" | "media"; clock: string };

export type Events = {
  init: InitMessage;
  update: { type: "consoleplus:update"; data: ScreenData };
  clock: { type: "consoleplus:clock"; clock: string };
  /** Screens get every button except PS, L1 and R1 while they have focus; widgets get "cross" when selected. */
  input: { type: "consoleplus:input"; button: Button };
  focus: { type: "consoleplus:focus"; focused: boolean };
};

export type Overlay = "control-center" | "search" | "settings" | "game-library" | "trophies";

export interface ConsolePlusBridge {
  readonly api: 1;
  on<K extends keyof Events>(name: K, handler: (message: Events[K]) => void): () => void;
  ready(): void;
  /** Screens only (widgets can only call ready and playSound). */
  launchGame(id: string): void;
  launchApp(id: string): void;
  openOverlay(overlay: Overlay): void;
  playSound(sound: "move" | "select" | "back"): void;
  setFocusedGame(id: string): void;
  leave(): void;
}

declare global {
  interface Window {
    ConsolePlus: ConsolePlusBridge;
  }
  const ConsolePlus: ConsolePlusBridge;
}
