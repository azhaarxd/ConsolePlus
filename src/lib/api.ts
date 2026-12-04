// SOLE gateway between Console+ UI and the Rust Tauri backend.
// No component may call @tauri-apps/api invoke() or listen() directly.

import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  Achievement, ActivitySummary, GameStats,
  ControllerFamily,
  ControllerLink,
  UnmappedPad,
  FoundGame,
  Game,
  MediaApp,
  MediaControlAction,
  NewGameInput,
  NowPlaying,
  OverlayPreset,
  BoxLayout,
  BoxesView,
  FrameRect,
  PowerProfiles,
  ConsolePlusEventMap,
  PowerAction,
  Settings,
  SystemStatus,
  TrackedGame,
} from "./types";

import { seedSessions, mockActivity, mockGameStats, mockMilestones, recordMockSession } from "./mockStatistics";

async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (error) {
    if (typeof error === "object" && error !== null && "message" in error) {
      throw new Error(String(error.message), { cause: error });
    }
    if (typeof error === "string") throw new Error(error);
    throw error;
  }
}

export const IS_MOCK =
  import.meta.env.VITE_MOCK === "1" || import.meta.env.VITE_MOCK === "true" ||
  (typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window));

// ---------------------------------------------------------------------------
// Mock Data & Event Bus (used only when VITE_MOCK=1)
// ---------------------------------------------------------------------------

type Listener<T> = (payload: T) => void;
const mockListeners = new Map<keyof ConsolePlusEventMap, Set<Listener<unknown>>>();

function emitMock<K extends keyof ConsolePlusEventMap>(
  event: K,
  payload: ConsolePlusEventMap[K]
): void {
  const set = mockListeners.get(event);
  if (!set) return;
  for (const fn of set) {
    (fn as Listener<ConsolePlusEventMap[K]>)(payload);
  }
}

const hoursAgoIso = (hours: number): string =>
  new Date(Date.now() - hours * 3600 * 1000).toISOString();

const MOCK_ART_POOL = [
  {
    grid: "/mock-art/starfall-grid.svg",
    hero: "/mock-art/starfall-hero.svg",
    logo: "/mock-art/starfall-logo.svg",
  },
  {
    grid: "/mock-art/aether-grid.svg",
    hero: "/mock-art/aether-hero.svg",
    logo: "/mock-art/aether-logo.svg",
  },
  {
    grid: "/mock-art/velocity-grid.svg",
    hero: "/mock-art/velocity-hero.svg",
    logo: "/mock-art/velocity-logo.svg",
  },
];

// These fixtures only populate the browser preview. Desktop games come from the native library.
const previewLibrary = [
  { id: "astro", title: "ASTRO’s PLAYROOM", minutes: 95, hoursAgo: 3 },
  { id: "miles", title: "Marvel’s Spider-Man: Miles Morales", minutes: 530, hoursAgo: 22 },
  { id: "souls", title: "Demon’s Souls", minutes: 915, hoursAgo: 74 },
  { id: "jak", title: "Jak II", minutes: 68, hoursAgo: 148 },
  { id: "san-andreas", title: "Grand Theft Auto: San Andreas", minutes: 110, hoursAgo: 250 },
  { id: "stardust", title: "Super Stardust™ Ultra", minutes: 55, hoursAgo: 310 },
];
let mockGames: Game[] = previewLibrary.map(({ id, title, minutes, hoursAgo }): Game => ({
  id, title, source: "custom", launchCmd: "preview " + id, useGamescope: false,
  art: {
    grid: "/console/" + id + "-cover.webp",
    hero: id === "astro" ? "/console/adventure.webp" : "/console/" + id + "-scene.webp",
  },
  lastPlayed: hoursAgoIso(hoursAgo), playtimeMinutes: minutes,
})).concat([
  {
    id: "emu-5f1c0de2a9b47e31", title: "Metroid Fusion", source: "emulator",
    launchCmd: "mgba-qt -f '/home/you/ROMs/gba/Metroid Fusion (USA).gba'", useGamescope: false, art: {},
    playtimeMinutes: 42, lastPlayed: hoursAgoIso(400), platform: "gba", emulatorId: "mgba",
    romPath: "/home/you/ROMs/gba/Metroid Fusion (USA).gba",
  },
  {
    id: "cloud-preview", title: "Halo Infinite", source: "cloud",
    launchCmd: "chromium --app=https://www.xbox.com/play/games/halo-infinite/9PP5G1F0C2B6", useGamescope: false,
    art: {}, playtimeMinutes: 0, cloudService: "xcloud",
  },
]);

if (IS_MOCK) seedSessions(mockGames);
let mockSessionStart = 0;

export async function get_game_stats(id: string): Promise<GameStats> {
  if (IS_MOCK) {
    const game = mockGames.find(g => g.id === id);
    if (!game) throw new Error("Game no longer in the library.");
    return mockGameStats(game);
  }
  return invoke("get_game_stats", { id });
}

export async function get_activity_summary(): Promise<ActivitySummary> {
  return IS_MOCK ? mockActivity(mockGames) : invoke("get_activity_summary");
}

export async function set_ra_game_id(id: string, raId: number | null): Promise<Game> {
  if (IS_MOCK) {
    const game = mockGames.find(g => g.id === id && g.source === "emulator");
    if (!game) throw new Error("Choose an emulated game.");
    game.raGameId = raId ?? undefined;
    return structuredClone(game);
  }
  return invoke("set_ra_game_id", { id, raId });
}

export async function get_achievements(): Promise<Achievement[]> {
  return IS_MOCK ? mockMilestones(mockGames) : invoke("get_achievements");
}

export async function sync_achievements(automatic = false): Promise<string> {
  if (IS_MOCK) return automatic ? "" : "Browser preview uses local session fixtures. Provider sync is available on desktop.";
  return invoke("sync_achievements", { automatic });
}

const mockMediaApps: MediaApp[] = [
  {
    id: "spotify",
    name: "Spotify",
    launchCmd: "flatpak run com.spotify.Client",
    icon: "/mock-art/media-spotify.svg",
  },
  {
    id: "youtube",
    name: "YouTube",
    launchCmd: "chromium --kiosk --app=https://www.youtube.com/tv",
    icon: "/mock-art/media-youtube.svg",
    kind: "web",
    url: "https://www.youtube.com/tv",
    windowClass: "consoleplus-youtube",
    remoteKeys: true,
  },
  {
    id: "netflix",
    name: "Netflix",
    launchCmd: "chromium --kiosk --app=https://www.netflix.com/browse",
    kind: "web",
    url: "https://www.netflix.com/browse",
    drm: true,
    windowClass: "consoleplus-netflix",
    remoteKeys: true,
  },
  {
    id: "jellyfin",
    name: "Jellyfin Cinema",
    launchCmd: "flatpak run org.jellyfin.JellyfinMediaPlayer",
    icon: "/mock-art/media-jellyfin.svg",
  },
  {
    id: "moonlight",
    name: "Moonlight Stream",
    launchCmd: "moonlight-qt",
    icon: "/mock-art/media-moonlight.svg",
  },
];

const mockTracks: NonNullable<NowPlaying>[] = [
  {
    title: "Stratosphere Pulse",
    artist: "Kairo & The Synth Collective",
    art: "/mock-art/album-stratosphere.svg",
    playing: true,
    player: "Spotify",
    positionMs: 42000,
    lengthMs: 214000,
    canSeek: true,
  },
  {
    title: "Midnight Over Neo-Kyoto",
    artist: "Nori Takahashi",
    art: "/mock-art/album-kyoto.svg",
    playing: true,
    player: "Spotify",
    positionMs: 42000,
    lengthMs: 251000,
    canSeek: true,
  },
  {
    title: "Glass Cathedral",
    artist: "Vespera",
    art: "/mock-art/album-cathedral.svg",
    playing: true,
    player: "Spotify",
    positionMs: 42000,
    lengthMs: 198000,
    canSeek: true,
  },
];

let mockTrackIndex = 0;
let mockNowPlaying: NowPlaying = { ...mockTracks[0] };

let mockSystemStatus: SystemStatus = {
  volume: 72,
  muted: false,
  wifi: { connected: true, ssid: "HyprDeck-5G", strength: 88 },
  battery: { percent: 84, charging: true },
  controller: {
    connected: true, battery: 78, name: "Dual Wireless Controller",
    // The preview can stand in for other pads: localStorage "consoleplus.mock.family".
    family: ((typeof localStorage !== "undefined" && localStorage.getItem("consoleplus.mock.family")) || "playstation") as ControllerFamily,
  },
};

/** The catalog Console+ starts with (themes.rs DEFAULT_CATALOG). */
const DEFAULT_CATALOG = "https://raw.githubusercontent.com/azhaarxd/ConsolePlus/main/marketplace/index.json";

const DEFAULT_SETTINGS: Settings = {
  marketplaceCatalogs: [DEFAULT_CATALOG],
  accentColor: "#0070d1",
  soundVolume: 75,
  steamGridDbKey: "",
  startFullscreen: true,
  homeMusic: true,
  wakeTheme: "cobalt",
};

function loadMockSettings(): Settings {
  if (typeof localStorage === "undefined") return { ...DEFAULT_SETTINGS };
  try {
    const raw = localStorage.getItem("consoleplus.mock.settings");
    if (!raw) return { ...DEFAULT_SETTINGS };
    return { ...DEFAULT_SETTINGS, ...JSON.parse(raw) };
  } catch {
    return { ...DEFAULT_SETTINGS };
  }
}

