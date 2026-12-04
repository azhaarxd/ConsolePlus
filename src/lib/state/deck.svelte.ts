// Central Svelte 5 state store for Console+.
// Coordinates 1:1 PS5 choreography, focus scopes, Welcome Hub, PS Store, Game Library,
// Trophy cabinet, Keep-in-Home pins, games, media, system status, toasts, and suspend lifecycle.

import {
  IS_MOCK,
  about_system,
  desktop_mode_state,
  enter_desktop_mode,
  exit_desktop_mode,
  desktop_apps,
  launch_desktop_app,
  app_boxes,
  app_boxes_home,
  close_app_box,
  open_app_box_menu,
  set_app_box_layout,
  show_app_box,
  power_profiles,
  set_power_profile,
  set_ra_game_id,
  polkit_respond,
  polkit_cancel,
  open_osk,
  close_osk,
  type DesktopApp,
  activate_mock_home_events,
  add_game,
  add_cloud_game,
  close_game,
  running_game,
  audio_state,
  desktop_notifications,
  type DesktopNotification,
  mute_microphone,
  fetch_art,
  game_drive,
  type GameDrive,
  get_controller_link,
  get_games,
  get_achievements,
  sync_achievements,
  get_media_apps,
  get_settings,
  get_system_status,
  is_console_session,
  is_window_shown,
  launch_game,
  launch_media_app,
  listen_event,
  media_control,
  media_seek,
  play_video,
  type MediaFile,
  power_action,
  remove_game,
  resume_game,
  save_settings,
  set_volume,
  simulate_mock_drive_scan,
  simulate_mock_game_exit,
  update_game,
} from "../api";
import { achievementSummary } from "../statistics";
import { tick } from "svelte";
import { exploreStories, type ExploreStory } from "../explore";
import { focusManager } from "../focus.svelte";
import { controllerState, setBackendController, setInputSuspended } from "../input.svelte";
import { familyFromGamepadId, type PromptFamily } from "../prompts.svelte";
import {
  playBack,
  playControlCenter,
  playLaunch,
  playLoginToHome,
  playNotify,
  playSelect,
  playTab,
  setAudioSuspended,
  setHomeMusicEnabled,
  setLightweightAudio,
  setSoundVolume,
} from "../sound";
import { HOME_INTRO_SWEEP_AT_SECONDS } from "../homeIntroTiming";
import { localPlayer } from "./localPlayer.svelte";
import type {
  Achievement,
  AppBox,
  ConsoleMode,
  PolkitRequest,
  PowerProfiles,
  BoxLayout,
  BoxesView,
  ControllerButton,
  ControllerLink,
  FoundGame,
  Game,
  MediaApp,
  MediaControlAction,
  NewGameInput,
  NowPlaying,
  ConsolePlusEventMap,
  PowerAction,
  Settings,
  SystemStatus,
} from "../types";

export type ScreenStage = "boot" | "profile" | "main";

/** A polkit request as the dialog shows it: the latest question and the latest message. */
export interface PolkitView {
  request: PolkitRequest;
  prompt: { text: string; echo: boolean } | null;
  /** Counts questions, so the field clears for each new one. */
  promptCount: number;
  message: { text: string; error: boolean } | null;
  /** An answer is being checked. */
  busy: boolean;
}
export type MainTab = "games" | "media" | "apps";
/** Left to right, as the top bar shows them; L1 and R1 step through this order. */
export const MAIN_TABS: readonly MainTab[] = ["games", "media", "apps"];

/** What each mode changes when it's chosen. */
export const MODES: Record<ConsoleMode, { title: string; detail: string; tab: MainTab; doNotDisturb: boolean; power: string }> = {
  gaming: { title: "Gaming", detail: "Games first, performance power, no notifications", tab: "games", doNotDisturb: true, power: "performance" },
  entertainment: { title: "Entertainment", detail: "Media first, TV and video apps full screen, no notifications", tab: "media", doNotDisturb: true, power: "balanced" },
  productivity: { title: "Productivity", detail: "Apps first, apps in boxes you can snap, notifications on", tab: "apps", doNotDisturb: false, power: "balanced" },
};
export type OverlayKind =
  | "control-center"
  | "search"
  | "settings"
  | "game-menu"
  | "game-library"
  | "statistics"
  | "trophies"
  | "ps-store"
  | "ps-plus"
  | "cloud"
  | "explore-story"
  | "game-info"
  | "media-library"
  | null;
/** Console+'s own Videos and Music, shown after the media apps. */
const LIBRARY_TILES: MediaApp[] = [
  { id: "library-videos", name: "Videos", launchCmd: "", icon: "/console/media-videos.svg", kind: "library" },
  { id: "library-music", name: "Music", launchCmd: "", icon: "/console/media-music.svg", kind: "library" },
];
export type HomeIntroPhase = "pre" | "sweep" | "expand" | "ready";
export type OnlinePresence = "online" | "busy" | "offline";
export type WelcomeWallpaper = "cobalt" | "golden" | "nebula" | "shapes" | "obsidian";

export type HomeRibbonItem =
  | { id: "sys-store"; kind: "store"; title: string }
  | { id: "sys-explore"; kind: "explore"; title: string }
  | { id: "ps-plus" | "cloud"; kind: "service"; title: string }
  | { id: "sys-welcome"; kind: "welcome"; title: string }
  | { id: string; kind: "game"; title: string; game: Game; pinned: boolean }
  | { id: "sys-library"; kind: "library"; title: string };

export type UserProfile = {
  id: string;
  name: string;
  handle: string;
  gradient: [string, string];
  initials: string;
  avatarMotif: "astro" | "shapes" | "blade" | "guest";
  avatarUrl?: string;
  psPlus?: boolean;
};

export type ToastItem = {
  id: string;
  title: string;
  subtitle?: string;
  kind: "info" | "game-found" | "session" | "launch" | "trophy";
  createdAt: number;
  foundGame?: FoundGame;
};

export const PROFILES: UserProfile[] = [
  {
    id: "player-one",
    name: "Azhaar",
    handle: "Azhaar_PSN",
    gradient: ["#0070d1", "#002663"],
    initials: "AZ",
    avatarMotif: "astro",
    psPlus: true,
  },
  {
    id: "player-two",
    name: "NightOwl",
    handle: "NightOwl_99",
    gradient: ["#253858", "#0d1321"],
    initials: "NO",
    avatarMotif: "blade",
    psPlus: false,
  },
  {
    id: "guest",
    name: "Quick Play",
    handle: "Temporary User",
    gradient: ["#2c313c", "#14171f"],
    initials: "QP",
    avatarMotif: "shapes",
    psPlus: false,
  },
];

function loadLocalJson<T>(key: string, fallback: T): T {
  if (typeof localStorage === "undefined") return fallback;
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

const savedProfileAvatars = loadLocalJson<Record<string, string>>("consoleplus.profile-avatars", {});
if (typeof savedProfileAvatars === "object" && savedProfileAvatars !== null) {
  for (const profile of PROFILES) {
    const avatarUrl = savedProfileAvatars[profile.id];
    if (typeof avatarUrl === "string" && avatarUrl.startsWith("data:image/")) {
      profile.avatarUrl = avatarUrl;
    }
  }
}

function saveLocalJson(key: string, value: unknown): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Ignore storage quota errors
  }
}

/** "#0070d1" (or "#07d") as "0 112 209", the form rgb(var(--accent-rgb) / alpha) needs. */
export function hexChannels(hex: string): string | null {
  const match = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hex.trim());
  if (!match) return null;
  const digits = match[1].length === 3 ? [...match[1]].map((d) => d + d).join("") : match[1];
  const value = Number.parseInt(digits, 16);
  return `${(value >> 16) & 255} ${(value >> 8) & 255} ${value & 255}`;
}

class ConsolePlusStore {
  stage = $state<ScreenStage>("boot");
  activeTab = $state<MainTab>("games");
  overlayStack = $state<NonNullable<OverlayKind>[]>([]);
  overlay = $derived<OverlayKind>(this.overlayStack[this.overlayStack.length - 1] ?? null);
  activeProfile = $state<UserProfile>(PROFILES[0]);
  consoleSession = $state(false);
  /** Desktop mode in the Console+ session: the account's own Hyprland desktop on top. */
  desktopMode = $state<{ available: boolean; active: boolean; reason: string | null }>({ available: false, active: false, reason: null });

  // PS5 Persistent UI State
  onlineStatus = $state<OnlinePresence>(
    loadLocalJson<OnlinePresence>("consoleplus.online", "online")
  );
  micMuted = $state<boolean | null>(null);
  pinnedGameIds = $state<string[]>(loadLocalJson<string[]>("consoleplus.pinned", []));
  showWelcomeOnHome = $state(loadLocalJson("consoleplus.welcomeOnHome", false));
  welcomeWallpaper = $state<WelcomeWallpaper>(
    loadLocalJson<WelcomeWallpaper>("consoleplus.wallpaper", "cobalt")
  );
  controlCenterInitialDock = $state<string>("cc-dock-home");
  statsGameId = $state<string | null>(null);
  achievements = $state.raw<Achievement[]>([]);
  private achievementRequest = 0;
  syncingAchievements = $state(0);
  syncStatus = $state("");
  trophiesTargetGameId = $state<string | null>(null);

