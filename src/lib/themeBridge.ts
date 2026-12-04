// The host side of the bridge between Console+ and theme screens or plugin widgets
// (docs/THEMES.md, docs/PLUGINS.md; authors use marketplace/sdk/consoleplus-bridge.js).
//
// Screens and widgets are sandboxed frames with an opaque origin: they can't reach the app or
// its IPC. They send `{ consoleplus: 1, call, ...args }` with postMessage, and only the calls
// below exist. Messages are accepted only from the frame they came from, checked field by field,
// and limited to 30 a second.

/** The bridge version this build speaks. */
export const BRIDGE_API = 1;

export type BridgeOverlay = "control-center" | "search" | "settings" | "game-library" | "trophies";
export type BridgeSound = "move" | "select" | "back";

export type BridgeCall =
  | { call: "ready" }
  | { call: "launchGame"; id: string }
  | { call: "launchApp"; id: string }
  | { call: "openOverlay"; overlay: BridgeOverlay }
  | { call: "playSound"; sound: BridgeSound }
  | { call: "setFocusedGame"; id: string }
  /** Hands focus back to Console+ (the top bar). */
  | { call: "leave" };

/** Calls a plugin widget may make: it shows things; it doesn't drive the console. */
export const WIDGET_CALLS: ReadonlySet<BridgeCall["call"]> = new Set(["ready", "playSound"]);

export type BridgeGame = {
  id: string;
  title: string;
  grid?: string;
  hero?: string;
  logo?: string;
  playtimeMinutes: number;
  lastPlayed?: string;
  source?: string;
};

/** What a screen is told about the console. */
export type ScreenData = {
  games: BridgeGame[];
  focusedGameId?: string;
  apps: { id: string; name: string; icon?: string }[];
  clock: string;
  profileName: string;
  nowPlaying?: { title: string; artist?: string; art?: string; playing: boolean } | null;
};

export type HostMessage =
  | { type: "consoleplus:init"; api: number; kind: "screen"; screen: string; data: ScreenData }
  | { type: "consoleplus:init"; api: number; kind: "widget"; slot: string; clock: string }
  | { type: "consoleplus:update"; data: ScreenData }
  | { type: "consoleplus:clock"; clock: string }
  /** A controller button, while the frame has focus. */
  | { type: "consoleplus:input"; button: string }
  | { type: "consoleplus:focus"; focused: boolean };

const OVERLAYS: ReadonlySet<string> = new Set(["control-center", "search", "settings", "game-library", "trophies"]);
const SOUNDS: ReadonlySet<string> = new Set(["move", "select", "back"]);

const id = (value: unknown): string | null =>
  typeof value === "string" && value.length > 0 && value.length <= 200 ? value : null;

/** A message from a frame, if it is a well-formed bridge call. */
export function parseCall(data: unknown): BridgeCall | null {
  if (!data || typeof data !== "object") return null;
  const message = data as Record<string, unknown>;
  if (message.consoleplus !== BRIDGE_API || typeof message.call !== "string") return null;
  switch (message.call) {
    case "ready":
    case "leave":
      return { call: message.call };
    case "launchGame":
    case "launchApp":
    case "setFocusedGame": {
      const value = id(message.id);
      return value ? { call: message.call, id: value } : null;
    }
    case "openOverlay":
      return typeof message.overlay === "string" && OVERLAYS.has(message.overlay)
        ? { call: "openOverlay", overlay: message.overlay as BridgeOverlay }
        : null;
    case "playSound":
      return typeof message.sound === "string" && SOUNDS.has(message.sound)
        ? { call: "playSound", sound: message.sound as BridgeSound }
        : null;
    default:
      return null;
  }
}

/** Listens to one frame. Returns a function that stops listening. */
export function connectFrame(
  frame: HTMLIFrameElement,
  allowed: ReadonlySet<BridgeCall["call"]> | null,
  onCall: (call: BridgeCall) => void
): () => void {
  let windowStart = 0;
  let count = 0;
  const listener = (event: MessageEvent) => {
    if (!frame.contentWindow || event.source !== frame.contentWindow) return;
    const call = parseCall(event.data);
    if (!call || (allowed && !allowed.has(call.call))) return;
    const now = performance.now();
    if (now - windowStart > 1000) {
      windowStart = now;
      count = 0;
    }
    if (++count > 30) return;
    onCall(call);
  };
  window.addEventListener("message", listener);
  return () => window.removeEventListener("message", listener);
}

/**
 * Takes keyboard focus back when a frame gets it (a click inside), so the app keeps hearing the
 * keyboard; frames get their input through the bridge. Returns a function that stops.
 */
export function keepKeyboard(frame: HTMLIFrameElement): () => void {
  const onBlur = () =>
    setTimeout(() => {
      if (document.activeElement === frame) {
        frame.blur();
        window.focus();
      }
    });
  window.addEventListener("blur", onBlur);
  return () => window.removeEventListener("blur", onBlur);
}

/** Sends to a frame. Its origin is opaque, so the target can only be "*"; nothing secret is sent. */
export function sendToFrame(frame: HTMLIFrameElement | undefined, message: HostMessage): void {
  frame?.contentWindow?.postMessage(message, "*");
}