let mockSettings: Settings = loadMockSettings();
let mockRunningGameId: string | null = null;
let mockStatusInterval: ReturnType<typeof setInterval> | null = null;
let mockDiscoveryTimeout: ReturnType<typeof setTimeout> | null = null;
let mockDiscoveredOnce = false;

const MOCK_DISCOVERY_CANDIDATES: FoundGame[] = [
  {
    title: "Starfall Odyssey",
    path: "/mnt/nvme1/Games/StarfallOdyssey",
    suggestedCmd: "/mnt/nvme1/Games/StarfallOdyssey/Starfall.x86_64",
  },
  {
    title: "Hyperion Protocol",
    path: "/mnt/nvme1/Games/HyperionProtocol",
    suggestedCmd: "/mnt/nvme1/Games/HyperionProtocol/bin/hyperion",
  },
];
let mockDiscoveryIdx = 0;

function startMockTimers(): void {
  if (!IS_MOCK || mockRunningGameId) return;
  if (!mockStatusInterval) {
    mockStatusInterval = setInterval(() => {
      if (mockRunningGameId) return;
      const delta = Math.random() > 0.5 ? 1 : -1;
      const strength = Math.max(
        68,
        Math.min(98, (mockSystemStatus.wifi.strength ?? 85) + delta * 2)
      );
      const battPct = mockSystemStatus.battery
        ? Math.max(15, Math.min(100, mockSystemStatus.battery.percent + (mockSystemStatus.battery.charging ? 1 : 0)))
        : 84;
      mockSystemStatus = {
        ...mockSystemStatus,
        wifi: { ...mockSystemStatus.wifi, strength },
        battery: mockSystemStatus.battery
          ? { ...mockSystemStatus.battery, percent: battPct }
          : undefined,
      };
      emitMock("system:status", structuredClone(mockSystemStatus));
    }, 9000);
  }

  if (!mockDiscoveredOnce && !mockDiscoveryTimeout) {
    mockDiscoveryTimeout = setTimeout(() => {
      mockDiscoveryTimeout = null;
      if (mockRunningGameId) return;
      mockDiscoveredOnce = true;
      const candidate = MOCK_DISCOVERY_CANDIDATES[mockDiscoveryIdx % MOCK_DISCOVERY_CANDIDATES.length];
      mockDiscoveryIdx += 1;
      emitMock("drive:gameFound", { ...candidate });
    }, 5200);
  }
}

function stopMockTimers(): void {
  if (mockStatusInterval) {
    clearInterval(mockStatusInterval);
    mockStatusInterval = null;
  }
  if (mockDiscoveryTimeout) {
    clearTimeout(mockDiscoveryTimeout);
    mockDiscoveryTimeout = null;
  }
}

// ---------------------------------------------------------------------------
// SHARED CONTRACT — Commands (invoke)
// ---------------------------------------------------------------------------

export async function get_games(): Promise<Game[]> {
  if (IS_MOCK) {
    return structuredClone(mockGames);
  }
  return invoke<Game[]>("get_games");
}

export async function add_game(game: NewGameInput): Promise<Game> {
  if (IS_MOCK) {
    const slug = game.title
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "");
    const hasArt = Boolean(game.art?.grid || game.art?.hero);
    const created: Game = {
      ...structuredClone(game),
      id: `${slug || "game"}-${Date.now().toString(36)}`,
      art: hasArt
        ? { ...game.art }
        : {
            grid: "/mock-art/starfall-grid.svg",
            hero: "/mock-art/starfall-hero.svg",
            logo: "/mock-art/starfall-logo.svg",
          },
      playtimeMinutes: 0,
    };
    mockGames = [created, ...mockGames];
    return structuredClone(created);
  }
  return invoke<Game>("add_game", { game });
}

export async function update_game(game: Game): Promise<Game> {
  if (IS_MOCK) {
    mockGames = mockGames.map((g) => (g.id === game.id ? structuredClone(game) : g));
    return structuredClone(game);
  }
  return invoke<Game>("update_game", { game });
}

export async function remove_game(id: string): Promise<void> {
  if (IS_MOCK) {
    mockGames = mockGames.filter((g) => g.id !== id);
    return;
  }
  return invoke<void>("remove_game", { id });
}

export async function get_controller_link(): Promise<ControllerLink> {
  return IS_MOCK ? "connected" : invoke<ControllerLink>("get_controller_link");
}

export async function resume_game(): Promise<void> {
  if (!IS_MOCK) await invoke<void>("resume_game");
}

export async function close_game(): Promise<void> {
  if (IS_MOCK) {
    simulate_mock_game_exit();
    return;
  }
  return invoke<void>("close_game");
}

export async function launch_game(id: string, keyboard: boolean): Promise<void> {
  if (IS_MOCK) {
    mockRunningGameId = id;
    mockSessionStart = Date.now();
    stopMockTimers();
    setTimeout(() => {
      if (mockRunningGameId === id) {
        mockSessionStart = Date.now();
        emitMock("game:started", { id });
      }
    }, 2250);
    return;
  }
  return invoke<void>("launch_game", { id, keyboard });
}

/** The removable drive a game is installed on, and whether it is mounted now. */
export interface GameDrive {
  label: string;
  mountPoint: string;
  connected: boolean;
}

// Browser preview: San Andreas lives on an unplugged drive that "connects" 7s after
// the game is first launched, so both the connect prompt and the launch notice show.
let mockDriveAskedAt = 0;

export async function game_drive(id: string): Promise<GameDrive | null> {
  if (IS_MOCK) {
    if (id !== "san-andreas") return null;
    mockDriveAskedAt ||= Date.now();
    return { label: "MyDrive", mountPoint: "/run/media/player/MyDrive", connected: Date.now() - mockDriveAskedAt > 7000 };
  }
  return invoke<GameDrive | null>("game_drive", { id });
}

export async function fetch_art(id: string): Promise<Game> {
  if (IS_MOCK) {
    const idx = Math.abs(id.length) % MOCK_ART_POOL.length;
    const art = MOCK_ART_POOL[idx];
    let updated: Game | undefined;
    mockGames = mockGames.map((g) => {
      if (g.id !== id) return g;
      updated = { ...g, art: { ...art } };
      return updated;
    });
    if (!updated) {
      throw new Error(`Game not found: ${id}`);
    }
    return structuredClone(updated);
  }
  return invoke<Game>("fetch_art", { id });
}

export async function get_media_apps(): Promise<MediaApp[]> {
  if (IS_MOCK) {
    return structuredClone(mockMediaApps);
  }
  return invoke<MediaApp[]>("get_media_apps");
}

export async function launch_media_app(id: string): Promise<void> {
  if (IS_MOCK) {
    if (id === "spotify" && mockNowPlaying) {
      mockNowPlaying = { ...mockNowPlaying, playing: true };
      emitMock("media:nowPlaying", structuredClone(mockNowPlaying));
    }
    return;
  }
  return invoke<void>("launch_media_app", { id });
}

export async function get_system_status(): Promise<SystemStatus> {
  if (IS_MOCK) {
    return structuredClone(mockSystemStatus);
  }
  return invoke<SystemStatus>("get_system_status");
}

export async function set_volume(value: number): Promise<void> {
  const clamped = Math.max(0, Math.min(100, Math.round(value)));
  if (IS_MOCK) {
    mockSystemStatus = {
      ...mockSystemStatus,
      volume: clamped,
      muted: clamped === 0,
    };
    emitMock("system:status", structuredClone(mockSystemStatus));
    return;
  }
  return invoke<void>("set_volume", { value: clamped });
}

export async function media_control(action: MediaControlAction): Promise<void> {
  if (IS_MOCK) {
    if (!mockNowPlaying) {
      mockNowPlaying = { ...mockTracks[0], playing: true };
    } else if (action === "play") {
      mockNowPlaying = { ...mockNowPlaying, playing: true };
    } else if (action === "pause") {
      mockNowPlaying = { ...mockNowPlaying, playing: false };
    } else if (action === "next") {
      mockTrackIndex = (mockTrackIndex + 1) % mockTracks.length;
      mockNowPlaying = { ...mockTracks[mockTrackIndex], playing: true };
    } else if (action === "prev") {
      mockTrackIndex = (mockTrackIndex - 1 + mockTracks.length) % mockTracks.length;
      mockNowPlaying = { ...mockTracks[mockTrackIndex], playing: true };
    }
    emitMock("media:nowPlaying", structuredClone(mockNowPlaying));
    return;
  }
  return invoke<void>("media_control", { action });
}

export async function is_console_session(): Promise<boolean> {
  // The preview acts as the Console+ session with localStorage consoleplus.mock.console = "1".
  if (IS_MOCK) return typeof localStorage !== "undefined" && localStorage.getItem("consoleplus.mock.console") === "1";
  return invoke<boolean>("is_console_session");
}

export async function is_window_shown(): Promise<boolean> {
  return IS_MOCK ? true : invoke<boolean>("is_window_shown");
}

export async function set_cursor_hidden(hidden: boolean): Promise<void> {
  if (!IS_MOCK) await invoke<void>("set_cursor_hidden", { hidden });
}

export async function power_action(action: PowerAction): Promise<void> {
  if (IS_MOCK) {
    console.info(`[Console+ Mock] power_action("${action}") invoked`);
    return;
  }
  return invoke<void>("power_action", { action });
}

export async function get_settings(): Promise<Settings> {
  if (IS_MOCK) {
    return structuredClone(mockSettings);
  }
  return invoke<Settings>("get_settings");
}