  // PS5 choreography states
  sessionLocked = $state(false);
  /** polkit requests waiting for the user, oldest (the one shown) first. */
  polkitRequests = $state<PolkitView[]>([]);
  /** The keyboard for apps is up; its own window takes the controller. */
  oskOpen = $state(false);
  windowRevealed = $state<boolean>(IS_MOCK);
  profileDissolving = $state<boolean>(false);
  homeIntroPhase = $state<HomeIntroPhase>("ready");
  tabSlideDir = $state<-1 | 1>(1);
  tabAnimTick = $state<number>(0);
  hubScrolled = $state<boolean>(false);

  games = $state<Game[]>([]);
  focusedRibbonId = $state<string>("sys-explore");
  exploreStory = $state(0);
  articleStory = $state<ExploreStory>(exploreStories[0]);
  focusedGameId = $state<string>("");
  focusedMediaId = $state<string>("spotify");

  mediaApps = $state<MediaApp[]>([]);
  desktopApps = $state<DesktopApp[]>([]);
  desktopAppsLoaded = $state(false);
  focusedAppId = $state<string>("");
  appPins = $state<string[]>(loadLocalJson<string[]>("consoleplus.appPins", []));
  appRecent = $state<string[]>(loadLocalJson<string[]>("consoleplus.appRecent", []));
  /** Open desktop apps and which of them are on screen (see boxes.rs). */
  appBoxes = $state<AppBox[]>([]);
  shownBoxes = $state<string[]>([]);
  /** The box menu, drawn over the box after PS or a click on its frame. */
  boxMenuOpen = $state(false);
  /** Per app: open it full screen or in a box. */
  appLayouts = $state<Record<string, "boxed" | "full">>(loadLocalJson("consoleplus.appLayouts", {}));
  /** What MPRIS players report, and when it arrived (positions move on from there). */
  mprisNowPlaying = $state<NowPlaying>(null);
  mprisReceivedAt = $state(0);
  /** A theme screen with focus takes the controller's buttons (ThemeScreen). True when it did. */
  themeInputSink: ((button: ControllerButton) => boolean) | null = null;
  /** The Media Library overlay's first tab. */
  mediaLibraryTab = $state<"videos" | "music">("videos");

  /** Console+'s own music player while it is playing, or MPRIS's track, or a paused one. */
  get nowPlaying(): NowPlaying {
    const local = localPlayer.track;
    const mpris = this.mprisNowPlaying;
    if (local?.playing || !mpris?.playing) return local ?? mpris;
    return mpris;
  }

  /** Where the shown track is now: MPRIS positions are counted on from when they arrived. */
  positionNow(now: number): number {
    const np = this.nowPlaying;
    if (!np?.positionMs) return 0;
    if (np.player === "Console+" || !np.playing || np !== this.mprisNowPlaying) return np.positionMs;
    const moved = np.positionMs + (now - this.mprisReceivedAt);
    return np.lengthMs ? Math.min(np.lengthMs, moved) : moved;
  }

  systemStatus = $state<SystemStatus>({
    volume: 70,
    muted: false,
    wifi: { connected: true, ssid: "Wayland-5G", strength: 85 },
    battery: { percent: 85, charging: false },
    controller: undefined,
  });

  settings = $state<Settings>({
    accentColor: "#0070d1",
    soundVolume: 75,
    steamGridDbKey: "",
    startFullscreen: true,
    homeMusic: true,
    wakeTheme: "cobalt",
  });