export async function save_settings(s: Settings): Promise<void> {
  if (IS_MOCK) {
    mockSettings = structuredClone(s);
    if (typeof localStorage !== "undefined") {
      try {
        localStorage.setItem("consoleplus.mock.settings", JSON.stringify(mockSettings));
      } catch {
        // Ignore storage quota errors
      }
    }
    return;
  }
  return invoke<void>("save_settings", { s });
}

export const get_store_featured = (): Promise<unknown> =>
  invoke<unknown>("get_store_featured");
export const search_store_games = (term: string): Promise<unknown> =>
  invoke<unknown>("search_store_games", { term });
export const get_store_game_details = (app_id: string): Promise<unknown> =>
  invoke<unknown>("get_store_game_details", { appId: app_id });
export const get_store_deals = (): Promise<unknown> =>
  invoke<unknown>("get_store_deals");
export const get_store_vendor_list = (): Promise<unknown> =>
  invoke<unknown>("get_store_vendor_list");
export const get_store_price_comparison = (game_id: string): Promise<unknown> =>
  invoke<unknown>("get_store_price_comparison", { gameId: game_id });
export const cache_store_image = (url: string): Promise<string> =>
  invoke<string>("cache_store_image", { url });
export const resolve_cached_store_images = (urls: string[]): Promise<Record<string, string>> =>
  invoke<Record<string, string>>("resolve_cached_store_images", { urls });
export const get_store_wishlist = (): Promise<string[]> =>
  invoke<string[]>("get_store_wishlist");
export const toggle_store_wishlist = (app_id: string): Promise<string[]> =>
  invoke<string[]>("toggle_store_wishlist", { appId: app_id });
export const open_store_url = (url: string): Promise<void> =>
  invoke<void>("open_store_url", { url });

// ---------------------------------------------------------------------------
// SHARED CONTRACT — Events (listen)
// ---------------------------------------------------------------------------

export async function listen_event<K extends keyof ConsolePlusEventMap>(
  event: K,
  handler: (payload: ConsolePlusEventMap[K]) => void
): Promise<() => void> {
  if (IS_MOCK) {
    let set = mockListeners.get(event);
    if (!set) {
      set = new Set();
      mockListeners.set(event, set);
    }
    const fn = handler as Listener<unknown>;
    set.add(fn);

    // Push initial NowPlaying snapshot when subscribing in mock mode
    if (event === "media:nowPlaying" && mockNowPlaying) {
      queueMicrotask(() => {
        if (set?.has(fn) && mockNowPlaying) {
          (handler as Listener<NowPlaying>)(structuredClone(mockNowPlaying));
        }
      });
    }

    return () => {
      set?.delete(fn);
    };
  }

  const unlisten = await listen<ConsolePlusEventMap[K]>(event, (ev) => {
    handler(ev.payload);
  });
  return unlisten;
}

// ---------------------------------------------------------------------------
// Mock Simulation Lifecycle Helpers (no-op when VITE_MOCK !== "1")
// ---------------------------------------------------------------------------

export function activate_mock_home_events(): void {
  if (!IS_MOCK) return;
  startMockTimers();
}

export function simulate_mock_game_exit(): void {
  if (!IS_MOCK || !mockRunningGameId) return;
  const id = mockRunningGameId;
  const before = new Set(mockMilestones(mockGames).filter(a => a.unlocked).map(a => JSON.stringify([a.gameId,a.id])));
  const end = Date.now();
  recordMockSession(id, mockSessionStart, end);
  const game = mockGames.find(g => g.id === id);
  const sessionMinutes = game ? Math.floor(mockGameStats(game).totalMs / 60000) - game.playtimeMinutes : 0;
  mockRunningGameId = null;
  mockGames = mockGames.map((g) =>
    g.id === id
      ? {
          ...g,
          playtimeMinutes: g.playtimeMinutes + sessionMinutes,
          lastPlayed: new Date().toISOString(),
        }
      : g
  );
  const unlocks = mockMilestones(mockGames).filter(a => a.unlocked && !before.has(JSON.stringify([a.gameId,a.id])));
  emitMock("game:exited", { id, sessionMinutes, unlocks });
  startMockTimers();
}

export function simulate_mock_drive_scan(): void {
  if (!IS_MOCK) return;
  const candidate =
    MOCK_DISCOVERY_CANDIDATES[mockDiscoveryIdx % MOCK_DISCOVERY_CANDIDATES.length];
  mockDiscoveryIdx += 1;
  emitMock("drive:gameFound", { ...candidate });
}

export interface AudioDevice { id: number; name: string; selected: boolean }
export interface AudioState { outputs: AudioDevice[]; inputs: AudioDevice[]; micMuted: boolean | null }
const mockAudio: AudioState = {
  outputs: [{ id: 1, name: "Speakers", selected: true }, { id: 2, name: "Headphones", selected: false }],
  inputs: [{ id: 3, name: "Microphone", selected: true }],
  micMuted: false,
};
export const audio_state = (): Promise<AudioState> =>
  IS_MOCK ? Promise.resolve(structuredClone(mockAudio)) : invoke("audio_state");

export async function select_audio(id: number, input: boolean): Promise<AudioState> {
  if (!IS_MOCK) return invoke("select_audio", { id, input });
  for (const device of input ? mockAudio.inputs : mockAudio.outputs) device.selected = device.id === id;
  return audio_state();
}

export async function mute_microphone(muted: boolean): Promise<AudioState> {
  if (!IS_MOCK) return invoke("mute_microphone", { muted });
  mockAudio.micMuted = muted;
  return audio_state();
}

export interface AccessPoint {
  ssid: string;
  bssid: string;
  security: string;
  signal: number;
  active: boolean;
}

export interface NetworkState {
  accessPoints: AccessPoint[];
  saved: { id: string; name: string }[];
}

type NetworkConnection = { kind: "saved"; id: string } | { kind: "personal"; bssid: string; password: string };
const mockNetwork: NetworkState = {
  accessPoints: [{ ssid: "Studio Wi-Fi", bssid: "00:00:00:00:00:01", security: "WPA2", signal: 94, active: false }],
  saved: [{ id: "studio", name: "Studio Wi-Fi" }],
};

export const network_state = (scan: boolean): Promise<NetworkState> =>
  IS_MOCK ? Promise.resolve(structuredClone(mockNetwork)) : invoke("network_state", { scan });

export async function connect_network(connection: NetworkConnection): Promise<NetworkState> {
  if (!IS_MOCK) return invoke("connect_network", { connection });
  if (connection.kind === "personal" && connection.password !== "consoleplus-preview") {
    throw new Error("Wi-Fi activation failed. Check the password and signal, then try again.");
  }
  mockNetwork.accessPoints[0].active = true;
  return network_state(false);
}

export type BluetoothKind = "controller" | "audio" | "keyboard" | "mouse" | "phone" | "computer" | "other";
export interface BluetoothDevice { path: string; name: string; kind: BluetoothKind; paired: boolean; connected: boolean; wakeAllowed?: boolean }
const mockBluetooth: BluetoothDevice[] = [
  { path: "/preview/controller", name: "Wireless Controller", kind: "controller", paired: false, connected: false },
  { path: "/preview/headphones", name: "WH-1000XM4", kind: "audio", paired: true, connected: true },
  { path: "/preview/keyboard", name: "MX Keys", kind: "keyboard", paired: true, connected: false },
];
let mockPair: ((allow: boolean) => void) | undefined;
export const bluetooth_state = (scan: boolean): Promise<BluetoothDevice[]> =>
  IS_MOCK ? Promise.resolve(structuredClone(mockBluetooth)) : invoke("bluetooth_state", { scan });

export async function connect_bluetooth(path: string): Promise<BluetoothDevice[]> {
  if (!IS_MOCK) return invoke("connect_bluetooth", { path });
  if (!mockBluetooth[0].paired) {
    const accepted = await new Promise<boolean>((resolve) => {
      mockPair = resolve;
      emitMock("bluetooth:confirm", "Confirm that the other device displays 421608.");
    });
    if (!accepted) throw new Error("Pairing declined.");
  }
  Object.assign(mockBluetooth.find((device) => device.path === path) ?? mockBluetooth[0], { paired: true, connected: true, wakeAllowed: true });
  return bluetooth_state(false);
}
export async function disconnect_bluetooth(path: string): Promise<BluetoothDevice[]> {
  if (!IS_MOCK) return invoke("disconnect_bluetooth", { path });
  Object.assign(mockBluetooth.find((device) => device.path === path) ?? {}, { connected: false });
  return bluetooth_state(false);
}
export async function forget_bluetooth(path: string): Promise<BluetoothDevice[]> {
  if (!IS_MOCK) return invoke("forget_bluetooth", { path });
  const index = mockBluetooth.findIndex((device) => device.path === path);
  if (index >= 0) mockBluetooth.splice(index, 1);
  return bluetooth_state(false);
}

export async function confirm_bluetooth(allow: boolean): Promise<void> {
  if (!IS_MOCK) return invoke("confirm_bluetooth", { allow });
  mockPair?.(allow);
  mockPair = undefined;
}

export type AppGroup = "internet" | "media" | "games" | "creative" | "productivity" | "utilities";
export interface DesktopApp {
  id: string; name: string; description: string | null; keywords: string[];
  group: AppGroup; icon: string | null; wmClass: string | null;
}
const mockApp = (id: string, name: string, group: AppGroup, icon: string | null, description: string | null = null): DesktopApp =>
  ({ id, name, group, icon, description, keywords: [], wmClass: null });
const MOCK_DESKTOP_APPS: DesktopApp[] = [
  mockApp("org.mozilla.firefox.desktop", "Firefox", "internet", null, "Browse the web"),
  mockApp("discord.desktop", "Discord", "internet", null, "Voice and text chat"),
  mockApp("org.videolan.VLC.desktop", "VLC media player", "media", "/mock-art/media-jellyfin.svg", "Play videos and music"),
  mockApp("spotify.desktop", "Spotify", "media", "/mock-art/media-spotify.svg", "Music for everyone"),
  mockApp("net.lutris.Lutris.desktop", "Lutris", "games", null, "Video game preservation platform"),
  mockApp("org.DolphinEmu.dolphin-emu.desktop", "Dolphin Emulator", "games", null, "GameCube and Wii emulator"),
  mockApp("org.kde.krita.desktop", "Krita", "creative", null, "Digital painting"),
  mockApp("libreoffice-writer.desktop", "LibreOffice Writer", "productivity", null, "Create and edit documents"),
  mockApp("code.desktop", "Visual Studio Code", "productivity", null, "Code editing"),
  mockApp("thunar.desktop", "Files", "utilities", null, "Browse the file system"),
  mockApp("org.gnome.Calculator.desktop", "Calculator", "utilities", null, "Perform calculations"),
  mockApp("pavucontrol.desktop", "Volume Control", "utilities", null, "Adjust volume levels"),
];
export interface DesktopWindow { address: string; title: string; class: string; xwayland: boolean }
export interface Display {
  name: string; description: string; width: number; height: number; refreshRate: number;
  x: number; y: number; scale: number; availableModes: string[];
}
export interface DisplayChange { name: string; mode: string; x: number; y: number; scale: number }
export const desktop_apps = (): Promise<DesktopApp[]> => IS_MOCK
  ? Promise.resolve(structuredClone(MOCK_DESKTOP_APPS)) : invoke("desktop_apps");
export const desktop_windows = (): Promise<DesktopWindow[]> => IS_MOCK
  ? Promise.resolve([{ address: "0x1", title: "Home folder", class: "Files", xwayland: false }]) : invoke("desktop_windows");
export const launch_desktop_app = (id: string, layout?: BoxLayout): Promise<void> => IS_MOCK
  ? mockOpenBox(id, layout ?? "boxed") : invoke("launch_desktop_app", { id, layout });

// App boxes. The mock keeps the same rules as boxes.rs, so the frame can be tried in a browser.
let mockBoxes: BoxesView = { boxes: [], shown: [] };
let mockBoxSeq = 0;
function mockBoxGroup(unit: string): string[] {
  const entry = mockBoxes.boxes.find((box) => box.unit === unit);
  const side = entry?.layout === "left" ? "right" : entry?.layout === "right" ? "left" : null;
  const partner = side ? [...mockBoxes.boxes].reverse().find((box) => box.unit !== unit && box.layout === side) : undefined;
  return partner ? [unit, partner.unit] : [unit];
}
function mockShowBox(unit: string): Promise<void> {
  const entry = mockBoxes.boxes.find((box) => box.unit === unit);
  if (!entry) return Promise.reject(new Error("This app has closed."));
  if (entry.layout === "desktop") entry.layout = "boxed";
  mockBoxes = { boxes: [...mockBoxes.boxes], shown: mockBoxGroup(unit) };
  emitMock("apps:boxes", structuredClone(mockBoxes));
  return Promise.resolve();
}
function mockOpenBox(id: string, layout: BoxLayout): Promise<void> {
  const app = MOCK_DESKTOP_APPS.find((entry) => entry.id === id);
  if (!app) return Promise.reject(new Error("This desktop app is unavailable."));
  const lone = mockBoxes.shown.length === 1 ? mockBoxes.boxes.find((box) => box.unit === mockBoxes.shown[0]) : undefined;
  const side = lone?.layout === "left" ? "right" : lone?.layout === "right" ? "left" : null;
  const unit = `consoleplus-app-mock-${++mockBoxSeq}.service`;
  mockBoxes.boxes.push({ unit, appId: id, name: app.name, icon: app.icon, address: null, layout: side ?? layout });
  setTimeout(() => {
    const entry = mockBoxes.boxes.find((box) => box.unit === unit);
    if (!entry) return;
    entry.address = `0x${mockBoxSeq}f00`;
    emitMock("apps:boxes", structuredClone(mockBoxes));
  }, 900);
  return mockShowBox(unit);
}
let mockPowerProfile = "balanced";
export const power_profiles = (): Promise<PowerProfiles | null> => IS_MOCK
  ? Promise.resolve({ active: mockPowerProfile, available: ["power-saver", "balanced", "performance"] })
  : invoke("power_profiles");
export async function set_power_profile(profile: string): Promise<void> {
  if (!IS_MOCK) return invoke("set_power_profile", { profile });
  mockPowerProfile = profile;
}

export const app_boxes = (): Promise<BoxesView> => IS_MOCK
  ? Promise.resolve(structuredClone(mockBoxes)) : invoke("app_boxes");
export const set_app_box_frame = (layout: BoxLayout, frame: FrameRect): Promise<void> => IS_MOCK
  ? Promise.resolve() : invoke("set_app_box_frame", { layout, frame });
export async function set_app_box_layout(unit: string, layout: BoxLayout): Promise<void> {
  if (!IS_MOCK) return invoke("set_app_box_layout", { unit, layout });
  const partner = mockBoxGroup(unit)[1];
  if (partner && layout !== "left" && layout !== "right") {
    mockBoxes.boxes.find((box) => box.unit === partner)!.layout = "boxed";
  }
  const entry = mockBoxes.boxes.find((box) => box.unit === unit);
  if (!entry) throw new Error("This app has closed.");
  entry.layout = layout;
  if (layout === "desktop") {
    mockBoxes = { boxes: mockBoxes.boxes.map((box) => ({ ...box, layout: "desktop" })), shown: [] };
    emitMock("apps:boxes", structuredClone(mockBoxes));
    return;
  }
  return mockShowBox(unit);
}
export const show_app_box = (unit: string): Promise<void> => IS_MOCK
  ? mockShowBox(unit) : invoke("show_app_box", { unit });
export async function app_boxes_home(): Promise<void> {
  if (!IS_MOCK) return invoke("app_boxes_home");
  mockBoxes = { ...mockBoxes, shown: [] };
  emitMock("apps:boxes", structuredClone(mockBoxes));
}
export async function open_app_box_menu(): Promise<void> {
  if (!IS_MOCK) return invoke("open_app_box_menu");
  if (mockBoxes.shown[0]) emitMock("apps:box-menu", mockBoxes.shown[0]);
}
export async function close_app_box(unit: string): Promise<void> {
  if (!IS_MOCK) return invoke("close_app_box", { unit });
  const entry = mockBoxes.boxes.find((box) => box.unit === unit);
  if (!entry) return;
  const wasShown = mockBoxes.shown.includes(unit);
  const shown = mockBoxes.shown.filter((other) => other !== unit);
  mockBoxes = { boxes: mockBoxes.boxes.filter((box) => box.unit !== unit), shown };
  if (wasShown && shown[0]) mockBoxes.boxes.find((box) => box.unit === shown[0])!.layout = "boxed";
  emitMock("apps:boxes", structuredClone(mockBoxes));
  emitMock("apps:box-closed", { name: entry.name, opened: true });
}
export const switch_desktop_window = (address: string): Promise<void> => IS_MOCK
  ? Promise.resolve() : invoke("switch_desktop_window", { address });

const mockDisplays: Display[] = [{ name: "eDP-1", description: "Built-in display", width: 1920, height: 1080, refreshRate: 60,
  x: 0, y: 0, scale: 1, availableModes: ["1920x1080@60.00Hz", "1280x720@60.00Hz"] }];
let mockDisplayChange: DisplayChange | undefined;
let mockDisplayTimer: ReturnType<typeof setTimeout>;
export const displays = (): Promise<Display[]> => IS_MOCK ? Promise.resolve(structuredClone(mockDisplays)) : invoke("displays");
export async function preview_display(change: DisplayChange): Promise<number> {
  if (!IS_MOCK) return invoke("preview_display", { change });
  mockDisplayChange = change;
  mockDisplayTimer = setTimeout(() => {
    mockDisplayChange = undefined;
    emitMock("display:expired", "Display preview expired. Restored the previous mode.");
  }, 15_000);
  return 1;
}
export async function finish_display(ticket: number, keep: boolean): Promise<Display[]> {
  if (!IS_MOCK) return invoke("finish_display", { ticket, keep });
  if (!mockDisplayChange) throw new Error("The preview already expired.");
  clearTimeout(mockDisplayTimer);
  if (keep) {
    const { mode, x, y, scale } = mockDisplayChange;
    const [width, height, rate] = mode.replace("Hz", "").split(/x|@/).map(Number);
    Object.assign(mockDisplays[0], { width, height, refreshRate: rate, x, y, scale });
  }
  mockDisplayChange = undefined;
  return displays();
}

export type DesktopNotification = ConsolePlusEventMap["desktop:notification"];
export const desktop_notifications = (): Promise<DesktopNotification[]> => IS_MOCK
  ? Promise.resolve([{ id: 1, app: "Files", title: "Backup complete", body: "Your files are up to date." }])
  : invoke("desktop_notifications");

export const running_game = (): Promise<TrackedGame | null> => IS_MOCK ? Promise.resolve(null) : invoke("running_game");

// ---------------------------------------------------------------------------
// System settings pages (system_settings.rs)
// ---------------------------------------------------------------------------