  // Launch & suspend lifecycle
  controllerLink = $state<ControllerLink>("idle");
  isControllerConnected = $derived<boolean>(
    this.controllerLink === "connected" ||
      Boolean(this.systemStatus.controller?.connected) ||
      controllerState.gamepadId !== null
  );
  /** The pad prompts were last drawn for, kept while no pad is connected. */
  private lastFamily = $state<PromptFamily>(loadLocalJson<PromptFamily>("consoleplus.lastFamily", "playstation"));
  /** Whose button labels prompts show: Settings, else the connected pad, else the last one. */
  promptFamily = $derived.by<PromptFamily>(() => {
    const chosen = this.settings.buttonPrompts;
    if (chosen && chosen !== "auto") return chosen;
    const pad = this.systemStatus.controller;
    if (pad?.connected && pad.family) return pad.family;
    return familyFromGamepadId(controllerState.gamepadId) ?? this.lastFamily;
  });
  /** The right face button confirms: chosen in Settings, or automatically on Nintendo pads. */
  confirmEast = $derived(
    this.settings.confirmButton === "east" ||
      ((this.settings.confirmButton ?? "auto") === "auto" && this.promptFamily === "nintendo")
  );
  /** The system's reduced-motion preference, followed live. */
  private systemReducedMotion = $state(
    typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
  keyboardLaunch = $state(false);
  showControllerNotice = $state(false);
  private noticeTimer: ReturnType<typeof setTimeout> | undefined;
  launchingGameId = $state<string | null>(null);
  waitingForGameWindow = $state(false);
  /** A game on an external drive that is not connected: asks the user to connect it. */
  drivePrompt = $state<{ gameId: string; title: string; label: string; connected: boolean } | null>(null);
  /** The drive the launching game runs from, for the "don't unplug" notice. */
  launchDrive = $state<{ gameId: string; label: string } | null>(null);
  private drivePromptToken = 0;
  private drivePromptTimer: ReturnType<typeof setTimeout> | undefined;
  private checkingDrive = false;
  runningGameId = $state<string | null>(null);
  closingGameId = $state<string | null>(null);
  runningStartedAt = $state<number | null>(null);
  suspendedForGame = $state<boolean>(false);
  controlCenterFromGame = $state<boolean>(false);
  inGameOverlayActive = $derived<boolean>(
    Boolean(this.runningGameId && this.controlCenterFromGame)
  );
  lastSessionMinutes = $state<Record<string, number>>({});

  // Notifications & Toasts
  toasts = $state<ToastItem[]>([]);
  desktopNotifications = $state<DesktopNotification[]>([]);
  doNotDisturb = $state(loadLocalJson("consoleplus.doNotDisturb", false));
  notificationHistory = $state<ToastItem[]>([]);

  // Settings deep-link
  settingsInitialSection = $state<
    | "users" | "system" | "games" | "appearance" | "theme" | "network" | "integrations" | "controller" | "apps" | "displays"
    | "modes" | "bluetooth" | "notifications" | "input" | "defaults" | "power" | "datetime" | "storage" | "library" | "achievements"
    | "media" | "themes" | "accessibility" | null
  >(null);
  settingsEditGameId = $state<string | null>(null);

  // 12-hour light PS5 clock ("8:06 PM")
  clockText = $state<string>("");
  private clockTimer: ReturnType<typeof setInterval> | null = null;
  private toastTimers = new Map<string, ReturnType<typeof setTimeout>>();
  private introTimers: Array<ReturnType<typeof setTimeout>> = [];

  recentGames = $derived.by(() => {
    const timestamp = (game: Game) => {
      const time = Date.parse(game.lastPlayed ?? "");
      return Number.isFinite(time) ? time : -Infinity;
    };
    return [...this.games].sort((a, b) => timestamp(b) - timestamp(a)
      || a.title.localeCompare(b.title) || a.id.localeCompare(b.id));
  });
  orderedGames = $derived.by(() => {
    const pinned = new Set(this.pinnedGameIds);
    return [...this.recentGames.filter(g => pinned.has(g.id)), ...this.recentGames.filter(g => !pinned.has(g.id))];
  });

  // 1:1 PS5 Games Crossbar Ribbon:
  // [0] PlayStation Store -> [1] Welcome Hub -> [2..N+1] Games -> [Last] Game Library
  ribbonItems = $derived.by<HomeRibbonItem[]>(() => {
    const pinnedSet = new Set(this.pinnedGameIds);
    return [
      { id: "sys-store", kind: "store", title: "PlayStation Store" },
      { id: "sys-explore", kind: "explore", title: "Explore" },
      ...this.orderedGames.map(
        (g): HomeRibbonItem => ({
          id: g.id,
          kind: "game",
          title: g.title,
          game: g,
          pinned: pinnedSet.has(g.id),
        })
      ),
      { id: "ps-plus", kind: "service", title: "PlayStation Plus" },
      { id: "cloud", kind: "service", title: "Cloud Gaming" },
      ...(this.showWelcomeOnHome ? [{ id: "sys-welcome", kind: "welcome", title: "Welcome" } as const] : []),
      { id: "sys-library", kind: "library", title: "Game Library" },
    ];
  });

  activeRibbonItem = $derived.by<HomeRibbonItem>(() => {
    const found = this.ribbonItems.find((item) => item.id === this.focusedRibbonId);
    if (found) return found;
    return this.ribbonItems[1];
  });

  focusedGame = $derived<Game | null>(
    this.games.find((g) => g.id === this.focusedGameId) ??
      this.orderedGames[0] ??
      null
  );

  runningGame = $derived<Game | null>(
    this.runningGameId
      ? this.games.find((g) => g.id === this.runningGameId) ?? null
      : null
  );

  focusedMediaApp = $derived<MediaApp | null>(
    this.mediaApps.find((m) => m.id === this.focusedMediaId) ??
      this.mediaApps[0] ??
      null
  );

  actionableToast = $derived<ToastItem | null>(
    this.toasts.find((t) => t.kind === "game-found") ?? null
  );

  private trophySets = $derived.by(() => {
    const sets = new Map<string | null, Achievement[]>();
    for (const entry of this.achievements) {
      const list = sets.get(entry.gameId);
      if (list) list.push(entry);
      else sets.set(entry.gameId, [entry]);
    }
    return new Map([...sets].map(([id, entries]) => [id, achievementSummary(entries)]));
  });

  trophiesFor(id: string | null) {
    return this.trophySets.get(id) ?? achievementSummary([]);
  }

  trophyCabinet = $derived.by(() => {
    const { earned: totals } = achievementSummary(this.achievements);
    const points = totals.platinum * 300 + totals.gold * 90 + totals.silver * 30 + totals.bronze * 15;
    return { totals, level: 1 + Math.floor(points / 60), nextLevelPct: Math.round((points % 60) / 60 * 100) };
  });

  async refreshAchievements() {
    const request = ++this.achievementRequest;
    try {
      const entries = await get_achievements();
      if (request === this.achievementRequest) this.achievements = entries;
    } catch (error) {
      this.reportCommandError("Could not load trophies", error);
    }
  }

  async syncAchievements(automatic = false) {
    this.syncingAchievements++;
    try {
      const status = await sync_achievements(automatic);
      if (status) {
        this.syncStatus = status;
        await this.refreshAchievements();
      }
    } catch (error) {
      this.syncStatus = error instanceof Error ? error.message : "Could not sync achievements.";
      this.pushToast({ kind: "info", title: "Achievement sync incomplete", subtitle: this.syncStatus });
      await this.refreshAchievements();
    } finally {
      this.syncingAchievements--;
    }
  }

  openStatistics(gameId: string | null = null) {
    this.statsGameId = gameId;
    this.openOverlay("statistics");
  }

  totalPlaytimeHours = $derived.by(() => {
    const mins = this.games.reduce((acc, g) => acc + (g.playtimeMinutes || 0), 0);
    return Math.round((mins / 60) * 10) / 10;
  });

  private attachRecoveredGame({ id, mapped, waiting }: ConsolePlusEventMap["game:recovered"]) {
    if (this.runningGameId) return;
    this.stage = "main";
    this.homeIntroPhase = "ready";
    if (!mapped) {
      this.launchingGameId = id;
      this.waitingForGameWindow = waiting;
      return;
    }
    this.launchingGameId = null;
    this.waitingForGameWindow = false;
    this.runningGameId = id;
    this.enterGameSuspend();
  }

  async init(): Promise<() => void> {
    this.updateClock();
    this.startClockTimer();

    let linkVersion = 0;
    const unsubs = await Promise.all([
      listen_event("controller:link", (link) => {
        linkVersion++;
        this.controllerLink = link;
        if (link === "connected") this.revealControllerNotice();
      }),
      listen_event("game:overlay", (open) => {
        if (!this.runningGameId) return;
        if (open) {
          this.stage = "main";
          this.homeIntroPhase = "ready";
          this.controlCenterFromGame = true;
          this.exitGameSuspend();
          playControlCenter(true);
          this.openOverlay("control-center", {
            dockId: "cc-dock-switcher",
            focusId: "cc-card-game-primary",
          });
        } else {
          this.closeAllOverlays();
          this.enterGameSuspend();
        }
      }),
      listen_event("game:home", () => {
        if (!this.runningGameId) return;
        this.stage = "main";
        this.homeIntroPhase = "ready";
        this.goHome();
      }),
      listen_event("game:recovered", (id) => this.attachRecoveredGame(id)),
      listen_event("game:waiting", (id) => {
        if (this.launchingGameId === id) this.waitingForGameWindow = true;
      }),
      listen_event("game:launch-ended", ({ id, closed }) => {
        if (this.launchingGameId !== id) return;
        this.launchingGameId = null;
        this.waitingForGameWindow = false;
        this.closingGameId = null;
        this.keyboardLaunch = false;
        if (!closed) {
          const title = this.games.find((game) => game.id === id)?.title ?? "game";
          this.reportCommandError(`Could not launch ${title}`, new Error("The game exited before opening a window."));
        }
      }),
      listen_event("game:started", ({ id }) => {
        this.launchingGameId = null;
        this.waitingForGameWindow = false;
        this.runningGameId = id;
        this.runningStartedAt = Date.now();
        this.closeAllOverlays();
        this.hubScrolled = false;
        this.clearIntroTimers();
        this.enterGameSuspend();
      }),
      listen_event("game:exited", ({ id, sessionMinutes, unlocks }) => {
        this.lastSessionMinutes = {
          ...this.lastSessionMinutes,
          [id]: sessionMinutes,
        };
        const nowIso = new Date().toISOString();
        this.games = this.games.map((g) =>
          g.id === id
            ? {
                ...g,
                playtimeMinutes: g.playtimeMinutes + sessionMinutes,
                lastPlayed: nowIso,
              }
            : g
        );
        if (this.overlay) this.closeAllOverlays();
        this.keyboardLaunch = false;
        this.controlCenterFromGame = false;
        this.runningGameId = null;
        this.closingGameId = null;
        this.runningStartedAt = null;
        this.launchingGameId = null;
        this.stage = "main";
        this.homeIntroPhase = "ready";
        this.focusedGameId = id;
        this.focusedRibbonId = id;
        this.exitGameSuspend();
        const finishedGame = this.games.find((g) => g.id === id);
        if (finishedGame) {
          this.pushToast({
            title: `${finishedGame.title}`,
            subtitle: `Game closed • ${sessionMinutes}m session`,
            kind: "session",
          });
        }
        for (const entry of unlocks ?? []) {
          this.pushToast({ kind: "trophy", title: entry.title, subtitle: entry.gameId ? finishedGame?.title : "Library milestone" });
        }
        void this.refreshAchievements();
      }),
      listen_event("system:status", (status) => {
        const wasConnected = Boolean(this.systemStatus.controller?.connected);
        this.systemStatus = status;
        const nowConnected = Boolean(status.controller?.connected);
        setBackendController(!IS_MOCK && nowConnected);
        if (!wasConnected && nowConnected) {
          this.revealControllerNotice();
        }
      }),
      listen_event("media:nowPlaying", (np) => {
        this.mprisNowPlaying = np;
        this.mprisReceivedAt = Date.now();
      }),
      // Media keys from the phone remote.
      listen_event("media:action", (action) => {
        const resolved = action === "toggle" ? (this.nowPlaying?.playing ? "pause" : "play") : action;
        void this.sendMediaControl(resolved, true);
      }),
      listen_event("drive:gameFound", (found) => {
        this.pushToast({
          title: `New game found: ${found.title}`,
          subtitle: "Add to Home?",
          kind: "game-found",
          foundGame: found,
        });
      }),
      listen_event("desktop:notification", (notification) => {
        const existing = this.desktopNotifications.some((item) => item.id === notification.id);
        this.desktopNotifications = [notification, ...this.desktopNotifications.filter((item) => item.id !== notification.id)].slice(0, 40);
        if (!existing && !this.doNotDisturb && this.windowRevealed && !this.sessionLocked) {
          this.pushToast({ title: notification.title, subtitle: notification.app, kind: "info" }, undefined, false);
        }
      }),
      listen_event("desktop:notification-closed", (id) => {
        this.desktopNotifications = this.desktopNotifications.filter((item) => item.id !== id);
      }),
      listen_event("session:locked", (locked) => { this.sessionLocked = locked; }),
      listen_event("desktop:mode", (active) => { this.desktopMode = { ...this.desktopMode, active }; }),
      listen_event("apps:boxes", (view) => this.applyBoxes(view)),
      listen_event("polkit:request", (request) => {
        if (this.polkitRequests.some((view) => view.request.cookie === request.cookie)) return;
        this.polkitRequests = [...this.polkitRequests, { request, prompt: null, promptCount: 0, message: null, busy: false }];
      }),
      listen_event("polkit:prompt", ({ cookie, text, echo }) => {
        this.updatePolkit(cookie, (view) => ({ ...view, prompt: { text, echo }, promptCount: view.promptCount + 1, busy: false }));
      }),
      listen_event("polkit:message", ({ cookie, text, error }) => {
        this.updatePolkit(cookie, (view) => ({ ...view, message: { text, error }, busy: error ? false : view.busy }));
      }),
      listen_event("polkit:done", ({ cookie }) => this.finishPolkit(cookie)),
      listen_event("osk:visible", (visible) => { this.oskOpen = visible; }),
      listen_event("apps:box-menu", () => this.showBoxMenu()),
      listen_event("apps:box-closed", ({ name, opened }) => {
        if (!opened) this.pushToast({ kind: "info", title: `${name} didn't open a window`, subtitle: "It may have opened in an app that was already running." });
      }),
      listen_event("deck:shown", (visible) => {
        this.windowRevealed = visible;
        if (visible) this.revealControllerNotice();
      }),
    ]);

    void desktop_notifications().then((items) => {
      const known = new Set(this.desktopNotifications.map((item) => item.id));
      this.desktopNotifications = [...this.desktopNotifications, ...items.filter((item) => !known.has(item.id))].slice(0, 40);
    }).catch(() => {});
    void running_game().then((id) => { if (id) this.attachRecoveredGame(id); }).catch(() => {});
    void app_boxes().then((view) => this.applyBoxes(view)).catch(() => {});
    const version = linkVersion;
    get_controller_link()
      .then((link) => {
        if (linkVersion === version) this.controllerLink = link;
      })
      .catch(() => {
        if (linkVersion === version) this.controllerLink = "unavailable";
      });

    const [games, media, status, settings, consoleSession, windowShown] = await Promise.allSettled([
      get_games(),
      get_media_apps(),
      get_system_status(),
      get_settings(),
      is_console_session(),
      is_window_shown(),
    ]);
    if (games.status === "fulfilled") {
      this.games = games.value;
      void this.refreshAchievements();
      const defaultGame = this.orderedGames[0];
      this.focusedGameId ||= defaultGame?.id ?? "";
    }
    if (media.status === "fulfilled") {
      this.mediaApps = [...media.value, ...LIBRARY_TILES];
      this.focusedMediaId ||= media.value[0]?.id ?? "";
    }
    if (status.status === "fulfilled") {
      this.systemStatus = status.value;
      setBackendController(!IS_MOCK && (status.value.controller?.connected ?? false));
    }
    if (settings.status === "fulfilled") {
      this.settings = settings.value;
      if (settings.value.steamApiKey || (settings.value.raApiKey && settings.value.raUsername)) void this.syncAchievements(true);
      this.applySettingsSideEffects(settings.value);
      // Home opens on the mode's tab.
      if (this.stage !== "main") this.activeTab = MODES[settings.value.mode ?? "gaming"].tab;
    }
    if (consoleSession.status === "fulfilled") {
      this.consoleSession = consoleSession.value;
    }
    if (windowShown.status === "fulfilled" && windowShown.value) {
      this.windowRevealed = true;
    }
    for (const result of [games, media, status, settings, consoleSession]) {
      if (result.status === "rejected") {
        this.reportCommandError("Could not load Console+ data", result.reason);
      }
    }

    return () => {
      this.stopClockTimer();
      this.clearIntroTimers();
      for (const timer of this.toastTimers.values()) clearTimeout(timer);
      this.toastTimers.clear();
      clearTimeout(this.noticeTimer);
      unsubs.forEach((fn) => fn());
    };
  }

  revealControllerNotice(durationMs = 3600): void {
    clearTimeout(this.noticeTimer);
    this.showControllerNotice = true;
    this.noticeTimer = setTimeout(() => {
      this.showControllerNotice = false;
    }, durationMs);
  }

  applySettingsSideEffects(s: Settings): void {
    setSoundVolume(s.soundVolume);
    setHomeMusicEnabled(s.homeMusic !== false);
    setLightweightAudio(Boolean(s.lightweight));
    if (typeof document !== "undefined") {
      const root = document.documentElement.style;
      root.setProperty("--accent", s.accentColor);
      const channels = hexChannels(s.accentColor);
      if (channels) root.setProperty("--accent-rgb", channels);
      else root.removeProperty("--accent-rgb");
    }
  }

  /** Once per computer: point out lightweight mode where it helps (8 GB of memory or less,
   *  or only integrated graphics). */
  async suggestLightweight(): Promise<void> {
    if (this.settings.lightweight || loadLocalJson("consoleplus.lightweightSuggested", false)) return;
    let about: Awaited<ReturnType<typeof about_system>>;
    try {
      about = await about_system();
    } catch {
      return;
    }
    const smallMemory = about.memoryBytes > 0 && about.memoryBytes <= 8 * 1024 ** 3;
    const integratedOnly = about.gpus.length > 0
      && !about.gpus.some((gpu) => /nvidia|geforce|quadro|radeon (rx|pro)|\barc\b/i.test(gpu));
    if (!smallMemory && !integratedOnly) return;
    saveLocalJson("consoleplus.lightweightSuggested", true);
    this.pushToast({
      kind: "info",
      title: "Lightweight mode can make Console+ smoother here",
      subtitle: `${smallMemory ? "This computer has 8 GB of memory or less." : "This computer has integrated graphics."} Turn it on in Settings > Modes.`,
    });
  }

  setOnlineStatus(status: OnlinePresence): void {
    this.onlineStatus = status;
    saveLocalJson("consoleplus.online", status);
  }

  async refreshMicrophone(): Promise<void> {
    try { this.micMuted = (await audio_state()).micMuted; }
    catch { this.micMuted = null; }
  }

  async toggleMicMute(): Promise<void> {
    try {
      const current = (await audio_state()).micMuted;
      if (current === null) throw new Error("No default microphone is available.");
      this.micMuted = (await mute_microphone(!current)).micMuted;
    } catch (error) {
      await this.refreshMicrophone();
      this.reportCommandError("Could not change microphone mute", error);
    }
  }

  togglePinGame(id: string): void {
    const exists = this.pinnedGameIds.includes(id);
    this.pinnedGameIds = exists
      ? this.pinnedGameIds.filter((x) => x !== id)
      : [id, ...this.pinnedGameIds];
    saveLocalJson("consoleplus.pinned", this.pinnedGameIds);
    const g = this.games.find((item) => item.id === id);
    if (g) {
      this.pushToast({
        title: exists ? `Unpinned ${g.title}` : `Kept ${g.title} in Home`,
        subtitle: exists ? "Standard recent order restored" : "Pinned to front of Games row",
        kind: "info",
      });
    }
  }

  isGamePinned(id: string): boolean {
    return this.pinnedGameIds.includes(id);
  }

  setWelcomeOnHome(show: boolean): void {
    this.showWelcomeOnHome = show;
    saveLocalJson("consoleplus.welcomeOnHome", show);
    if (!show && this.focusedRibbonId === "sys-welcome") {
      this.focusedRibbonId = "sys-explore";
      focusManager.rememberZoneFocus("main", "home-tiles", "ribbon-tile-sys-explore");
    }
  }

  openStory(story: ExploreStory): void {
    this.articleStory = story;
    this.openOverlay("explore-story");
  }

  cycleWelcomeWallpaper(): void {
    const order: WelcomeWallpaper[] = ["cobalt", "golden", "nebula", "shapes", "obsidian"];
    const next = order[(order.indexOf(this.welcomeWallpaper) + 1) % order.length];
    this.welcomeWallpaper = next;
    saveLocalJson("consoleplus.wallpaper", next);
  }

  setWelcomeWallpaper(wp: WelcomeWallpaper): void {
    this.welcomeWallpaper = wp;
    saveLocalJson("consoleplus.wallpaper", wp);
  }

  private clearIntroTimers(): void {
    for (const t of this.introTimers) clearTimeout(t);
    this.introTimers = [];
  }

  // -------------------------------------------------------------------------
  // Boot -> Profile -> PS5 Small-Ribbon-Sweep & Enlarge Handoff
  // -------------------------------------------------------------------------

  completeBoot(): void {
    if (this.stage !== "boot") return;
    this.stage = "profile";
    focusManager.setBaseScope("profile", `profile-${PROFILES[0].id}`);
  }

  /** The one answer to "how much motion": lightweight mode, then the setting, then the system. */
  get effectsMode(): "full" | "reduced" | "off" {
    if (this.settings.lightweight) return "off";
    const preference = this.settings.effects;
    if (preference && preference !== "system") return preference;
    return this.systemReducedMotion ? "reduced" : "full";
  }

  /** Follows the system's reduced-motion preference and remembers the last pad's family. */
  watchPreferences(): () => void {
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const update = () => { this.systemReducedMotion = media.matches; };
    update();
    media.addEventListener("change", update);
    const stopFamily = $effect.root(() => {
      $effect(() => {
        const pad = this.systemStatus.controller;
        const family = pad?.connected && pad.family ? pad.family : familyFromGamepadId(controllerState.gamepadId);
        if (family && family !== this.lastFamily) {
          this.lastFamily = family;
          saveLocalJson("consoleplus.lastFamily", family);
        }
      });
    });
    return () => {
      media.removeEventListener("change", update);
      stopFamily();
    };
  }

  selectProfile(profile: UserProfile): void {
    if (this.profileDissolving) return;
    playLoginToHome();
    this.clearIntroTimers();

    this.activeProfile = profile;
    this.activeTab = "games";
    this.hubScrolled = false;

    this.focusedGameId = this.orderedGames[0]?.id ?? "";
    this.focusedRibbonId = "sys-explore";
    this.exploreStory = 0;
    setTimeout(() => void this.suggestLightweight(), 6000);

    const fullIntro = this.effectsMode === "full";
    this.homeIntroPhase = fullIntro ? "pre" : "ready";
    this.profileDissolving = fullIntro;
    this.stage = "main";

    const firstTileId = `ribbon-tile-${this.focusedRibbonId}`;
    focusManager.rememberZoneFocus("main", "explore-news", "news-0");
    focusManager.rememberZoneFocus("main", "home-actions", "home-play-btn");
    focusManager.rememberZoneFocus("main", "home-tiles", firstTileId);
    focusManager.setBaseScope("main", firstTileId);
    if (!fullIntro) {
      activate_mock_home_events();
      return;
    }

    this.introTimers.push(
      setTimeout(() => {
        if (this.stage === "main" && !this.suspendedForGame) {
          this.homeIntroPhase = "sweep";
        }
      }, HOME_INTRO_SWEEP_AT_SECONDS * 1000)
    );

    this.introTimers.push(
      setTimeout(() => {
        this.profileDissolving = false;
      }, 500)
    );

    this.introTimers.push(
      setTimeout(() => {
        if (this.stage === "main" && !this.suspendedForGame) {
          this.homeIntroPhase = "expand";
        }
      }, 3290)
    );

    this.introTimers.push(
      setTimeout(() => {
        if (this.stage === "main") {
          this.homeIntroPhase = "ready";
        }
        if (this.controllerLink === "connected") this.revealControllerNotice();
        activate_mock_home_events();
      }, 3810)
    );
  }

  updateProfileAvatar(avatarUrl: string | null): void {
    const profile = PROFILES.find((item) => item.id === this.activeProfile.id);
    if (!profile) throw new Error("The active profile could not be found.");
    const saved = loadLocalJson<Record<string, string>>("consoleplus.profile-avatars", {});
    const avatars = typeof saved === "object" && saved !== null && !Array.isArray(saved) ? saved : {};
    if (avatarUrl) avatars[profile.id] = avatarUrl;
    else delete avatars[profile.id];
    if (typeof localStorage === "undefined") {
      throw new Error("Local storage is unavailable.");
    }
    try {
      localStorage.setItem("consoleplus.profile-avatars", JSON.stringify(avatars));
    } catch (error) {
      throw new Error(`Could not save the profile photo: ${error instanceof Error ? error.message : String(error)}`);
    }
    if (avatarUrl) profile.avatarUrl = avatarUrl;
    else delete profile.avatarUrl;
    this.activeProfile = { ...profile };
  }

  switchProfileScreen(): void {
    this.clearIntroTimers();
    this.profileDissolving = false;
    this.hubScrolled = false;
    this.closeAllOverlays();
    this.stage = "profile";
    focusManager.setBaseScope("profile", `profile-${this.activeProfile.id}`);
  }

  // -------------------------------------------------------------------------
  // Tabs, Game Hub Dive & Overlays
  // -------------------------------------------------------------------------

  setTab(tab: MainTab, fromShoulder = false): void {
    if (this.activeTab === tab) return;
    const dir: -1 | 1 = MAIN_TABS.indexOf(tab) > MAIN_TABS.indexOf(this.activeTab) ? 1 : -1;
    this.tabSlideDir = dir;
    this.tabAnimTick += 1;
    this.hubScrolled = false;

    if (fromShoulder) playTab(dir);
    else playSelect();
    this.activeTab = tab;

    if (fromShoulder && this.overlay === null && this.stage === "main") {
      queueMicrotask(() => {
        if (tab === "games") {
          const targetId = `ribbon-tile-${this.focusedRibbonId || "sys-explore"}`;
          focusManager.focusZone("home-tiles", targetId, false);
        } else if (tab === "apps") {
          focusManager.focusZone("apps", this.focusedAppId ? `app-tile-${this.focusedAppId}` : "top-tab-apps", false);
        } else {
          const targetId = this.focusedMediaApp
            ? `media-tile-${this.focusedMediaApp.id}`
            : "top-tab-media";
          focusManager.focusZone("media-tiles", targetId, false);
        }
      });
    }
  }

  async loadDesktopApps(): Promise<void> {
    try {
      this.desktopApps = await desktop_apps();
    } catch (error) {
      this.pushToast({ kind: "info", title: "Apps couldn't load", subtitle: String(error) });
    } finally {
      this.desktopAppsLoaded = true;
    }
  }

  toggleAppPin(id: string): void {
    const pinned = this.appPins.includes(id);
    this.appPins = pinned ? this.appPins.filter((pin) => pin !== id) : [id, ...this.appPins];
    saveLocalJson("consoleplus.appPins", this.appPins);
    const app = this.desktopApps.find((entry) => entry.id === id);
    this.pushToast({ kind: "info", title: pinned ? "Unpinned from Apps" : "Pinned to Apps", subtitle: app?.name ?? id }, undefined, false);
  }

  async openDesktopApp(app: DesktopApp): Promise<void> {
    this.appRecent = [app.id, ...this.appRecent.filter((id) => id !== app.id)].slice(0, 8);
    saveLocalJson("consoleplus.appRecent", this.appRecent);
    // Already open: show its box rather than starting a second copy.
    const open = this.appBoxes.find((box) => box.appId === app.id);
    if (open) {
      void this.runBoxAction(() => show_app_box(open.unit));
      return;
    }
    const fullByDefault = app.group === "games" || (this.mode === "entertainment" && app.group === "media");
    const layout = this.appLayouts[app.id] ?? (fullByDefault ? "full" : "boxed");
    try {
      await launch_desktop_app(app.id, layout);
    } catch (error) {
      this.pushToast({ kind: "info", title: `${app.name} couldn't open`, subtitle: String(error) });
    }
  }

  get mode(): ConsoleMode {
    return this.settings.mode ?? "gaming";
  }

  powerProfiles = $state<PowerProfiles | null>(null);

  async refreshPowerProfiles(): Promise<void> {
    this.powerProfiles = await power_profiles().catch(() => null);
  }

  /** Switches mode: Home's tab, Do Not Disturb and the power profile follow it. */
  async setMode(mode: ConsoleMode): Promise<void> {
    if (mode === this.mode) return;
    const spec = MODES[mode];
    if (!(await this.updateSettings({ mode }))) return;
    this.activeTab = spec.tab;
    if (this.doNotDisturb !== spec.doNotDisturb) {
      this.doNotDisturb = spec.doNotDisturb;
      saveLocalJson("consoleplus.doNotDisturb", spec.doNotDisturb);
    }
    if (this.powerProfiles?.available.includes(spec.power) && this.powerProfiles.active !== spec.power) {
      try {
        await set_power_profile(spec.power);
      } catch (error) {
        this.reportCommandError("Couldn't change the power profile", error);
      }
      await this.refreshPowerProfiles();
    }
    this.pushToast({ kind: "info", title: `${spec.title} mode`, subtitle: spec.detail }, undefined, false);
  }

  private applyBoxes(view: BoxesView): void {
    this.appBoxes = view.boxes;
    this.shownBoxes = view.shown;
    if (view.shown.length === 0) this.hideBoxMenu();
    else if (this.overlay !== null) this.closeAllOverlays();
  }

  /** Called when the backend raised the shell over the box, or the shell was clicked. */
  showBoxMenu(): void {
    if (this.shownBoxes.length === 0 || this.boxMenuOpen) return;
    this.boxMenuOpen = true;
    playControlCenter(true);
    focusManager.pushScope("box", "box-menu-return");
  }

  private hideBoxMenu(): void {
    if (!this.boxMenuOpen) return;
    this.boxMenuOpen = false;
    focusManager.popScope("box");
  }

  openBoxMenu(): void {
    if (this.shownBoxes.length === 0) return;
    void open_app_box_menu().catch((error) => this.reportCommandError("Couldn't open the app menu", error));
  }

  /** Back to the app: the box comes forward again and gets the keyboard. */
  /** Offers Square or Triangle to an on-screen keyboard; true when one took it. */
  private keyboardShortcut(button: ControllerButton): boolean {
    const event = new CustomEvent<ControllerButton>("consoleplus:keyboard-shortcut", { detail: button, cancelable: true });
    window.dispatchEvent(event);
    return event.defaultPrevented;
  }

  private updatePolkit(cookie: string, change: (view: PolkitView) => PolkitView): void {
    this.polkitRequests = this.polkitRequests.map((view) => (view.request.cookie === cookie ? change(view) : view));
  }

  respondPolkit(cookie: string, answer: string): void {
    this.updatePolkit(cookie, (view) => ({ ...view, busy: true, message: null }));
    polkit_respond(cookie, answer).catch((error: unknown) => {
      const text = error instanceof Error ? error.message : String(error);
      this.updatePolkit(cookie, (view) => ({ ...view, busy: false, message: { text, error: true } }));
    });
  }

  cancelPolkit(cookie = this.polkitRequests[0]?.request.cookie): void {
    if (!cookie) return;
    playBack();
    void polkit_cancel(cookie);
    // polkit:done follows; drop it now so the dialog doesn't linger if that's lost.
    this.finishPolkit(cookie);
  }

  private finishPolkit(cookie: string): void {
    const before = this.polkitRequests.length;
    this.polkitRequests = this.polkitRequests.filter((view) => view.request.cookie !== cookie);
    // The prompt lifted the console above a boxed app; give the screen back to it.
    if (before > 0 && this.polkitRequests.length === 0 && this.shownBoxes.length > 0 && !this.boxMenuOpen) {
      const unit = this.shownBoxes[0];
      void this.runBoxAction(() => show_app_box(unit));
    }
  }

  /** Box menu → Keyboard: back to the app, with the keyboard over it. */
  openAppKeyboard(unit = this.shownBoxes[0]): void {
    if (!unit) return;
    playSelect();
    this.hideBoxMenu();
    void this.runBoxAction(async () => {
      await show_app_box(unit);
      await open_osk();
    });
  }

  returnToBox(unit = this.shownBoxes[0]): void {
    if (!unit) return;
    playBack();
    this.hideBoxMenu();
    void this.runBoxAction(() => show_app_box(unit));
  }

  setBoxLayout(unit: string, layout: BoxLayout): void {
    const box = this.appBoxes.find((entry) => entry.unit === unit);
    if (box && (layout === "boxed" || layout === "full")) {
      this.appLayouts = { ...this.appLayouts, [box.appId]: layout };
      saveLocalJson("consoleplus.appLayouts", this.appLayouts);
    }
    playSelect();
    this.hideBoxMenu();
    void this.runBoxAction(() => set_app_box_layout(unit, layout));
  }

  boxesHome(): void {
    playSelect();
    this.hideBoxMenu();
    void this.runBoxAction(() => app_boxes_home());
  }

  closeBox(unit: string): void {
    playSelect();
    this.hideBoxMenu();
    void this.runBoxAction(() => close_app_box(unit));
  }

  private async runBoxAction(action: () => Promise<void>): Promise<void> {
    try {
      await action();
    } catch (error) {
      this.reportCommandError("Couldn't change the app", error);
    }
  }

  setHubScrolled(scrolled: boolean): void {
    this.hubScrolled = scrolled;
  }

  openOverlay(
    kind: NonNullable<OverlayKind>,
    opts?: {
      section?:
        | "users"
        | "system"
        | "games"
        | "appearance"
        | "network"
        | "integrations"
        | "controller"
        | "apps"
        | "displays"
        | "modes" | "bluetooth" | "notifications" | "input" | "defaults" | "power" | "datetime" | "storage" | "library" | "achievements" | "media" | "themes"
        | "accessibility";
      editGameId?: string | null;
      dockId?: string;
      focusId?: string;
      trophyGameId?: string | null;
    }
  ): void {
    if (kind === "settings") this.settingsInitialSection = opts?.section ?? null;
    if (opts?.editGameId !== undefined) this.settingsEditGameId = opts.editGameId;
    if (opts?.dockId) this.controlCenterInitialDock = opts.dockId;
    else if (kind === "control-center") this.controlCenterInitialDock = "cc-dock-home";
    if (opts?.trophyGameId !== undefined) this.trophiesTargetGameId = opts.trophyGameId;

    if (this.overlay === kind) return;

    const existing = this.overlayStack.indexOf(kind);
    if (existing >= 0) {
      const firstCovered = this.overlayStack[existing + 1];
      this.overlayStack = this.overlayStack.slice(0, existing + 1);
      focusManager.popScope(firstCovered);
      return;
    }
    this.overlayStack = [...this.overlayStack, kind];
    const initialId =
      opts?.focusId ??
      (kind === "trophies" && this.trophiesTargetGameId ? `tr-game-${this.trophiesTargetGameId}` :
       kind === "control-center" ? this.controlCenterInitialDock : undefined);
    focusManager.pushScope(kind, initialId);
  }

  closeOverlay(silent = false): void {
    if (!this.overlay) return;
    const closing = this.overlay;
    if (!silent) {
      if (closing === "control-center") playControlCenter(false);
      else playBack();
    }
    this.overlayStack = this.overlayStack.slice(0, -1);
    if (closing === "settings") this.settingsEditGameId = null;
    focusManager.popScope(closing);
  }

  closeAllOverlays(): void {
    const first = this.overlayStack[0];
    if (!first) return;
    this.overlayStack = [];
    this.settingsEditGameId = null;
    focusManager.popScope(first);
  }

  toggleControlCenter(dockId = "cc-dock-home"): void {
    if (this.stage !== "main" && !this.suspendedForGame) return;

    if (this.suspendedForGame) {
      this.controlCenterFromGame = true;
      this.exitGameSuspend();
      playControlCenter(true);
      this.openOverlay("control-center", {
        dockId: "cc-dock-switcher",
        focusId: this.runningGameId ? "cc-card-game-primary" : dockId,
      });
      return;
    }

    if (this.overlay === "control-center") {
      this.closeOverlay();
      if (this.runningGameId && this.controlCenterFromGame) {
        this.returnToGame();
      }
    } else {
      if (!this.overlayStack.includes("control-center")) this.controlCenterFromGame = false;
      playControlCenter(true);
      this.openOverlay("control-center", {
        dockId,
        focusId: this.runningGameId ? "cc-card-game-primary" : dockId,
      });
    }
  }

  goHome(): void {
    if (this.stage !== "main") return;
    this.controlCenterFromGame = false;
    if (this.suspendedForGame) this.exitGameSuspend();
    this.closeAllOverlays();
    this.activeTab = "games";
    this.hubScrolled = false;
    this.focusedRibbonId = this.runningGameId || this.focusedRibbonId || "sys-explore";
    queueMicrotask(() => focusManager.focus("ribbon-tile-" + this.focusedRibbonId));
  }

  focusGameOnHome(gameId: string): void {
    this.activeTab = "games";
    this.hubScrolled = false;
    this.focusedGameId = gameId;
    this.focusedRibbonId = gameId;
    this.closeAllOverlays();
    queueMicrotask(() => {
      focusManager.focus(`ribbon-tile-${gameId}`, { playSound: false });
    });
  }

  // -------------------------------------------------------------------------
  // Suspend / Resume on game:started & game:exited
  // -------------------------------------------------------------------------

  private returnToGame(): void {
    this.enterGameSuspend();
    if (!IS_MOCK)
      void resume_game().catch((error) => {
        this.exitGameSuspend();
        this.openOverlay("control-center", {
          dockId: "cc-dock-switcher",
          focusId: "cc-card-game-primary",
        });
        this.reportCommandError("Could not resume game", error);
      });
  }

  private enterGameSuspend(): void {
    this.suspendedForGame = true;
    this.stopClockTimer();
    setInputSuspended(true);
    setAudioSuspended(true);
    if (typeof document !== "undefined") {
      document.documentElement.classList.add("is-game-suspended");
    }
  }

  private exitGameSuspend(keepAudioMuted = false): void {
    this.suspendedForGame = false;
    setInputSuspended(false);
    if (!keepAudioMuted) {
      setAudioSuspended(false);
    }
    if (typeof document !== "undefined") {
      document.documentElement.classList.remove("is-game-suspended");
    }
    this.updateClock();
    this.startClockTimer();
    if (this.stage === "main" && !this.overlay) {
      const targetId = `ribbon-tile-${this.focusedRibbonId || "sys-explore"}`;
      void tick().then(() => {
        if (!this.suspendedForGame && !this.overlay) focusManager.restoreOrFocusFirst("main", targetId, true);
      });
    }
  }

  // -------------------------------------------------------------------------
  // Actions & Backend Calls (100% preserving Tauri Contract & Error Handling)
  // -------------------------------------------------------------------------

  async triggerLaunchGame(id: string): Promise<void> {
    if (this.launchingGameId || this.closingGameId || this.drivePrompt || this.checkingDrive) return;
    if (this.runningGameId === id) {
      this.closeAllOverlays();
      this.returnToGame();
      return;
    }
    const game = this.games.find((g) => g.id === id);
    if (!game) return;

    // PS5 Switcher behavior: cleanly close the currently running game before launching another
    if (this.runningGameId && this.runningGameId !== id) {
      await this.triggerCloseGame({ silent: true });
      for (let i = 0; i < 40 && this.runningGameId; i++) {
        await new Promise((r) => setTimeout(r, 100));
      }
      if (this.runningGameId) return;
    }

    // Games on an external drive need it connected first.
    this.checkingDrive = true;
    const drive = await game_drive(id).catch((): GameDrive | null => null);
    this.checkingDrive = false;
    if (this.launchingGameId || this.drivePrompt) return;
    if (drive && !drive.connected) {
      this.openDrivePrompt(game.id, game.title, drive.label);
      return;
    }
    this.launchDrive = drive ? { gameId: id, label: drive.label } : null;

    this.keyboardLaunch = controllerState.lastInput === "desktop";
    playLaunch();
    this.launchingGameId = id;
    this.waitingForGameWindow = false;
    this.hubScrolled = false;
    this.closeAllOverlays();

    try {
      await launch_game(id, this.keyboardLaunch);
    } catch (err) {
      this.launchingGameId = null;
      this.waitingForGameWindow = false;
      this.keyboardLaunch = false;
      this.reportCommandError(`Could not launch ${game.title}`, err);
    }
  }

  private openDrivePrompt(gameId: string, title: string, label: string): void {
    playNotify();
    this.closeAllOverlays();
    this.drivePrompt = { gameId, title, label, connected: false };
    const token = ++this.drivePromptToken;
    void this.pollDrivePrompt(token);
  }

  /** Checks for the drive about once a second; once it is mounted, launches the game. */
  private async pollDrivePrompt(token: number): Promise<void> {
    const prompt = this.drivePrompt;
    if (!prompt || token !== this.drivePromptToken) return;
    const drive = await game_drive(prompt.gameId).catch((): GameDrive | null => null);
    if (token !== this.drivePromptToken) return;
    if (!drive?.connected) {
      this.drivePromptTimer = setTimeout(() => void this.pollDrivePrompt(token), 1100);
      return;
    }
    this.drivePrompt = { ...prompt, connected: true };
    playSelect();
    // Let the plug go in and the drive light up, then start the game.
    this.drivePromptTimer = setTimeout(() => {
      if (token !== this.drivePromptToken) return;
      this.drivePrompt = null;
      void this.triggerLaunchGame(prompt.gameId);
    }, 2100);
  }

  cancelDrivePrompt(): void {
    if (!this.drivePrompt) return;
    this.drivePromptToken++;
    clearTimeout(this.drivePromptTimer);
    this.drivePrompt = null;
    playBack();
  }

  async triggerCloseGame(opts?: { silent?: boolean }): Promise<void> {
    const targetId = this.runningGameId ?? this.launchingGameId;
    if (!targetId || this.closingGameId) return;
    this.closingGameId = targetId;
    if (!opts?.silent) {
      playSelect();
    }
    try {
      await close_game();
    } catch (err) {
      this.closingGameId = null;
      this.reportCommandError("Could not close game", err);
    }
  }

  endMockSessionIfApplicable(): void {
    void this.triggerCloseGame();
  }

  triggerMockDriveDiscovery(): void {
    if (!IS_MOCK) return;
    simulate_mock_drive_scan();
  }

  async createGame(input: NewGameInput): Promise<Game> {
    const created = await add_game(input);
    this.games = [created, ...this.games.filter((g) => g.id !== created.id)];
    void this.refreshAchievements();
    this.focusedGameId = created.id;
    this.focusedRibbonId = created.id;
    return created;
  }

  /** Adds a cloud title from its link; throws with the reason when the link is refused. */
  async addCloudGame(service: string, title: string, link: string): Promise<Game> {
    const created = await add_cloud_game(service, title, link);
    this.games = [created, ...this.games.filter((g) => g.id !== created.id)];
    void this.refreshAchievements();
    this.pushToast({ title: "Added to your library", subtitle: created.title, kind: "info" });
    return created;
  }

  /** Re-reads the library (after a rescan, say). */
  async reloadGames(): Promise<void> {
    try {
      this.games = await get_games();
      await this.refreshAchievements();
    } catch (error) {
      this.reportCommandError("Could not load the library", error);
    }
  }

  async setRetroGameId(id: string, raId: number | null) {
    const updated = await set_ra_game_id(id, raId);
    this.games = this.games.map(g => g.id === id ? updated : g);
    await this.refreshAchievements();
  }

  async saveEditedGame(game: Game): Promise<Game> {
    const updated = await update_game(game);
    this.games = this.games.map((g) => (g.id === updated.id ? updated : g));
    return updated;
  }

  async deleteGame(id: string): Promise<boolean> {
    try {
      await remove_game(id);
      this.games = this.games.filter((g) => g.id !== id);
      void this.refreshAchievements();
      if (this.focusedGameId === id) {
        this.focusedGameId = this.orderedGames[0]?.id ?? "";
      }
      if (this.focusedRibbonId === id) {
        this.focusedRibbonId = this.orderedGames[0]?.id ?? "sys-explore";
      }
      return true;
    } catch (error) {
      this.reportCommandError("Could not remove the game", error);
      return false;
    }
  }

  async refreshGameArt(id: string): Promise<void> {
    try {
      const updated = await fetch_art(id);
      this.games = this.games.map((g) => (g.id === id ? updated : g));
      this.pushToast({
        title: "Artwork updated",
        subtitle: updated.title,
        kind: "info",
      });
    } catch (error) {
      this.reportCommandError("Could not fetch artwork", error);
    }
  }

  async triggerMediaApp(app: MediaApp): Promise<void> {
    if (app.kind === "library") {
      playSelect();
      this.mediaLibraryTab = app.id === "library-music" ? "music" : "videos";
      // Its tabs switch on focus, so focus starts on the chosen one.
      this.openOverlay("media-library", { focusId: this.mediaLibraryTab === "music" ? "lib-tab-1" : "lib-tab-0" });
      return;
    }
    playLaunch();
    // Its own sound takes over from Console+'s music.
    localPlayer.pause();
    try {
      await launch_media_app(app.id);
      this.pushToast({
        title: `Opening ${app.name}`,
        kind: "launch",
      });
    } catch (error) {
      this.reportCommandError(`Could not launch ${app.name}`, error);
    }
  }

  /** True when the controls act on Console+'s own music player. */
  get localPlayerShown(): boolean {
    return this.nowPlaying?.player === "Console+" && Boolean(localPlayer.current);
  }

  async sendMediaControl(action: MediaControlAction, silent = false): Promise<void> {
    if (!silent) playSelect();
    if (this.localPlayerShown) {
      if (action === "next") void localPlayer.next();
      else if (action === "prev") void localPlayer.previous();
      else if ((action === "play") !== localPlayer.playing) localPlayer.toggle();
      return;
    }
    try {
      await media_control(action);
    } catch (error) {
      if (!silent) this.reportCommandError("Could not control playback", error);
    }
  }

  /** Moves playback by `offsetMs` (negative: back). */
  async seekMedia(offsetMs: number): Promise<void> {
    playSelect();
    if (this.localPlayerShown) {
      localPlayer.seek(offsetMs);
      return;
    }
    const np = this.mprisNowPlaying;
    if (np) {
      const now = Date.now();
      const position = Math.max(0, this.positionNow(now) + offsetMs);
      this.mprisNowPlaying = { ...np, positionMs: np.lengthMs ? Math.min(np.lengthMs, position) : position };
      this.mprisReceivedAt = now;
    }
    try {
      await media_seek(offsetMs);
    } catch (error) {
      this.reportCommandError("Could not seek", error);
    }
  }

  async playVideo(file: MediaFile): Promise<void> {
    playLaunch();
    localPlayer.pause();
    try {
      await play_video(file.path);
      this.pushToast({ title: `Playing ${file.title}`, subtitle: "Press Circle (Back) to stop.", kind: "launch" });
    } catch (error) {
      this.reportCommandError(`Could not play ${file.title}`, error);
    }
  }

  async updateSystemVolume(vol: number): Promise<void> {
    const clamped = Math.max(0, Math.min(100, Math.round(vol)));
    this.systemStatus = {
      ...this.systemStatus,
      volume: clamped,
      muted: clamped === 0,
    };
    try {
      await set_volume(clamped);
    } catch (error) {
      this.reportCommandError("Could not set volume", error);
      this.systemStatus = await get_system_status().catch(() => this.systemStatus);
    }
  }

  async updateSettings(patch: Partial<Settings>): Promise<boolean> {
    const previous = this.settings;
    const next: Settings = { ...previous, ...patch };
    this.settings = next;
    this.applySettingsSideEffects(next);
    try {
      // A plain copy: nested lists and maps in Settings are reactive proxies here.
      await save_settings($state.snapshot(next) as Settings);
      return true;
    } catch (error) {
      if (this.settings === next) {
        this.settings = previous;
        this.applySettingsSideEffects(previous);
      }
      this.reportCommandError("Could not save settings", error);
      return false;
    }
  }

  async refreshDesktopMode(): Promise<void> {
    try {
      const { available, active, reason } = await desktop_mode_state();
      this.desktopMode = { available, active, reason };
    } catch {
      // Keeps the last known state.
    }
  }

  /** Switches between the console and the account's own desktop, in the Console+ session. */
  async toggleDesktopMode(): Promise<void> {
    playSelect();
    const entering = !this.desktopMode.active;
    this.closeAllOverlays();
    try {
      if (entering) await enter_desktop_mode();
      else await exit_desktop_mode();
      this.desktopMode = { ...this.desktopMode, active: entering };
    } catch (error) {
      this.reportCommandError(entering ? "Desktop mode didn't start" : "Couldn't return to the console", error);
    }
  }

  async executePowerAction(action: PowerAction): Promise<void> {
    playSelect();
    this.closeAllOverlays();
    const labels: Record<PowerAction, string> = {
      sleep: "Entering Rest Mode…",
      restart: "Restarting Console+…",
      shutdown: "Turning Off Console+…",
      exitToDesktop: this.consoleSession ? "Signing out…" : "Returning to Desktop…",
    };
    try {
      await power_action(action);
      this.pushToast({ title: labels[action], kind: "info" });
    } catch (error) {
      this.reportCommandError("Could not complete the power action", error);
    }
  }

  reportCommandError(title: string, error: unknown): void {
    const subtitle = error instanceof Error ? error.message : String(error);
    console.error(`[Console+] ${title}`, error);
    this.pushToast({ title, subtitle, kind: "info" });
  }

  // -------------------------------------------------------------------------
  // Toasts
  // -------------------------------------------------------------------------

  toggleDoNotDisturb(): void {
    this.doNotDisturb = !this.doNotDisturb;
    saveLocalJson("consoleplus.doNotDisturb", this.doNotDisturb);
    if (this.doNotDisturb) {
      for (const toast of this.toasts) this.dismissToast(toast.id);
    }
  }

  pushToast(item: Omit<ToastItem, "id" | "createdAt">, durationMs?: number, record = true): void {
    const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
    const toast: ToastItem = {
      ...item,
      id,
      createdAt: Date.now(),
    };
    if (record) this.notificationHistory = [toast, ...this.notificationHistory].slice(0, 20);
    if (this.doNotDisturb) return;
    this.toasts = [toast, ...this.toasts].slice(0, 3);

    if (!this.suspendedForGame) {
      playNotify();
    }

    const ttl = durationMs ?? (item.kind === "game-found" ? 16000 : 4800);
    const timer = setTimeout(() => {
      this.dismissToast(id);
    }, ttl);
    this.toastTimers.set(id, timer);
  }

  dismissToast(id: string): void {
    const timer = this.toastTimers.get(id);
    if (timer) {
      clearTimeout(timer);
      this.toastTimers.delete(id);
    }
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  async acceptFoundGameToast(toast: ToastItem): Promise<void> {
    if (!toast.foundGame) return;
    playSelect();
    const fg = toast.foundGame;
    try {
      const created = await this.createGame({
        title: fg.title,
        source: "drive",
        launchCmd: fg.suggestedCmd,
        workingDir: fg.path,
        useGamescope: false,
        art: {},
      });
      this.dismissToast(toast.id);
      this.notificationHistory = this.notificationHistory.filter(
        (n) => n.id !== toast.id
      );
      this.pushToast({
        title: `${created.title} added to Home`,
        subtitle: "Ready to play",
        kind: "info",
      });
    } catch (error) {
      this.reportCommandError("Could not add the discovered game", error);
    }
  }

  ignoreFoundGameToast(toast: ToastItem): void {
    playBack();
    this.dismissToast(toast.id);
    this.notificationHistory = this.notificationHistory.filter(
      (n) => n.id !== toast.id
    );
  }

  // -------------------------------------------------------------------------
  // Global Controller Button Router
  // -------------------------------------------------------------------------

  handleControllerButton(button: ControllerButton): void {
    if (this.sessionLocked) return;
    // A password prompt is modal: it takes every button until it's answered or cancelled.
    if (this.polkitRequests.length > 0) {
      if (button === "circle") this.cancelPolkit();
      else if (button === "square" || button === "triangle" || button === "l2") this.keyboardShortcut(button);
      else if (button === "up" || button === "down" || button === "left" || button === "right") {
        focusManager.move(button);
      } else if (button === "cross") focusManager.selectCurrent();
      return;
    }
    // The keyboard window handles the controller while it's up; Circle or PS put it away.
    if (this.oskOpen) {
      if (button === "circle" || button === "ps") void close_osk();
      return;
    }
    // Delete and Space on an on-screen keyboard, when one is showing.
    if ((button === "square" || button === "triangle" || button === "l2") && this.keyboardShortcut(button)) return;
    if (this.drivePrompt) {
      if (button === "circle" || button === "ps") this.cancelDrivePrompt();
      return;
    }
    if (button === "ps" && this.isControllerConnected && !this.suspendedForGame) {
      this.revealControllerNotice();
    }

    if (this.stage === "boot") {
      if (
        button === "cross" ||
        button === "circle" ||
        button === "options" ||
        button === "ps"
      ) {
        if (typeof window !== "undefined") {
          const ev = new CustomEvent("consoleplus:boot-advance", {
            detail: button,
            cancelable: true,
          });
          window.dispatchEvent(ev);
          if (!ev.defaultPrevented) {
            this.completeBoot();
          }
        } else {
          this.completeBoot();
        }
      }
      return;
    }

    if (this.stage === "profile" && button === "options") {
      window.dispatchEvent(new Event("consoleplus:profile-options"));
      return;
    }
    if (this.stage === "main" && !this.suspendedForGame && (this.homeIntroPhase === "pre" || this.homeIntroPhase === "sweep")) return;

    if (this.stage === "main" && this.shownBoxes.length > 0) {
      if (button === "ps") {
        if (this.boxMenuOpen) this.returnToBox();
        else this.openBoxMenu();
        return;
      }
      if (button === "circle" && this.boxMenuOpen) {
        this.returnToBox();
        return;
      }
      // Without the menu the box has the screen; only the menu takes input.
      if (!this.boxMenuOpen) return;
    }

    if (this.suspendedForGame) {
      if (button === "ps") {
        this.toggleControlCenter();
      } else if (button === "circle" && IS_MOCK) {
        this.endMockSessionIfApplicable();
      }
      return;
    }

    if (button === "ps" && this.stage === "main") {
      this.toggleControlCenter();
      return;
    }

    if (this.stage === "main" && this.overlay === null && this.themeInputSink?.(button)) return;

    if (
      button === "up" ||
      button === "down" ||
      button === "left" ||
      button === "right"
    ) {
      focusManager.move(button);
      return;
    }

    if (button === "cross") {
      focusManager.selectCurrent();
      return;
    }

    if (this.overlay === "control-center" && button === "options") {
      // The Control Center customises itself unless a game's Close Game shortcut applies.
      const ev = new CustomEvent("consoleplus:cc-options", { cancelable: true });
      window.dispatchEvent(ev);
      if (ev.defaultPrevented) return;
    }

    if (this.overlay === "control-center" && this.runningGameId && button === "options") {
      if (focusManager.focusedId === "cc-card-game-close") {
        void this.triggerCloseGame();
      } else {
        playSelect();
        focusManager.focus("cc-card-game-close", { playSound: false });
      }
      return;
    }

    if (this.overlay === "search" && (button === "square" || button === "triangle")) {
      window.dispatchEvent(
        new CustomEvent<ControllerButton>("consoleplus:osk-shortcut", {
          detail: button,
        })
      );
      return;
    }

    if (
      this.stage === "main" &&
      this.overlay === null &&
      this.activeTab === "games" &&
      this.activeRibbonItem.kind === "welcome" &&
      button === "triangle"
    ) {
      playSelect();
      this.cycleWelcomeWallpaper();
      return;
    }

    if (this.actionableToast && this.stage === "main" && this.overlay === null) {
      if (button === "square") {
        this.acceptFoundGameToast(this.actionableToast);
        return;
      }
      if (button === "triangle") {
        this.ignoreFoundGameToast(this.actionableToast);
        return;
      }
    }

    if (button === "circle") {
      const backEv = new CustomEvent("consoleplus:back", { cancelable: true });
      window.dispatchEvent(backEv);
      if (backEv.defaultPrevented) {
        return;
      }
      if (this.overlay !== null) {
        const wasControlCenterWithGame =
          this.overlay === "control-center" && this.controlCenterFromGame && Boolean(this.runningGameId);
        this.closeOverlay();
        if (wasControlCenterWithGame) {
          this.returnToGame();
        }
        return;
      }
      if (this.stage === "main") {
        if (this.hubScrolled) {
          playBack();
          this.hubScrolled = false;
          focusManager.focus("home-play-btn", { playSound: false });
          return;
        }
        const targetId =
          this.activeTab === "games"
            ? `ribbon-tile-${this.focusedRibbonId || "sys-explore"}`
            : this.focusedMediaApp
              ? `media-tile-${this.focusedMediaApp.id}`
              : undefined;
        if (targetId && focusManager.focusedId !== targetId) {
          playBack();
          focusManager.focus(targetId, { playSound: false });
        }
      }
      return;
    }

    if (this.stage === "main" && this.overlay === null) {
      if (button === "l1" || button === "r1") {
        const index = MAIN_TABS.indexOf(this.activeTab) + (button === "r1" ? 1 : -1);
        const tab = MAIN_TABS[Math.min(MAIN_TABS.length - 1, Math.max(0, index))];
        if (tab !== this.activeTab) this.setTab(tab, true);
        return;
      }
      if (button === "options" && this.activeTab === "apps" && this.focusedAppId) {
        playSelect();
        this.toggleAppPin(this.focusedAppId);
        return;
      }
      if (
        button === "options" &&
        this.activeTab === "games" &&
        this.activeRibbonItem.kind === "game"
      ) {
        playSelect();
        this.openOverlay("game-menu");
        return;
      }
    }
  }

  // -------------------------------------------------------------------------
  // Clock helper ("8:06 PM")
  // -------------------------------------------------------------------------

  private updateClock(): void {
    const now = new Date();
    this.clockText = now.toLocaleTimeString("en-US", {
      hour: "numeric",
      minute: "2-digit",
      hour12: true,
    });
  }

  private startClockTimer(): void {
    if (this.clockTimer) return;
    this.clockTimer = setInterval(() => {
      if (!this.suspendedForGame) {
        this.updateClock();
      }
    }, 15000);
  }

  private stopClockTimer(): void {
    if (this.clockTimer) {
      clearInterval(this.clockTimer);
      this.clockTimer = null;
    }
  }
}

export const deck = new ConsolePlusStore();