export interface AboutSystem {
  os: string; kernel: string; hostname: string; cpu: string; cores: number; memoryBytes: number;
  gpus: string[]; compositor: string | null; version: string; uptimeSeconds: number;
}
export interface StorageVolume { mount: string; size: number; used: number; available: number }
export interface StorageUsage { volumes: StorageVolume[]; consoleplusBytes: number }
export interface Battery { percent: number; state: "charging" | "discharging" | "full" | "other"; secondsLeft: number | null }
export interface LightState { brightness: { device: string; percent: number } | null; nightLight: number | null }
export interface DateTimeState { timezone: string; ntp: boolean; canNtp: boolean }
export interface DefaultAppRole { id: string; title: string; current: string | null; options: { id: string; name: string }[] }
export interface InputSettings {
  kbLayout: string; kbVariant: string; repeatRate: number; repeatDelay: number; sensitivity: number;
  naturalScroll: boolean; touchpadNaturalScroll: boolean; tapToClick: boolean; disableWhileTyping: boolean;
}
export interface InputState { settings: InputSettings; layouts: { id: string; name: string }[]; live: boolean }

const GiB = 1024 ** 3;
let mockLight: LightState = { brightness: { device: "intel_backlight", percent: 70 }, nightLight: 6500 };
let mockDateTime: DateTimeState = { timezone: "Asia/Kolkata", ntp: true, canNtp: true };
const mockDefaults: DefaultAppRole[] = [
  { id: "browser", title: "Web Browser", current: "firefox.desktop", options: [{ id: "firefox.desktop", name: "Firefox" }, { id: "chromium.desktop", name: "Chromium" }] },
  { id: "files", title: "Files", current: "thunar.desktop", options: [{ id: "thunar.desktop", name: "Thunar File Manager" }] },
  { id: "video", title: "Videos", current: "vlc.desktop", options: [{ id: "vlc.desktop", name: "VLC media player" }, { id: "mpv.desktop", name: "mpv" }] },
];
let mockInput: InputSettings = {
  kbLayout: "us", kbVariant: "", repeatRate: 25, repeatDelay: 600, sensitivity: 0,
  naturalScroll: false, touchpadNaturalScroll: true, tapToClick: true, disableWhileTyping: true,
};

export const about_system = (): Promise<AboutSystem> => IS_MOCK
  ? Promise.resolve({
    os: "Arch Linux", kernel: "7.3.6-arch1-1", hostname: "archlinux", cpu: "13th Gen Intel(R) Core(TM) i7-13620H", cores: 16,
    memoryBytes: 16 * GiB, gpus: ["Intel UHD Graphics", "NVIDIA GeForce RTX 4050 Max-Q / Mobile"], compositor: "Hyprland 0.57.0",
    version: "0.1.0", uptimeSeconds: 3 * 3600 + 12 * 60,
  })
  : invoke("about_system");
export const storage_usage = (): Promise<StorageUsage> => IS_MOCK
  ? Promise.resolve({ volumes: [{ mount: "/", size: 476 * GiB, used: 301 * GiB, available: 175 * GiB }], consoleplusBytes: 412 * 1024 ** 2 })
  : invoke("storage_usage");
export const battery_state = (): Promise<Battery | null> => IS_MOCK
  ? Promise.resolve({ percent: 78, state: "discharging", secondsLeft: 2 * 3600 + 40 * 60 }) : invoke("battery_state");
export const light_state = (): Promise<LightState> => IS_MOCK ? Promise.resolve(structuredClone(mockLight)) : invoke("light_state");
export async function set_brightness(percent: number): Promise<void> {
  if (!IS_MOCK) return invoke("set_brightness", { percent });
  if (mockLight.brightness) mockLight.brightness.percent = percent;
}
export async function set_night_light(kelvin: number | null): Promise<void> {
  if (!IS_MOCK) return invoke("set_night_light", { kelvin });
  mockLight = { ...mockLight, nightLight: kelvin ?? 6500 };
}
export const date_time = (): Promise<DateTimeState> => IS_MOCK ? Promise.resolve({ ...mockDateTime }) : invoke("date_time");
export const timezones = (): Promise<string[]> => IS_MOCK
  ? Promise.resolve(["America/New_York", "Asia/Dubai", "Asia/Kolkata", "Europe/London", "UTC"]) : invoke("timezones");
export async function set_timezone(timezone: string): Promise<void> {
  if (!IS_MOCK) return invoke("set_timezone", { timezone });
  await mockAuthorize("org.freedesktop.timedate1.set-timezone", "Authentication is required to set the system timezone.");
  mockDateTime = { ...mockDateTime, timezone };
}
export async function set_ntp(enabled: boolean): Promise<void> {
  if (!IS_MOCK) return invoke("set_ntp", { enabled });
  await mockAuthorize("org.freedesktop.timedate1.set-ntp", "Authentication is required to control whether network time synchronization shall be enabled.");
  mockDateTime = { ...mockDateTime, ntp: enabled };
}

// ---------------------------------------------------------------------------
// polkit password prompts (polkit.rs). The preview's password is "console".
// ---------------------------------------------------------------------------

const mockPolkit = new Map<string, (success: boolean) => void>();
let mockPolkitCount = 0;

/** The preview's stand-in for polkitd: asks through the same events, settles on the answer. */
function mockAuthorize(actionId: string, message: string): Promise<void> {
  const cookie = `preview-${++mockPolkitCount}`;
  return new Promise((resolve, reject) => {
    mockPolkit.set(cookie, (success) => {
      mockPolkit.delete(cookie);
      emitMock("polkit:done", { cookie, success });
      if (success) resolve();
      else reject(new Error("Not authorized."));
    });
    emitMock("polkit:request", { cookie, actionId, message, iconName: "", user: "player", userName: "Player One" });
    setTimeout(() => emitMock("polkit:prompt", { cookie, text: "Password:", echo: false }), 300);
  });
}

export async function polkit_respond(cookie: string, response: string): Promise<void> {
  if (!IS_MOCK) return invoke("polkit_respond", { cookie, response });
  const settle = mockPolkit.get(cookie);
  if (!settle) throw new Error("That request has already ended.");
  setTimeout(() => {
    if (response === "console") settle(true);
    else {
      emitMock("polkit:message", { cookie, text: "That didn't work. Try again.", error: true });
      emitMock("polkit:prompt", { cookie, text: "Password:", echo: false });
    }
  }, 500);
}

export async function polkit_cancel(cookie: string): Promise<void> {
  if (!IS_MOCK) return invoke("polkit_cancel", { cookie });
  mockPolkit.get(cookie)?.(false);
}
export const default_apps = (): Promise<DefaultAppRole[]> => IS_MOCK ? Promise.resolve(structuredClone(mockDefaults)) : invoke("default_apps");
export async function set_default_app(role: string, app: string): Promise<void> {
  if (!IS_MOCK) return invoke("set_default_app", { role, app });
  const entry = mockDefaults.find((item) => item.id === role);
  if (entry) entry.current = app;
}
export const input_settings = (): Promise<InputState> => IS_MOCK
  ? Promise.resolve({ settings: { ...mockInput }, layouts: [{ id: "us", name: "English (US)" }, { id: "gb", name: "English (UK)" }, { id: "de", name: "German" }], live: false })
  : invoke("input_settings");
export async function save_input_settings(settings: InputSettings): Promise<void> {
  if (!IS_MOCK) return invoke("save_input_settings", { settings });
  mockInput = { ...settings };
}

// ---------------------------------------------------------------------------
// The keyboard for apps in boxes (osk.rs). The preview has no second window, so it only
// reports what would be typed.
// ---------------------------------------------------------------------------

export type OskKey = "backspace" | "enter" | "tab" | "left" | "right" | "up" | "down" | "escape";

export async function open_osk(): Promise<void> {
  if (!IS_MOCK) return invoke("open_osk");
  emitMock("osk:visible", true);
}
export async function close_osk(): Promise<void> {
  if (!IS_MOCK) return invoke("close_osk");
  emitMock("osk:visible", false);
}
export async function osk_type(text: string): Promise<void> {
  if (!IS_MOCK) return invoke("osk_type", { text });
  console.info("[preview] would type", JSON.stringify(text));
}
export async function osk_key(key: OskKey): Promise<void> {
  if (!IS_MOCK) return invoke("osk_key", { key });
  console.info("[preview] would press", key);
}

// ---------------------------------------------------------------------------
// Pads without a button layout (controller.rs). The preview has one, and plays a scripted
// set of presses while setup listens.
// ---------------------------------------------------------------------------

export type PadBinding = { target: string; input: string };

let mockUnmapped: UnmappedPad[] = [{ id: 7, name: "USB Gamepad", guid: "03000000790000000600000010010000" }];
let mockCapture: ReturnType<typeof setInterval> | null = null;
const MOCK_PRESSES = ["b2", "b1", "b0", "b3", "h0.1", "h0.4", "h0.8", "h0.2", "b4", "b5", "b6", "b7", "b8", "b9", "b12", "+a0", "+a1", "+a2", "+a3", "b10", "b11"];

export const unmapped_controllers = (): Promise<UnmappedPad[]> => IS_MOCK
  ? Promise.resolve(structuredClone(mockUnmapped))
  : invoke("unmapped_controllers");
export async function controller_capture(on: boolean): Promise<void> {
  if (!IS_MOCK) return invoke("controller_capture", { on });
  if (mockCapture) clearInterval(mockCapture);
  mockCapture = null;
  if (!on || !mockUnmapped[0]) return;
  const id = mockUnmapped[0].id;
  let next = 0;
  mockCapture = setInterval(() => {
    if (next >= MOCK_PRESSES.length) next = 0;
    emitMock("controller:raw", { id, input: MOCK_PRESSES[next++] });
  }, 650);
}
export async function save_controller_mapping(guid: string, name: string, bindings: PadBinding[]): Promise<void> {
  if (!IS_MOCK) return invoke("save_controller_mapping", { guid, name, bindings });
  const targets = new Set(bindings.map((binding) => binding.target));
  if (!targets.has("a") || !targets.has("b")) throw new Error("Set at least the bottom and right face buttons.");
  console.info("[preview] layout", guid, name, bindings.map((b) => `${b.target}:${b.input}`).join(","));
  mockUnmapped = mockUnmapped.filter((pad) => pad.guid !== guid);
  emitMock("controller:unmapped", structuredClone(mockUnmapped));
}

// ---------------------------------------------------------------------------
// M4: performance, equaliser, radios, external monitors
// ---------------------------------------------------------------------------

export interface GpuFigures {
  kind: "intel" | "nvidia" | "amd" | "other";
  name: string;
  /** Runtime-suspended, so not asked. */
  asleep: boolean;
  busyPercent: number | null;
  temp: number | null;
  clockMhz: number | null;
  memoryUsed: number | null;
  memoryTotal: number | null;
}
export interface PerfSnapshot {
  cpuPercent: number | null;
  cpuTemp: number | null;
  memoryUsed: number;
  memoryTotal: number;
  gpus: GpuFigures[];
  game: { cpuPercent: number | null; memoryBytes: number | null } | null;
}
let mockPerfTick = 0;
export function perf_snapshot(): Promise<PerfSnapshot> {
  if (!IS_MOCK) return invoke("perf_snapshot");
  mockPerfTick += 1;
  const wave = (base: number, swing: number) => Math.round((base + Math.sin(mockPerfTick / 2) * swing) * 10) / 10;
  return Promise.resolve({
    cpuPercent: mockPerfTick === 1 ? null : wave(18, 6),
    cpuTemp: wave(58, 3),
    memoryUsed: 7.4 * GiB,
    memoryTotal: 15.3 * GiB,
    gpus: [
      { kind: "nvidia", name: "NVIDIA GeForce RTX 4050 Laptop GPU", asleep: false, busyPercent: wave(41, 9), temp: wave(61, 2), clockMhz: 1605, memoryUsed: 1.9 * GiB, memoryTotal: 6 * GiB },
      { kind: "intel", name: "Intel graphics", asleep: false, busyPercent: null, temp: null, clockMhz: 300, memoryUsed: null, memoryTotal: null },
    ],
    game: null,
  });
}
let mockOverlayLive = false;
export const perf_overlay_state = (): Promise<{ installed: boolean; live: boolean }> => IS_MOCK
  ? Promise.resolve({ installed: true, live: mockOverlayLive }) : invoke("perf_overlay_state");
export const set_perf_overlay_live = (preset: OverlayPreset): Promise<boolean> => IS_MOCK
  ? Promise.resolve(mockOverlayLive) : invoke("set_perf_overlay_live", { preset });

export type EqPreset = "flat" | "bass" | "vocal" | "treble" | "custom";
export interface EqState {
  available: boolean;
  enabled: boolean;
  running: boolean;
  target: string | null;
  preset: EqPreset;
  gains: number[];
  bands: number[];
  easyEffects: boolean;
}
const EQ_PRESETS: Record<Exclude<EqPreset, "custom">, number[]> = {
  flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  bass: [6, 5, 4, 2, 0.5, 0, 0, 0, 0, 0],
  vocal: [-2, -2, -1, 1, 3, 4, 3, 1, 0, -1],
  treble: [0, 0, 0, 0, 0, 1, 2, 4, 5, 6],
};
const mockEq: EqState = {
  available: true, enabled: false, running: false, target: "alsa_output.preview.speakers", preset: "flat",
  gains: [...EQ_PRESETS.flat], bands: [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000], easyEffects: true,
};
export const equalizer_state = (): Promise<EqState> => IS_MOCK
  ? Promise.resolve(structuredClone(mockEq)) : invoke("equalizer_state");
export async function set_equalizer(enabled: boolean): Promise<EqState> {
  if (!IS_MOCK) return invoke("set_equalizer", { enabled });
  Object.assign(mockEq, { enabled, running: enabled });
  return equalizer_state();
}
export async function set_equalizer_preset(preset: EqPreset): Promise<EqState> {
  if (!IS_MOCK) return invoke("set_equalizer_preset", { preset });
  mockEq.preset = preset;
  if (preset !== "custom") mockEq.gains = [...EQ_PRESETS[preset]];
  return equalizer_state();
}
export async function set_equalizer_gains(gains: number[]): Promise<EqState> {
  if (!IS_MOCK) return invoke("set_equalizer_gains", { gains });
  Object.assign(mockEq, { preset: "custom", gains: gains.map((gain) => Math.max(-12, Math.min(12, gain))) });
  return equalizer_state();
}

export interface Radios { wifi: boolean | null; wifiNetwork: string | null; bluetooth: boolean | null }
const mockRadios: Radios = { wifi: true, wifiNetwork: "Studio Wi-Fi", bluetooth: true };
export const radios = (): Promise<Radios> => IS_MOCK ? Promise.resolve({ ...mockRadios }) : invoke("radios");
export async function set_wifi_radio(enabled: boolean): Promise<Radios> {
  if (!IS_MOCK) return invoke("set_wifi_radio", { enabled });
  Object.assign(mockRadios, { wifi: enabled, wifiNetwork: enabled ? mockRadios.wifiNetwork ?? "Studio Wi-Fi" : null });
  return radios();
}
export async function disconnect_wifi(): Promise<Radios> {
  if (!IS_MOCK) return invoke("disconnect_wifi");
  mockRadios.wifiNetwork = null;
  return radios();
}
export async function set_bluetooth_power(on: boolean): Promise<Radios> {
  if (!IS_MOCK) return invoke("set_bluetooth_power", { on });
  mockRadios.bluetooth = on;
  return radios();
}

export interface ExternalDisplay { bus: number; name: string; percent: number | null }
const mockMonitors: ExternalDisplay[] = [{ bus: 5, name: "DELL U2415", percent: 60 }];
export const external_displays = (): Promise<ExternalDisplay[]> => IS_MOCK
  ? new Promise((resolve) => setTimeout(() => resolve(structuredClone(mockMonitors)), 700))
  : invoke("external_displays");
export async function set_external_brightness(bus: number, percent: number): Promise<void> {
  if (!IS_MOCK) return invoke("set_external_brightness", { bus, percent });
  const display = mockMonitors.find((item) => item.bus === bus);
  if (display) display.percent = percent;
}

export interface DesktopComponent { command: string; enabled: boolean }
export interface DesktopModeState { available: boolean; active: boolean; components: DesktopComponent[]; reason: string | null }
const mockDesktop: DesktopModeState = {
  available: true,
  active: false,
  components: [],
  reason: null,
};
const MOCK_DESKTOP_FOUND: DesktopComponent[] = [
  { command: "qs -c $qsConfig", enabled: true },
  { command: "$HOME/.config/hypr/custom/scripts/__restore_video_wallpaper.sh", enabled: true },
  { command: "hypridle", enabled: false },
  { command: "easyeffects --hide-window --service-mode", enabled: true },
  { command: "$HOME/.local/bin/consoleplus --background", enabled: false },
];
export const desktop_mode_state = (): Promise<DesktopModeState> => IS_MOCK
  ? Promise.resolve(structuredClone(mockDesktop)) : invoke("desktop_mode_state");
export async function set_desktop_component(command: string, enabled: boolean): Promise<DesktopComponent[]> {
  if (!IS_MOCK) return invoke("set_desktop_component", { command, enabled });
  const entry = mockDesktop.components.find((component) => component.command === command);
  if (!entry) throw new Error("That startup app is no longer listed.");
  entry.enabled = enabled;
  return structuredClone(mockDesktop.components);
}
export async function enter_desktop_mode(): Promise<void> {
  if (!IS_MOCK) return invoke("enter_desktop_mode");
  if (mockDesktop.components.length === 0) mockDesktop.components = structuredClone(MOCK_DESKTOP_FOUND);
  mockDesktop.active = true;
  emitMock("desktop:mode", true);
}
export async function exit_desktop_mode(): Promise<void> {
  if (!IS_MOCK) return invoke("exit_desktop_mode");
  mockDesktop.active = false;
  emitMock("desktop:mode", false);
}

// --- Library sources (Steam, emulators, ROM folders) ---

export type InstalledEmulator = {
  id: string;
  name: string;
  command: string[];
  /** Its Flatpak ID, when it is one. */
  flatpak?: string | null;
  platforms: string[];
};
export type LibraryPlatform = { id: string; name: string; emulators: string[]; chosen?: string | null };
export type RomFolder = {
  path: string;
  custom: boolean;
  roms: number;
  /** Flatpak emulators that can't read it yet: [id, name]. */
  blocked: [string, string][];
};
export type LibrarySources = {
  steamFound: boolean;
  steamGames: number;
  emulators: InstalledEmulator[];
  platforms: LibraryPlatform[];
  folders: RomFolder[];
};

const mockSources: LibrarySources = {
  steamFound: true,
  steamGames: 0,
  emulators: [
    { id: "dolphin", name: "Dolphin", command: ["flatpak", "run", "org.DolphinEmu.dolphin-emu"],
      flatpak: "org.DolphinEmu.dolphin-emu", platforms: ["gamecube", "wii", "gcwii"] },
    { id: "mgba", name: "mGBA", command: ["/usr/bin/mgba-qt"], platforms: ["gba", "gb", "gbc"] },
    { id: "retroarch", name: "RetroArch", command: ["/usr/bin/retroarch"], platforms: ["gb", "gba", "gbc", "snes"] },
  ],
  platforms: [],
  folders: [
    { path: "/home/you/ROMs", custom: false, roms: 1, blocked: [] },
    { path: "/home/you/Games/GameCube", custom: false, roms: 3, blocked: [["dolphin", "Dolphin"]] },
  ],
};
const MOCK_PLATFORM_NAMES: [string, string][] = [
  ["nes", "NES"], ["snes", "Super Nintendo"], ["n64", "Nintendo 64"], ["gb", "Game Boy"],
  ["gbc", "Game Boy Color"], ["gba", "Game Boy Advance"], ["nds", "Nintendo DS"], ["3ds", "Nintendo 3DS"],
  ["gamecube", "GameCube"], ["wii", "Wii"], ["wiiu", "Wii U"], ["switch", "Switch"], ["psx", "PlayStation"],
  ["ps2", "PlayStation 2"], ["psp", "PSP"], ["ps3", "PlayStation 3"], ["megadrive", "Mega Drive"],
];
function mockPlatforms(): LibraryPlatform[] {
  const choices = mockSettings.emulatorChoices ?? {};
  return MOCK_PLATFORM_NAMES.map(([id, name]) => {
    const emulators = mockSources.emulators.filter((e) => e.platforms.includes(id)).map((e) => e.id);
    const chosen = choices[id] && emulators.includes(choices[id]) ? choices[id] : emulators[0] ?? null;
    return { id, name, emulators, chosen };
  });
}

export async function library_sources(): Promise<LibrarySources> {
  if (!IS_MOCK) return invoke("library_sources");
  const custom = mockSettings.romFolders ?? [];
  const folders = mockSources.folders.filter((folder) => !folder.custom || custom.includes(folder.path));
  for (const path of custom) {
    if (!folders.some((folder) => folder.path === path)) folders.push({ path, custom: true, roms: 0, blocked: [] });
  }
  return structuredClone({ ...mockSources, folders, platforms: mockPlatforms() });
}
export async function grant_emulator_access(emulator: string, folder: string): Promise<void> {
  if (!IS_MOCK) return invoke("grant_emulator_access", { emulator, folder });
  for (const entry of mockSources.folders) {
    if (entry.path === folder) entry.blocked = entry.blocked.filter(([id]) => id !== emulator);
  }
}
export const rescan_library = (): Promise<void> => IS_MOCK ? Promise.resolve() : invoke("rescan_library");
export const apply_emulator_choices = (): Promise<number> => IS_MOCK
  ? Promise.resolve(0) : invoke("apply_emulator_choices");

// --- Cloud gaming ---

export type CloudService = {
  id: string;
  name: string;
  url: string;
  /** Opens in its own app. */
  app: boolean;
  /** The browser its web version opens in, if one is installed. */
  browser?: string | null;
};
const mockCloud: CloudService[] = [
  { id: "geforcenow", name: "GeForce NOW", url: "https://play.geforcenow.com/", app: false, browser: "Chromium" },
  { id: "xcloud", name: "Xbox Cloud Gaming", url: "https://www.xbox.com/play", app: false, browser: "Chromium" },
  { id: "luna", name: "Amazon Luna", url: "https://luna.amazon.com/", app: false, browser: "Chromium" },
  { id: "boosteroid", name: "Boosteroid", url: "https://cloud.boosteroid.com/", app: false, browser: "Chromium" },
];
const MOCK_CLOUD_HOSTS: Record<string, string[]> = {
  geforcenow: ["play.geforcenow.com"],
  xcloud: ["www.xbox.com", "xbox.com"],
  luna: ["luna.amazon.com", "luna.amazon.co.uk", "luna.amazon.de"],
  boosteroid: ["cloud.boosteroid.com"],
};
export const cloud_services = (): Promise<CloudService[]> => IS_MOCK
  ? Promise.resolve(structuredClone(mockCloud)) : invoke("cloud_services");
export async function open_cloud_service(id: string): Promise<void> {
  if (!IS_MOCK) return invoke("open_cloud_service", { id });
  console.info("[mock] open cloud service", id);
}
export async function add_cloud_game(service: string, title: string, link: string): Promise<Game> {
  if (!IS_MOCK) return invoke("add_cloud_game", { service, title, link });
  const entry = mockCloud.find((s) => s.id === service);
  if (!entry) throw new Error("Unknown cloud gaming service.");
  if (!title.trim()) throw new Error("Enter the game's name.");
  const trimmed = link.trim();
  if (!trimmed.startsWith("https://")) throw new Error("Use the game's full https:// link.");
  const host = trimmed.slice(8).split(/[/?#]/)[0].toLowerCase();
  if (!MOCK_CLOUD_HOSTS[service].includes(host)) throw new Error(`That link isn't for ${entry.name}.`);
  if (/\s/.test(trimmed)) throw new Error("The link can't contain spaces.");
  const created: Game = {
    id: "cloud-" + Date.now().toString(36), title: title.trim(), source: "cloud",
    launchCmd: "chromium --app=" + trimmed, useGamescope: false, art: {}, playtimeMinutes: 0,
    cloudService: service,
  };
  mockGames = [created, ...mockGames];
  return structuredClone(created);
}

// --- Local media and players ---

export type MediaFile = {
  id: string;
  kind: "video" | "music";
  path: string;
  title: string;
  artist?: string;
  album?: string;
  durationMs?: number;
  art?: string;
  modified: number;
};
export type MediaLibrary = {
  videos: MediaFile[];
  music: MediaFile[];
  folders: string[];
  videoPlayer?: "mpv" | "vlc" | null;
};
const mockMediaLibrary: MediaLibrary = {
  videos: [
    { id: "v1", kind: "video", path: "/home/you/Videos/Mountain Trip 2024.mkv", title: "Mountain Trip 2024", modified: 1795000000 },
    { id: "v2", kind: "video", path: "/home/you/Videos/Birthday.mp4", title: "Birthday", modified: 1794000000 },
  ],
  music: [
    { id: "m1", kind: "music", path: "/home/you/Music/Glass Coast/Stratosphere Pulse.flac", title: "Stratosphere Pulse",
      artist: "Glass Coast", album: "Low Orbit", durationMs: 214000, art: "/mock-art/album-kyoto.svg", modified: 1793000000 },
    { id: "m2", kind: "music", path: "/home/you/Music/Glass Coast/Tidal Lights.flac", title: "Tidal Lights",
      artist: "Glass Coast", album: "Low Orbit", durationMs: 188000, modified: 1793000000 },
  ],
  folders: ["/home/you/Videos", "/home/you/Music"],
  videoPlayer: "mpv",
};
export const media_library = (): Promise<MediaLibrary> => IS_MOCK
  ? Promise.resolve(structuredClone(mockMediaLibrary)) : invoke("media_library");
export async function play_video(path: string): Promise<void> {
  if (!IS_MOCK) return invoke("play_video", { path });
  console.info("[mock] play video", path);
}
/** Silence as long as a track, so the preview's player counts time like a real one. */
function mockSilence(ms: number): string {
  const rate = 8000;
  const samples = Math.round((ms / 1000) * rate);
  const bytes = new Uint8Array(44 + samples).fill(128);
  const view = new DataView(bytes.buffer);
  const text = (at: number, value: string) => [...value].forEach((c, i) => view.setUint8(at + i, c.charCodeAt(0)));
  text(0, "RIFF"); view.setUint32(4, 36 + samples, true); text(8, "WAVEfmt ");
  view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
  view.setUint32(24, rate, true); view.setUint32(28, rate, true); view.setUint16(32, 1, true);
  view.setUint16(34, 8, true); text(36, "data"); view.setUint32(40, samples, true);
  return URL.createObjectURL(new Blob([bytes], { type: "audio/wav" }));
}
/** Where the in-app player loads a music file from. */
export const music_url = (path: string): Promise<string> => IS_MOCK
  ? Promise.resolve(mockSilence(mockMediaLibrary.music.find((file) => file.path === path)?.durationMs ?? 30_000))
  : invoke("music_url", { path });

export async function media_seek(offsetMs: number): Promise<void> {
  if (!IS_MOCK) return invoke("media_seek", { offsetMs });
  if (mockNowPlaying) {
    const position = Math.max(0, (mockNowPlaying.positionMs ?? 0) + offsetMs);
    mockNowPlaying = { ...mockNowPlaying, positionMs: position };
    emitMock("media:nowPlaying", structuredClone(mockNowPlaying));
  }
}
export type MediaPlayerInfo = { name: string; identity: string; playing: boolean; chosen: boolean };
let mockChosenPlayer: string | null = null;
export async function media_players(): Promise<MediaPlayerInfo[]> {
  if (!IS_MOCK) return invoke("media_players");
  return ["org.mpris.MediaPlayer2.spotify", "org.mpris.MediaPlayer2.firefox.instance_1_42"].map((name, index) => ({
    name, identity: index === 0 ? "Spotify" : "Mozilla Firefox", playing: index === 0, chosen: mockChosenPlayer === name,
  }));
}
export async function set_media_player(name: string | null): Promise<void> {
  if (!IS_MOCK) return invoke("set_media_player", { name });
  mockChosenPlayer = name;
}

// --- Phone remote ---

export type RemoteDevice = { id: string; name: string; added: string; lastSeen?: string | null };
export type RemoteState = {
  enabled: boolean;
  running: boolean;
  url?: string | null;
  qrSvg?: string | null;
  pin?: string | null;
  pinSeconds?: number | null;
  devices: RemoteDevice[];
  error?: string | null;
};
const MOCK_QR = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 29 29"><rect width="29" height="29" fill="#fff"/><path d="M2 2h7v7H2zM20 2h7v7h-7zM2 20h7v7H2zM12 12h5v5h-5z" fill="#000"/></svg>';
const mockRemote: RemoteState = { enabled: false, running: false, devices: [] };
function mockRemoteState(): RemoteState {
  const running = mockRemote.enabled;
  return structuredClone({
    ...mockRemote,
    running,
    url: running ? "http://192.168.1.20:8787/" : null,
    qrSvg: running ? MOCK_QR : null,
  });
}
export const remote_state = (): Promise<RemoteState> => IS_MOCK
  ? Promise.resolve(mockRemoteState()) : invoke("remote_state");
export async function set_phone_remote(enabled: boolean): Promise<RemoteState> {
  if (!IS_MOCK) return invoke("set_phone_remote", { enabled });
  mockRemote.enabled = enabled;
  if (!enabled) { mockRemote.pin = null; mockRemote.pinSeconds = null; }
  return mockRemoteState();
}
export async function start_remote_pairing(): Promise<RemoteState> {
  if (!IS_MOCK) return invoke("start_remote_pairing");
  if (!mockRemote.enabled) throw new Error("Turn the phone remote on first.");
  mockRemote.pin = "482913";
  mockRemote.pinSeconds = 300;
  // The preview pairs a phone a moment later.
  setTimeout(() => {
    mockRemote.pin = null;
    mockRemote.pinSeconds = null;
    mockRemote.devices = [...mockRemote.devices, { id: "phone-" + Date.now(), name: "Pixel", added: new Date().toISOString() }];
    emitMock("remote:changed", null);
  }, 2500);
  return mockRemoteState();
}
export async function remove_remote_device(id: string): Promise<RemoteState> {
  if (!IS_MOCK) return invoke("remove_remote_device", { id });
  mockRemote.devices = mockRemote.devices.filter((device) => device.id !== id);
  return mockRemoteState();
}

// --- Themes, plugins and the marketplace ---

export type PackageKind = "theme" | "plugin";
export type ThemeBackdrop = { ribbons: [string, string]; highlight: string; base: [string, string, string, string] };
export type ThemeManifest = {
  consoleplusApi: number;
  id: string;
  name: string;
  version: string;
  author?: string;
  description?: string;
  tokens: Record<string, string>;
  fonts: { family: string; src: string; weight?: string; style?: string }[];
  sounds: Record<string, string>;
  wallpapers: Partial<Record<"home" | "media" | "apps", string>>;
  backdrop?: ThemeBackdrop;
  css?: string;
  screens: Partial<Record<"home" | "media" | "apps", string>>;
};
export type PluginWidget = { slot: "home" | "control-center" | "media"; entry: string; title: string };
export type PluginManifest = {
  consoleplusApi: number;
  id: string;
  name: string;
  version: string;
  author?: string;
  description?: string;
  widgets: PluginWidget[];
  permissions: { network: string[] };
};
export type Packages = {
  themes: ThemeManifest[];
  plugins: PluginManifest[];
  broken: { kind: PackageKind; folder: string; error: string }[];
};
export type InstalledPackage = {
  kind: PackageKind;
  id: string;
  name: string;
  version: string;
  permissions: { network: string[] };
  runsCode: boolean;
};
export type MarketEntry = {
  id: string;
  kind: PackageKind;
  name: string;
  version: string;
  author?: string;
  description?: string;
  screenshots: string[];
  download: string;
  sha256: string;
  size?: number | null;
  permissions: { network: string[] };
  runsCode: boolean;
  catalog: string;
  installed?: string | null;
  update: boolean;
};
export type Marketplace = { entries: MarketEntry[]; problems: string[] };

/** Where a package's files are served from (a sandboxed scheme; the preview uses the repo's examples). */
export function packageBase(kind: PackageKind, id: string): string {
  if (IS_MOCK) return `/marketplace/packages/${id}/`;
  return `consoleplus-theme://localhost/${kind === "theme" ? "themes" : "plugins"}/${id}/`;
}

/** The repo's example packages stand in for installed ones in the preview. */
const MOCK_PACKAGES: { kind: PackageKind; id: string }[] = [
  { kind: "theme", id: "aurora" },
  { kind: "plugin", id: "clock-widget" },
];
const mockInstalled = new Set<string>();
async function mockManifest<T>(kind: PackageKind, id: string): Promise<T> {
  const response = await fetch(`${packageBase(kind, id)}${kind === "theme" ? "theme" : "plugin"}.json`);
  if (!response.ok) throw new Error(`The example ${id} is missing.`);
  return response.json() as Promise<T>;
}

export async function packages(): Promise<Packages> {
  if (!IS_MOCK) return invoke("packages");
  const result: Packages = { themes: [], plugins: [], broken: [] };
  for (const entry of MOCK_PACKAGES.filter((known) => mockInstalled.has(known.id))) {
    if (entry.kind === "theme") result.themes.push(await mockManifest<ThemeManifest>("theme", entry.id));
    else result.plugins.push(await mockManifest<PluginManifest>("plugin", entry.id));
  }
  return result;
}

export async function theme_style(id: string): Promise<string> {
  if (!IS_MOCK) return invoke("theme_style", { id });
  const theme = await mockManifest<ThemeManifest>("theme", id);
  const base = packageBase("theme", id);
  const fonts = (theme.fonts ?? []).map((font) =>
    `@font-face { font-family: "${font.family}"; src: url("${base}${font.src}"); font-weight: ${font.weight ?? "normal"}; }\n`).join("");
  if (!theme.css) return fonts;
  const css = await (await fetch(base + theme.css)).text();
  return fonts + css.replace(/url\(\s*['"]?([^'")]+)['"]?\s*\)/g, (_, path: string) => `url("${base}${path}")`);
}

export async function marketplace(): Promise<Marketplace> {
  if (!IS_MOCK) return invoke("marketplace");
  const entries: MarketEntry[] = [];
  for (const entry of MOCK_PACKAGES) {
    const manifest = await mockManifest<ThemeManifest & PluginManifest>(entry.kind, entry.id);
    entries.push({
      id: manifest.id, kind: entry.kind, name: manifest.name, version: manifest.version, author: manifest.author,
      description: manifest.description, screenshots: [], download: `https://example.invalid/${manifest.id}.zip`,
      sha256: "0".repeat(64), permissions: manifest.permissions ?? { network: [] },
      runsCode: entry.kind === "plugin" || Object.keys(manifest.screens ?? {}).length > 0,
      catalog: DEFAULT_CATALOG,
      installed: mockInstalled.has(entry.id) ? manifest.version : null, update: false,
    });
  }
  return { entries, problems: [] };
}

export async function install_from_catalog(catalog: string, kind: PackageKind, id: string): Promise<InstalledPackage> {
  if (!IS_MOCK) return invoke("install_from_catalog", { catalog, kind, id });
  const manifest = await mockManifest<ThemeManifest & PluginManifest>(kind, id);
  mockInstalled.add(id);
  return {
    kind, id, name: manifest.name, version: manifest.version, permissions: manifest.permissions ?? { network: [] },
    runsCode: kind === "plugin" || Object.keys(manifest.screens ?? {}).length > 0,
  };
}

export async function install_package_file(path: string): Promise<InstalledPackage> {
  if (!IS_MOCK) return invoke("install_package_file", { path });
  const known = MOCK_PACKAGES.find((entry) => path.endsWith(`/${entry.id}.zip`));
  if (!known) throw new Error("The preview can install aurora.zip or clock-widget.zip.");
  return install_from_catalog("", known.kind, known.id);
}

export async function remove_package(kind: PackageKind, id: string): Promise<void> {
  if (!IS_MOCK) return invoke("remove_package", { kind, id });
  mockInstalled.delete(id);
}

export type ArtPalette = { accent: string; base: string; deep: string };
/** Colours from a game's art. The preview reads its own example art with a canvas. */
export async function art_palette(url: string): Promise<ArtPalette | null> {
  if (!IS_MOCK) return invoke("art_palette", { url });
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 32;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (!context) return null;
    context.drawImage(image, 0, 0, 32, 32);
    const pixels = context.getImageData(0, 0, 32, 32).data;
    let best: [number, number, number] = [40, 60, 120];
    let bestScore = -1;
    const totals = [0, 0, 0];
    for (let i = 0; i < pixels.length; i += 4) {
      const [r, g, b] = [pixels[i], pixels[i + 1], pixels[i + 2]];
      totals[0] += r; totals[1] += g; totals[2] += b;
      const chroma = Math.max(r, g, b) - Math.min(r, g, b);
      if (chroma > bestScore) { bestScore = chroma; best = [r, g, b]; }
    }
    const count = pixels.length / 4;
    const mean = totals.map((total) => Math.round(total / count));
    const hex = (rgb: number[], scale: number) =>
      "#" + rgb.map((value) => Math.round(Math.min(255, value * scale)).toString(16).padStart(2, "0")).join("");
    return { accent: hex(best, 1), base: hex(mean, 0.45), deep: hex(mean, 0.12) };
  } catch {
    return null;
  }
}
