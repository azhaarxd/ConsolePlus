<script lang="ts">
  import { onMount } from "svelte";
  import { IS_MOCK } from "../../api";
  import { focusManager, focusable } from "../../focus.svelte";
  import { deck, MODES, type OnlinePresence } from "../../state/deck.svelte";
  import { themes } from "../../state/themes.svelte";
  import PluginWidget from "../theme/PluginWidget.svelte";
  import type { ConsoleMode } from "../../types";
  import { playBack, playSelect } from "../../sound";
  import ActionHints from "../common/ActionHints.svelte";
  import ControllerLink from "../common/ControllerLink.svelte";
  import ProfileAvatar from "../common/ProfileAvatar.svelte";
  import NowPlayingCard from "../media/NowPlayingCard.svelte";
  import BatterySheet from "./cc/BatterySheet.svelte";
  import CustomiseSheet from "./cc/CustomiseSheet.svelte";
  import DisplaySheet from "./cc/DisplaySheet.svelte";
  import NetworkSheet from "./cc/NetworkSheet.svelte";
  import PerfFigures from "./cc/PerfFigures.svelte";
  import PerformanceSheet from "./cc/PerformanceSheet.svelte";
  import SoundExtras from "./cc/SoundExtras.svelte";
  import {
    CARD_LABELS, DOCK_LABELS, SHEET_LABELS, defaultCards, defaultDock,
    type CardId, type DockId, type SheetId,
  } from "./cc/layout";

  // The dock and cards follow Settings (Options customises them); Home and Power stay at
  // either end of the dock.
  const initialDockKey = (
    deck.controlCenterInitialDock.replace("cc-dock-", "") || "home"
  ) as DockId;

  let focusedDock = $state<DockId>(initialDockKey);
  let expandedNotification = $state<number>();
  let openSheet = $state<SheetId | null>(
    initialDockKey === "profile" ? "profile" : null
  );
  let soundExtras = $state<SoundExtras>();

  const dockItems = $derived(
    ((deck.settings.ccDock as DockId[] | null | undefined) ?? defaultDock())
      .filter((id) => id in DOCK_LABELS)
      .map((id) => ({ id, label: DOCK_LABELS[id] }))
  );
  const cardIds = $derived(
    ((deck.settings.ccCards as CardId[] | null | undefined) ?? defaultCards()).filter((id) => id in CARD_LABELS)
  );
  /** Focus columns each card's controls take, so left and right move across cards in order. */
  const CARD_WIDTH: Record<CardId, number> = { game: 1, trophies: 1, music: 3, status: 1, performance: 1 };
  const cardCol = $derived.by(() => {
    const cols = {} as Record<CardId, number>;
    let next = 0;
    for (const id of cardIds) {
      cols[id] = next;
      next += CARD_WIDTH[id];
    }
    return cols;
  });
  /** Where plugin widgets start: after every built-in card's columns. */
  const cardColumns = $derived(cardIds.reduce((total, id) => total + CARD_WIDTH[id], 0));
  /** Dock spacing in design pixels: tighter when there are many items. */
  const dockStep = $derived(dockItems.length > 12 ? 100 : 116);
  const sheetOffset = $derived.by(() => {
    const index = dockItems.findIndex((item) => item.id === openSheet);
    if (index < 0) return 0;
    const offset = (index - (dockItems.length - 1) / 2) * dockStep;
    // Keep the 500px sheet on screen.
    return Math.max(-680, Math.min(680, offset));
  });
  const MODE_ORDER: ConsoleMode[] = ["gaming", "entertainment", "productivity"];
  const POWER_NAMES: Record<string, string> = { "power-saver": "Power Saver", balanced: "Balanced", performance: "Performance" };

  const featuredGame = $derived(deck.runningGame ?? deck.focusedGame);
  const featuredTrophies = $derived(
    featuredGame ? deck.trophiesFor(featuredGame.id) : null
  );
  const isClosingRunningGame = $derived(
    Boolean(deck.runningGame && deck.closingGameId === deck.runningGame.id)
  );
  const sessionElapsedText = $derived.by(() => {
    if (!deck.runningGame) return "";
    if (!deck.runningStartedAt) return "Playing Now";
    const mins = Math.max(0, Math.floor((Date.now() - deck.runningStartedAt) / 60000));
    return mins > 0 ? `Playing Now • ${mins}m session` : "Playing Now • Just started";
  });

  function activateDock(id: DockId | SheetId) {
    playSelect();
    if (id === "home") {
      deck.goHome();
      return;
    }
    openSheet = openSheet === id ? null : id;
    if (openSheet) {
      queueMicrotask(() => {
        focusManager.focusZone("cc-sheet", undefined, false);
      });
    }
  }

  function closeSheetToDock() {
    if (!openSheet) return;
    const prev = openSheet;
    openSheet = null;
    playBack();
    queueMicrotask(() => {
      const target = dockItems.some((item) => item.id === prev) ? `cc-dock-${prev}` : `cc-dock-${focusedDock}`;
      focusManager.focus(target, { playSound: false });
    });
  }

  function setPresence(p: OnlinePresence) {
    playSelect();
    deck.setOnlineStatus(p);
  }

  onMount(() => {
    void deck.refreshPowerProfiles();
    void deck.refreshDesktopMode();
    if (openSheet === "profile") {
      queueMicrotask(() => {
        focusManager.focusZone("cc-sheet", undefined, false);
      });
    }
    const onBack = (ev: Event) => {
      if (deck.overlay !== "control-center") return;
      if (openSheet === "sound" && soundExtras?.back()) {
        ev.preventDefault();
        return;
      }
      if (openSheet !== null) {
        ev.preventDefault();
        closeSheetToDock();
      }
    };
    // Options customises, except over a game's own card, where it closes the game.
    const onOptions = (ev: Event) => {
      if (deck.overlay !== "control-center") return;
      const focused = focusManager.focusedId ?? "";
      if (deck.runningGame && !focused.startsWith("cc-dock-") && openSheet !== "customise") return;
      ev.preventDefault();
      activateDock("customise");
    };
    window.addEventListener("consoleplus:back", onBack);
    window.addEventListener("consoleplus:cc-options", onOptions);
    return () => {
      window.removeEventListener("consoleplus:back", onBack);
      window.removeEventListener("consoleplus:cc-options", onOptions);
    };
  });
  $effect(() => {
    if (openSheet === "mic") void deck.refreshMicrophone();
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="cc-scrim"
  class:is-over-game={deck.inGameOverlayActive}
  onclick={() => deck.toggleControlCenter()}
>


  <!-- Top-Right 1:1 PS5 Status Cluster: DualSense Battery + Wi-Fi + Online Avatar + Clock -->
  <div class="cc-top-right" onclick={(e) => e.stopPropagation()}>
    <ControllerLink
      compact
      battery
      keyboard={Boolean(deck.runningGameId && deck.keyboardLaunch)}
    />
    <span class="cc-wifi-icon" title={deck.systemStatus.wifi.ssid ?? "Network"}>
      <svg viewBox="0 0 24 24" width="19" height="19" fill="currentColor">
        <path d="M12 4.5C7 4.5 2.7 6.6 0 10l12 11.5L24 10c-2.7-3.4-7-5.5-12-5.5Z" />
      </svg>
    </span>
    <time class="cc-clock">{deck.clockText}</time>
  </div>

  <div class="cc-stage" onclick={(e) => e.stopPropagation()}>
    <!-- Upper Tier: Floating PS5 Portrait Modular Cards (272 x 348 px) -->
    {#if !openSheet}
      <section class="cc-cards-row" aria-label="Control Center Cards">
        {#each cardIds as card (card)}
        <!-- Card 1: Official Game Activity / Resume -->
        {#if card === "game"}
        {#if featuredGame}
          <div class="portrait-card">
            <div class="pcard-hero">
              {#if featuredGame.art.hero || featuredGame.art.grid}
                <img src={featuredGame.art.hero ?? featuredGame.art.grid} alt="" />
              {/if}
              <div class="pcard-shade"></div>
              <span class="pcard-tag" class:is-live={Boolean(deck.runningGame)}>
                {#if deck.runningGame}
                  <span class="live-dot" aria-hidden="true"></span>
                  IN PROGRESS
                {:else}
                  OFFICIAL ACTIVITY
                {/if}
              </span>
            </div>

            <div class="pcard-body">
              <strong>{featuredGame.title}</strong>
              <p>
                {deck.runningGame
                  ? sessionElapsedText
                  : `${Math.floor(featuredGame.playtimeMinutes / 60)}h played • Ready`}
              </p>

              <div class="pcard-actions">
                <button
                  class="pcard-btn is-primary ps-focus ps-has-frame"
                  style="--focus-radius: 999px"
                  use:focusable={{
                    id: "cc-card-game-primary",
                    scope: "control-center",
                    zone: "cc-cards",
                    row: 0,
                    col: cardCol.game,
                    downZone: deck.runningGame ? undefined : "cc-dock",
                    onSelect: () => {
                      deck.triggerLaunchGame(featuredGame.id);
                    },
                  }}
                >
                  <span class="ps-focus-frame" aria-hidden="true"></span>
                  <span>{deck.runningGame ? "Resume Game" : "Start Activity"}</span>
                </button>

                {#if deck.runningGame}
                  <button
                    class="pcard-btn is-danger ps-focus ps-has-frame"
                    style="--focus-radius: 999px"
                    disabled={isClosingRunningGame}
                    use:focusable={{
                      id: "cc-card-game-close",
                      scope: "control-center",
                      zone: "cc-cards",
                      row: 1,
                      col: cardCol.game,
                      downZone: "cc-dock",
                      onSelect: () => {
                        void deck.triggerCloseGame();
                      },
                    }}
                  >
                    <span class="ps-focus-frame" aria-hidden="true"></span>
                    <span>{isClosingRunningGame ? "Closing Game…" : "Close Game"}</span>
                  </button>
                {/if}
              </div>
            </div>
          </div>
        {/if}
        {:else if card === "trophies"}
        <!-- Card 2: Trophy Tracker Card -->
        <div class="portrait-card">
          <div class="pcard-hero is-trophy-tint">
            {#if featuredGame?.art.grid}
              <img src={featuredGame.art.grid} alt="" class="is-blurred-art" />
            {/if}
            <div class="pcard-shade"></div>
            <span class="pcard-tag">TROPHY TRACKER</span>
            <div class="floating-cup">
              <svg viewBox="0 0 24 24" width="34" height="34" fill="currentColor">
                <path d="M18 4V3H6v1H3v4c0 2.55 1.92 4.63 4.39 4.94A5.01 5.01 0 0 0 11 15.9V19H7v2h10v-2h-4v-3.1a5.01 5.01 0 0 0 3.61-2.96C19.08 12.63 21 10.55 21 8V4h-3Z" />
              </svg>
            </div>
          </div>
          <div class="pcard-body">
            <strong>Level {deck.trophyCabinet.level}</strong>
            <p>
              {featuredGame
                ? `${featuredTrophies?.progressPct ?? 0}% in ${featuredGame.title}`
                : "Local Trophies"}
            </p>
            <div class="pcard-actions">
              <button
                class="pcard-btn ps-focus ps-has-frame"
                style="--focus-radius: 999px"
                use:focusable={{
                  id: "cc-card-trophies-open",
                  scope: "control-center",
                  zone: "cc-cards",
                  row: 0,
                  col: cardCol.trophies,
                  downZone: "cc-dock",
                  onSelect: () => {
                    playSelect();
                    deck.openOverlay("trophies", {
                      trophyGameId: featuredGame?.id ?? null,
                    });
                  },
                }}
              >
                <span class="ps-focus-frame" aria-hidden="true"></span>
                <span>View Trophies</span>
              </button>
            </div>
          </div>
        </div>

        {:else if card === "music"}
        <!-- Card 3: Music / MPRIS -->
        <div class="portrait-card">
          <div class="pcard-hero is-music-tint">
            {#if deck.nowPlaying?.art}
              <img src={deck.nowPlaying.art} alt="" />
            {/if}
            <div class="pcard-shade"></div>
            <span class="pcard-tag">MUSIC</span>
          </div>
          <div class="pcard-body">
            <strong>{deck.nowPlaying?.title ?? "No Track Playing"}</strong>
            <p>{deck.nowPlaying?.artist ?? "Spotify / MPRIS Media"}</p>

            <div class="pcard-transport">
              <button
                class="mini-circle ps-focus"
                style="--focus-radius: 999px"
                aria-label="Previous"
                use:focusable={{
                  id: "cc-card-prev",
                  scope: "control-center",
                  zone: "cc-cards",
                  row: 0,
                  col: cardCol.music + 0,
                  downZone: "cc-dock",
                  onSelect: () => deck.sendMediaControl("prev"),
                }}
              >
                <svg viewBox="0 0 24 24" width="17" height="17" fill="currentColor">
                  <path d="M6 6h2v12H6V6zm3.5 6 8.5 6V6l-8.5 6z" />
                </svg>
              </button>
              <button
                class="mini-circle is-main ps-focus ps-has-frame"
                style="--focus-radius: 999px"
                aria-label="Play or Pause"
                use:focusable={{
                  id: "cc-card-play",
                  scope: "control-center",
                  zone: "cc-cards",
                  row: 0,
                  col: cardCol.music + 1,
                  downZone: "cc-dock",
                  onSelect: () =>
                    deck.sendMediaControl(deck.nowPlaying?.playing ? "pause" : "play"),
                }}
              >
                <span class="ps-focus-frame" aria-hidden="true"></span>
                {#if deck.nowPlaying?.playing}
                  <svg viewBox="0 0 24 24" width="19" height="19" fill="currentColor">
                    <path d="M6 5h4v14H6V5zm8 0h4v14h-4V5z" />
                  </svg>
                {:else}
                  <svg viewBox="0 0 24 24" width="19" height="19" fill="currentColor">
                    <path d="M8 5v14l11-7L8 5z" />
                  </svg>
                {/if}
              </button>
              <button
                class="mini-circle ps-focus"
                style="--focus-radius: 999px"
                aria-label="Next"
                use:focusable={{
                  id: "cc-card-next",
                  scope: "control-center",
                  zone: "cc-cards",
                  row: 0,
                  col: cardCol.music + 2,
                  downZone: "cc-dock",
                  onSelect: () => deck.sendMediaControl("next"),
                }}
              >
                <svg viewBox="0 0 24 24" width="17" height="17" fill="currentColor">
                  <path d="M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z" />
                </svg>
              </button>
            </div>
          </div>
        </div>

        {:else if card === "status"}
        <!-- Card 4: Console Status -->
        <div class="portrait-card">
          <div class="pcard-body is-full">
            <span class="pcard-tag-inline">CONSOLE STATUS</span>
            <div class="telemetry-rows">
              <div class="tel-row">
                <span>Network</span>
                <strong>
                  {deck.systemStatus.wifi.connected
                    ? (deck.systemStatus.wifi.ssid ?? "Online")
                    : "Offline"}
                </strong>
              </div>
              <div class="tel-row">
                <span>Audio Output</span>
                <strong>{deck.systemStatus.muted ? "Muted" : `${deck.systemStatus.volume}%`}</strong>
              </div>
              <div class="tel-row">
                <span>Microphone</span>
                <strong>{deck.micMuted === null ? "Unavailable" : deck.micMuted ? "Muted" : "Active"}</strong>
              </div>
              <div class="tel-row">
                <span>Controller</span>
                <strong>
                  {deck.systemStatus.controller?.connected
                    ? (deck.systemStatus.controller.battery != null ? `${deck.systemStatus.controller.battery}%` : "Connected")
                    : "Ready"}
                </strong>
              </div>
            </div>

            <div class="pcard-actions">
              <button
                class="pcard-btn ps-focus ps-has-frame"
                style="--focus-radius: 999px"
                use:focusable={{
                  id: "cc-card-sound-open",
                  scope: "control-center",
                  zone: "cc-cards",
                  row: 0,
                  col: cardCol.status,
                  downZone: "cc-dock",
                  onSelect: () => activateDock("sound"),
                }}
              >
                <span class="ps-focus-frame" aria-hidden="true"></span>
                <span>Sound & Mic</span>
              </button>
            </div>
          </div>
        </div>
        {:else if card === "performance"}
          <div class="portrait-card">
            <div class="pcard-body is-full">
              <span class="pcard-tag-inline">PERFORMANCE</span>
              <PerfFigures />
              <div class="pcard-actions">
                <button
                  class="pcard-btn ps-focus ps-has-frame"
                  style="--focus-radius: 999px"
                  use:focusable={{
                    id: "cc-card-perf-open",
                    scope: "control-center",
                    zone: "cc-cards",
                    row: 0,
                    col: cardCol.performance,
                    downZone: "cc-dock",
                    onSelect: () => activateDock("performance"),
                  }}
                >
                  <span class="ps-focus-frame" aria-hidden="true"></span>
                  <span>Performance</span>
                </button>
              </div>
            </div>
          </div>
        {/if}
        {/each}
        {#each themes.widgets("control-center") as item, index (item.key)}
          <PluginWidget plugin={item.plugin} widget={item.widget} url={item.url} variant="portrait"
            focus={{ id: `cc-plugin-${index}`, scope: "control-center", zone: "cc-cards", row: 0, col: cardColumns + index, downZone: "cc-dock" }} />
        {/each}
      </section>
    {:else}
      <!-- Compact PS5 Popover Quick-Sheet Anchored Above Dock -->
      <section class="cc-quick-sheet" data-focus-scroll aria-label="Quick Control Sheet" style="--dock-offset: {sheetOffset}px">
        <div class="sheet-head">
          <h3>{openSheet ? SHEET_LABELS[openSheet] : ""}</h3>
          <button class="sheet-back" onclick={closeSheetToDock}>✕</button>
        </div>

        {#if openSheet === "switcher"}
          <div class="sheet-list">
            {#if deck.runningGame}
              <div class="switcher-active-box">
                <div class="switcher-active-top">
                  {#if deck.runningGame.art.grid}
                    <img src={deck.runningGame.art.grid} alt="" class="sw-thumb" />
                  {/if}
                  <div class="sw-copy">
                    <strong>{deck.runningGame.title}</strong>
                    <span class="sw-live-label">Currently Playing</span>
                  </div>
                </div>
                <div class="switcher-active-actions">
                  <button
                    class="pcard-btn is-primary ps-focus ps-has-frame"
                    style="--focus-radius: 999px"
                    use:focusable={{
                      id: "cc-sw-resume-active",
                      scope: "control-center",
                      zone: "cc-sheet",
                      row: 0,
                      col: 0,
                      downZone: deck.games.length <= 1 ? "cc-dock" : undefined,
                      onSelect: () => {
                        deck.triggerLaunchGame(deck.runningGame!.id);
                      },
                    }}
                  >
                    <span class="ps-focus-frame" aria-hidden="true"></span>
                    <span>Resume Game</span>
                  </button>
                  <button
                    class="pcard-btn is-danger ps-focus ps-has-frame"
                    style="--focus-radius: 999px"
                    disabled={isClosingRunningGame}
                    use:focusable={{
                      id: "cc-sw-close-active",
                      scope: "control-center",
                      zone: "cc-sheet",
                      row: 0,
                      col: 1,
                      downZone: deck.games.length <= 1 ? "cc-dock" : undefined,
                      onSelect: () => {
                        void deck.triggerCloseGame();
                      },
                    }}
                  >
                    <span class="ps-focus-frame" aria-hidden="true"></span>
                    <span>{isClosingRunningGame ? "Closing…" : "Close Game"}</span>
                  </button>
                </div>
              </div>
            {/if}
            <button class="sheet-row-btn ps-focus" use:focusable={{
              id: "cc-desktop-apps", scope: "control-center", zone: "cc-sheet", row: 1, col: 0,
              downZone: "cc-dock", onSelect: () => deck.openOverlay("settings", { section: "apps" }),
            }}>Desktop apps and open windows</button>
            {#each deck.games.filter((g) => g.id !== deck.runningGameId) as g, idx (g.id)}
              <button
                class="switcher-game-row ps-focus"
                style="--focus-radius: 10px"
                use:focusable={{
                  id: `cc-sw-${g.id}`,
                  scope: "control-center",
                  zone: "cc-sheet",
                  row: idx + 2,
                  col: 0,
                  downZone: "cc-dock",
                  onSelect: () => {
                    deck.activeTab = "games";
                    deck.focusedGameId = g.id;
                    deck.focusedRibbonId = g.id;
                    deck.closeOverlay(true);
                    void deck.triggerLaunchGame(g.id);
                  },
                }}
              >
                {#if g.art.grid}
                  <img src={g.art.grid} alt="" class="sw-thumb" />
                {/if}
                <div class="sw-copy">
                  <strong>{g.title}</strong>
                  <span>{deck.runningGame ? "Close Current & Switch" : "Switch & Play"}</span>
                </div>
              </button>
            {/each}
          </div>
        {:else if openSheet === "gamebase"}
          <div class="sheet-kv-list">
            <div class="tel-row">
              <span>Local status</span>
              <strong style="color: var(--ps-online)">
                {deck.onlineStatus === "online"
                  ? "Online"
                  : deck.onlineStatus === "busy"
                    ? "Busy"
                    : "Appear Offline"}
              </strong>
            </div>
            <div class="tel-row">
              <span>Active Session</span>
              <strong>{deck.runningGame?.title ?? "On Home Screen"}</strong>
            </div>
            <div class="tel-row">
              <span>Network</span>
              <strong>{deck.systemStatus.wifi.ssid ?? "Connected"}</strong>
            </div>
          </div>
          <button
            class="sheet-row-btn ps-focus"
            style="--focus-radius: 10px"
            use:focusable={{
              id: "cc-gb-trophies",
              scope: "control-center",
              zone: "cc-sheet",
              row: 0,
              col: 0,
              downZone: "cc-dock",
              onSelect: () => {
                playSelect();
                deck.openOverlay("trophies");
              },
            }}
          >
            Compare Trophies & Progress
          </button>
        {:else if openSheet === "sound"}
          <button
            class="sheet-slider ps-focus"
            style="--focus-radius: 12px"
            use:focusable={{
              id: "cc-sheet-vol",
              scope: "control-center",
              zone: "cc-sheet",
              row: 0,
              col: 0,
              downZone: "cc-dock",
              onLeft: () => {
                deck.updateSystemVolume(deck.systemStatus.volume - 5);
                return true;
              },
              onRight: () => {
                deck.updateSystemVolume(deck.systemStatus.volume + 5);
                return true;
              },
              onSelect: () =>
                deck.updateSystemVolume(deck.systemStatus.volume === 0 ? 70 : 0),
            }}
          >
            <div class="row-between">
              <span>Speaker / Headphones Volume</span>
              <strong>{deck.systemStatus.muted ? "Muted" : `${deck.systemStatus.volume}%`}</strong>
            </div>
            <div class="bar-track">
              <div class="bar-fill" style="transform: scaleX({deck.systemStatus.volume / 100})"></div>
            </div>
          </button>

          <button
            class="sheet-slider ps-focus"
            style="--focus-radius: 12px"
            use:focusable={{
              id: "cc-sheet-sfx",
              scope: "control-center",
              zone: "cc-sheet",
              row: 1,
              col: 0,
              downZone: "cc-dock",
              onLeft: () => {
                deck.updateSettings({
                  soundVolume: Math.max(0, deck.settings.soundVolume - 5),
                });
                return true;
              },
              onRight: () => {
                deck.updateSettings({
                  soundVolume: Math.min(100, deck.settings.soundVolume + 5),
                });
                return true;
              },
              onSelect: () =>
                deck.updateSettings({
                  soundVolume: deck.settings.soundVolume === 0 ? 75 : 0,
                }),
            }}
          >
            <div class="row-between">
              <span>System Sound Effects</span>
              <strong>{deck.settings.soundVolume}%</strong>
            </div>
            <div class="bar-track">
              <div class="bar-fill" style="transform: scaleX({deck.settings.soundVolume / 100})"></div>
            </div>
          </button>
          <SoundExtras bind:this={soundExtras} startRow={2} />
        {:else if openSheet === "display"}
          <DisplaySheet />
        {:else if openSheet === "network"}
          <NetworkSheet />
        {:else if openSheet === "battery"}
          <BatterySheet />
        {:else if openSheet === "performance"}
          <PerformanceSheet />
        {:else if openSheet === "customise"}
          <CustomiseSheet />
        {:else if openSheet === "mode"}
          <div class="sheet-list">
            {#each MODE_ORDER as mode, row (mode)}
              <button
                class="sheet-row-btn mode-row ps-focus"
                class:is-current={deck.mode === mode}
                style="--focus-radius: 10px"
                use:focusable={{
                  id: `cc-sheet-mode-${mode}`,
                  scope: "control-center",
                  zone: "cc-sheet",
                  row,
                  col: 0,
                  downZone: row === MODE_ORDER.length - 1 ? "cc-dock" : undefined,
                  onSelect: () => {
                    playSelect();
                    void deck.setMode(mode);
                  },
                }}
              >
                <strong>{deck.mode === mode ? "✓ " : ""}{MODES[mode].title}</strong>
                <span>{MODES[mode].detail}</span>
              </button>
            {/each}
          </div>
          {#if deck.powerProfiles}
            <div class="sheet-kv-list">
              <div class="tel-row">
                <span>Power profile</span>
                <strong>{POWER_NAMES[deck.powerProfiles.active] ?? deck.powerProfiles.active}</strong>
              </div>
            </div>
          {/if}
        {:else if openSheet === "mic"}
          <div class="sheet-kv-list">
            <div class="tel-row">
              <span>Default microphone</span>
              <strong style="color: {deck.micMuted ? 'var(--ps-amber)' : 'var(--ps-online)'}">
                {deck.micMuted === null ? "Unavailable" : deck.micMuted ? "Muted" : "Live"}
              </strong>
            </div>
          </div>
          <button
            class="sheet-row-btn ps-focus"
            style="--focus-radius: 10px"
            use:focusable={{
              id: "cc-sheet-mic-toggle",
              scope: "control-center",
              zone: "cc-sheet",
              row: 0,
              col: 0,
              downZone: "cc-dock",
              onSelect: () => {
                playSelect();
                deck.toggleMicMute();
              },
            }}
          >
            {deck.micMuted ? "Unmute Microphone" : "Mute Microphone"}
          </button>
        {:else if openSheet === "music"}
          <NowPlayingCard
            scope="control-center"
            zone="cc-sheet"
            downZone="cc-dock"
            compact={true}
          />
        {:else if openSheet === "accessories"}
          <ControllerLink keyboard={Boolean(deck.runningGameId && deck.keyboardLaunch)} />
          <div class="sheet-kv-list">
            <div class="tel-row">
              <span>Battery Level</span>
              <strong>
                {deck.systemStatus.controller?.connected && deck.systemStatus.controller.battery != null
                  ? `${deck.systemStatus.controller.battery}%`
                  : "Charged"}
              </strong>
            </div>
          </div>
          <button
            class="sheet-row-btn ps-focus"
            style="--focus-radius: 10px"
            use:focusable={{
              id: "cc-sheet-ctrl-diag",
              scope: "control-center",
              zone: "cc-sheet",
              row: 0,
              col: 0,
              downZone: "cc-dock",
              onSelect: () => {
                playSelect();
                deck.openOverlay("settings", { section: "controller" });
              },
            }}
          >
            Controller Settings & Test
          </button>
        {:else if openSheet === "profile"}
          <div class="profile-sheet-head">
            <span
              class="ps-lg-avatar"
              style="--g1: {deck.activeProfile.gradient[0]}; --g2: {deck.activeProfile.gradient[1]}"
            >
              <ProfileAvatar profile={deck.activeProfile} />
            </span>
            <div>
              <strong>{deck.activeProfile.name}</strong>
              <span>{deck.activeProfile.handle} • Level {deck.trophyCabinet.level}</span>
            </div>
          </div>

          <div class="sheet-list">
            <button
              class="sheet-row-btn ps-focus"
              style="--focus-radius: 10px"
              use:focusable={{
                id: "cc-prof-online",
                scope: "control-center",
                zone: "cc-sheet",
                row: 0,
                col: 0,
                downZone: "cc-dock",
                onSelect: () =>
                  setPresence(
                    deck.onlineStatus === "online"
                      ? "busy"
                      : deck.onlineStatus === "busy"
                        ? "offline"
                        : "online"
                  ),
              }}
            >
              Online Status: {deck.onlineStatus === "online"
                ? "Online"
                : deck.onlineStatus === "busy"
                  ? "Busy"
                  : "Appear Offline"}
            </button>

            <button
              class="sheet-row-btn ps-focus"
              style="--focus-radius: 10px"
              use:focusable={{
                id: "cc-prof-trophies",
                scope: "control-center",
                zone: "cc-sheet",
                row: 1,
                col: 0,
                downZone: "cc-dock",
                onSelect: () => {
                  playSelect();
                  deck.openOverlay("trophies");
                },
              }}
            >
              Trophies
            </button>

            <button
              class="sheet-row-btn ps-focus"
              style="--focus-radius: 10px"
              use:focusable={{
                id: "cc-prof-switch",
                scope: "control-center",
                zone: "cc-sheet",
                row: 2,
                col: 0,
                downZone: "cc-dock",
                onSelect: () => {
                  playSelect();
                  deck.switchProfileScreen();
                },
              }}
            >
              Switch Local Profile
            </button>
          </div>
        {:else if openSheet === "notifications"}
          <div class="sheet-list">
            <button class="sheet-row-btn ps-focus" use:focusable={{
              id: "cc-do-not-disturb", scope: "control-center", zone: "cc-sheet", row: 0, col: 0,
              downZone: "cc-dock", onSelect: () => deck.toggleDoNotDisturb(),
            }}>Do Not Disturb · {deck.doNotDisturb ? "On" : "Off"}</button>
            {#each deck.desktopNotifications as item, index (item.id)}
              <button class="sheet-notif-item ps-focus" aria-expanded={expandedNotification === item.id}
                use:focusable={{
                  id: `cc-desktop-notification-${item.id}`, scope: "control-center", zone: "cc-sheet",
                  row: index + 1, col: 0,
                  onSelect: () => { expandedNotification = expandedNotification === item.id ? undefined : item.id; },
                }}>
                <div>
                  <strong>{item.title || item.app || "Notification"}</strong>
                  <span>{item.app}</span>
                  {#if expandedNotification === item.id && item.body}<span>{item.body}</span>{/if}
                </div>
              </button>
            {/each}
            {#if IS_MOCK}
              <button
                class="sheet-row-btn ps-focus"
                style="--focus-radius: 10px"
                use:focusable={{
                  id: "cc-sheet-mock-scan",
                  scope: "control-center",
                  zone: "cc-sheet",
                  row: deck.desktopNotifications.length + 1,
                  col: 0,
                  downZone: "cc-dock",
                  onSelect: () => deck.triggerMockDriveDiscovery(),
                }}
              >
                Simulate Discovered Game Alert
              </button>
            {/if}
            {#each deck.notificationHistory.slice(0, 5) as item, idx (item.id)}
              <div class="sheet-notif-item">
                <div>
                  <strong>{item.title}</strong>
                  {#if item.subtitle}<span>{item.subtitle}</span>{/if}
                </div>
                {#if item.kind === "game-found" && item.foundGame}
                  <button
                    class="pcard-btn is-primary ps-focus"
                    style="--focus-radius: 999px; width: auto; padding: 0 16px;"
                    use:focusable={{
                      id: `cc-sheet-add-${item.id}`,
                      scope: "control-center",
                      zone: "cc-sheet",
                      row: deck.desktopNotifications.length + idx + 2,
                      col: 0,
                      downZone: "cc-dock",
                      onSelect: () => deck.acceptFoundGameToast(item),
                    }}
                  >
                    Add
                  </button>
                {/if}
              </div>
            {/each}
            {#if deck.desktopNotifications.length === 0 && deck.notificationHistory.length === 0 && !IS_MOCK}
              <button
                class="sheet-row-btn ps-focus"
                style="--focus-radius: 10px"
                use:focusable={{
                  id: "cc-sheet-notif-close",
                  scope: "control-center",
                  zone: "cc-sheet",
                  row: 0,
                  col: 0,
                  downZone: "cc-dock",
                  onSelect: closeSheetToDock,
                }}
              >
                No Recent Notifications
              </button>
            {/if}
          </div>
        {:else if openSheet === "power"}
          <div class="sheet-list">
            <button
              class="sheet-row-btn ps-focus"
              style="--focus-radius: 10px"
              use:focusable={{
                id: "cc-pwr-sleep",
                scope: "control-center",
                zone: "cc-sheet",
                row: 0,
                col: 0,
                downZone: "cc-dock",
                onSelect: () => deck.executePowerAction("sleep"),
              }}
            >
              Enter Rest Mode
            </button>
            <button
              class="sheet-row-btn ps-focus"
              style="--focus-radius: 10px"
              use:focusable={{
                id: "cc-pwr-shutdown",
                scope: "control-center",
                zone: "cc-sheet",
                row: 1,
                col: 0,
                downZone: "cc-dock",
                onSelect: () => deck.executePowerAction("shutdown"),
              }}
            >
              Turn Off Console+
            </button>
            <button
              class="sheet-row-btn ps-focus"
              style="--focus-radius: 10px"
              use:focusable={{
                id: "cc-pwr-restart",
                scope: "control-center",
                zone: "cc-sheet",
                row: 2,
                col: 0,
                downZone: "cc-dock",
                onSelect: () => deck.executePowerAction("restart"),
              }}
            >
              Restart Console+
            </button>
            <button
              class="sheet-row-btn ps-focus"
              style="--focus-radius: 10px"
              use:focusable={{
                id: "cc-pwr-desktop",
                scope: "control-center",
                zone: "cc-sheet",
                row: 3,
                col: 0,
                downZone: "cc-dock",
                onSelect: () => deck.executePowerAction("exitToDesktop"),
              }}
            >
              {deck.consoleSession ? "Sign Out to Startup" : "Return to Desktop"}
            </button>
            {#if deck.consoleSession && (deck.desktopMode.available || deck.desktopMode.active)}
              <button
                class="sheet-row-btn mode-row ps-focus"
                style="--focus-radius: 10px"
                disabled={Boolean(deck.runningGame) && !deck.desktopMode.active}
                use:focusable={{
                  id: "cc-pwr-desktop-mode",
                  scope: "control-center",
                  zone: "cc-sheet",
                  row: 4,
                  col: 0,
                  downZone: "cc-dock",
                  disabled: Boolean(deck.runningGame) && !deck.desktopMode.active,
                  onSelect: () => void deck.toggleDesktopMode(),
                }}
              >
                <strong>{deck.desktopMode.active ? "Return to Console Mode" : "Desktop Mode"}</strong>
                <span>
                  {deck.desktopMode.active
                    ? "Stops the desktop's apps and brings back the console"
                    : deck.runningGame ? "Close the game first" : "Your own Hyprland desktop, in this session"}
                </span>
              </button>
            {/if}
          </div>
        {/if}
      </section>
    {/if}

    <!-- Lower Tier: Exact 1:1 PS5 Centered Circular Icon Bar -->
    <div class="cc-dock-area">
      <nav class="cc-icon-bar" aria-label="Control Center Controls" style="--dock-gap: {dockStep - 60}px">
        {#each dockItems as item, idx (item.id)}
          <button
            class="dock-icon-btn ps-focus ps-has-frame"
            class:is-sheet-open={openSheet === item.id}
            class:is-mic-muted={item.id === "mic" && deck.micMuted}
            style="--focus-radius: 999px"
            aria-label={item.label}
            use:focusable={{
              id: `cc-dock-${item.id}`,
              scope: "control-center",
              zone: "cc-dock",
              row: 1,
              col: idx,
              upZone: openSheet ? "cc-sheet" : "cc-cards",
              onFocus: () => {
                focusedDock = item.id;
              },
              onSelect: () => activateDock(item.id),
            }}
          >
            <span class="ps-focus-frame" aria-hidden="true"></span>
            {#if item.id === "home"}
              <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M3 10.6 12 3l9 7.6V21h-6v-7H9v7H3Z"/></svg>
            {:else if item.id === "switcher"}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2">
                <rect x="3.5" y="6.5" width="12" height="12" rx="2.5" fill="currentColor" stroke="none" />
                <path d="M9.5 4.5h9a2 2 0 0 1 2 2v9" stroke-linecap="round" />
              </svg>
            {:else if item.id === "notifications"}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor">
                <path d="M12 21a2.3 2.3 0 0 0 2.3-2.3H9.7A2.3 2.3 0 0 0 12 21Zm6.3-5.2V11c0-3.1-1.7-5.6-4.6-6.3V4a1.7 1.7 0 1 0-3.4 0v.7C7.4 5.4 5.7 7.9 5.7 11v4.8L4 17.5v.8h16v-.8l-1.7-1.7Z" />
              </svg>
            {:else if item.id === "gamebase"}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor">
                <circle cx="9" cy="8.5" r="3.2" />
                <path d="M3.5 18.5c0-2.6 2.5-4.5 5.5-4.5s5.5 1.9 5.5 4.5v1h-11v-1Z" />
                <circle cx="16.5" cy="9.5" r="2.5" opacity="0.82" />
                <path d="M15 14.5c2.5.2 4.5 1.7 4.5 3.8v1.2h-3.2" opacity="0.82" />
              </svg>
            {:else if item.id === "music"}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor">
                <path d="M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6Z" />
              </svg>
            {:else if item.id === "sound"}
              <svg viewBox="0 0 24 24" width="23" height="23" fill="currentColor">
                <path d="M3 9v6h4l5 5V4L7 9H3Zm13.5 3A4.5 4.5 0 0 0 14 7.97v8.05c1.48-.73 2.5-2.25 2.5-4.02ZM14 3.23v2.06c2.89.86 5 3.54 5 6.71s-2.11 5.85-5 6.71v2.06c4.01-.91 7-4.49 7-8.77s-2.99-7.86-7-8.77Z" />
              </svg>
            {:else if item.id === "mic"}
              <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="2">
                <rect x="9" y="3" width="6" height="11" rx="3" fill="currentColor" stroke="none" />
                <path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" stroke-linecap="round" />
                {#if deck.micMuted}
                  <path d="M4 4L20 20" stroke="var(--ps-amber)" stroke-width="2.4" stroke-linecap="round" />
                {/if}
              </svg>
            {:else if item.id === "accessories"}
              <svg viewBox="0 0 24 24" width="24" height="24" fill="currentColor">
                <path d="M6.8 16.5c-1.4 0-2.3-1-2.3-2.3 0-1.2.4-3.1 1.1-4.5.7-1.2 1.8-1.7 3.1-1.7h6.6c1.3 0 2.4.5 3.1 1.7.7 1.4 1.1 3.3 1.1 4.5 0 1.3-.9 2.3-2.3 2.3-.9 0-1.6-.4-2.1-1.1l-1.1-1.4H10l-1.1 1.4c-.5.7-1.2 1.1-2.1 1.1Z" />
              </svg>
            {:else if item.id === "profile"}
              <span
                class="dock-avatar"
                style="--g1: {deck.activeProfile.gradient[0]}; --g2: {deck.activeProfile.gradient[1]}"
              >
                <ProfileAvatar profile={deck.activeProfile} />
              </span>
            {:else if item.id === "network"}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                <path d="M2.5 9a14 14 0 0 1 19 0M5.5 12.5a9.5 9.5 0 0 1 13 0M8.6 16a5 5 0 0 1 6.8 0" />
                <circle cx="12" cy="19.2" r="1.4" fill="currentColor" stroke="none" />
              </svg>
            {:else if item.id === "display"}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                <circle cx="12" cy="12" r="4" fill="currentColor" stroke="none" />
                <path d="M12 2.5v2.2M12 19.3v2.2M2.5 12h2.2M19.3 12h2.2M5.3 5.3l1.6 1.6M17.1 17.1l1.6 1.6M5.3 18.7l1.6-1.6M17.1 6.9l1.6-1.6" />
              </svg>
            {:else if item.id === "battery"}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2">
                <rect x="2.5" y="7" width="17" height="10" rx="2.2" />
                <path d="M21.5 10.5v3" stroke-linecap="round" />
                <rect x="5" y="9.5" width={Math.max(1, ((deck.systemStatus.battery?.percent ?? 100) / 100) * 12)} height="5" rx="1" fill="currentColor" stroke="none" />
              </svg>
            {:else if item.id === "performance"}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M3.5 17a8.5 8.5 0 1 1 17 0" />
                <path d="M12 17l4.2-5.2" />
                <circle cx="12" cy="17" r="1.6" fill="currentColor" stroke="none" />
              </svg>
            {:else if item.id === "mode"}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round">
                <path d="M4 7h10M18 7h2M4 17h2M10 17h10" />
                <circle cx="16" cy="7" r="2.2" />
                <circle cx="8" cy="17" r="2.2" />
              </svg>
            {:else}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.2">
                <path d="M12 3v9" stroke-linecap="round" />
                <path d="M17.66 6.34a8 8 0 1 1-11.32 0" stroke-linecap="round" />
              </svg>
            {/if}
          </button>
        {/each}
      </nav>

      <div class="dock-active-caption">
        {dockItems.find((d) => d.id === focusedDock)?.label ?? ""}
      </div>
    </div>
  </div>

  <div class="cc-bottom-hints">
    <ActionHints
      hints={deck.runningGame
        ? [
            { button: "cross", label: "Select" },
            { button: "options", label: "Close Game" },
            {
              button: "circle",
              label: openSheet ? "Back" : deck.inGameOverlayActive ? "Resume Game" : "Back",
            },
          ]
        : [
            { button: "cross", label: "Select" },
            { button: "options", label: "Customise" },
            { button: "circle", label: "Back" },
          ]}
    />
  </div>
</div>

<style>
  .cc-scrim {
    position: fixed;
    inset: 0;
    z-index: 65;
    background: linear-gradient(
      180deg,
      rgba(8, 9, 15, .24) 0%,
      rgba(8, 9, 15, .27) 42%,
      rgba(4, 5, 9, .85) 77%, #05060b 100%
    );

    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
    padding: 32px 80px 28px;
    animation: ccFade 300ms ease;
  }

  .cc-scrim.is-over-game {
    background: linear-gradient(
      180deg,
      rgba(6, 8, 14, 0.18) 0%,
      rgba(6, 8, 14, 0.34) 40%,
      rgba(5, 7, 12, 0.86) 76%,
      rgba(4, 5, 10, 0.96) 100%
    );
  }

  .cc-top-right {
    position: fixed;
    top: 28px;
    right: var(--safe-x);
    display: flex;
    align-items: center;
    gap: 20px;
  }

  .cc-wifi-icon {
    color: rgb(var(--fg-rgb) / 0.88);
    display: inline-flex;
    align-items: center;
  }

  .cc-clock {
    font-size: calc(31px * var(--text-scale, 1));
    font-weight: 300;
    color: rgb(var(--fg-rgb) / 0.94);
    font-variant-numeric: tabular-nums;
  }

  .cc-stage {
    width: 100%;
    max-width: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 68px;
    animation: ccRise 420ms var(--ease-ps-expo);
    will-change: transform, opacity;
  }

  .cc-cards-row { display: flex; width: 100%; align-items: flex-end; gap: 18px; }
  .portrait-card { position: relative; flex: 0 0 350px; height: 402px; border-radius: 14px; overflow: hidden;
    background: #1c1d21; display: flex; flex-direction: column; justify-content: flex-end;
    transition: height 240ms var(--ease-ps-expo), flex-basis 240ms var(--ease-ps-expo); }
  .portrait-card:has(:global([data-focused="true"])) { flex-basis: 430px; height: 506px; outline: 2px solid #b5b5c1; outline-offset: 4px; }
  .pcard-hero { position: absolute; inset: 0; background: #20212a; overflow: hidden; }

  .pcard-hero.is-music-tint {
    background: linear-gradient(135deg, #003791 0%, #0d121d 100%);
  }

  .pcard-hero.is-trophy-tint {
    background: linear-gradient(135deg, #3b2d12 0%, #10141e 100%);
  }

  .pcard-hero img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .pcard-hero img.is-blurred-art {
    opacity: 0.34;
    filter: blur(8px);
  }

  .floating-cup {
    position: absolute;
    inset: 0;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--trophy-gold);
    padding-top: 14px;
  }

  .pcard-shade {
    position: absolute;
    inset: 0;
    background: linear-gradient(
      180deg,
      rgba(12, 15, 22, 0.16) 0%,
      rgba(28, 30, 36, 0.98) 100%
    );
  }

  .pcard-tag {
    position: absolute;
    left: 24px;
    top: 22px;
    z-index: 2;
    font-size: calc(16px * var(--text-scale, 1));
    font-weight: 600;
    letter-spacing: 0.14em;
    color: rgb(var(--fg-rgb) / 0.82);
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .pcard-tag.is-live {
    color: var(--fg);
  }

  .live-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--ps-online);
    box-shadow: 0 0 10px var(--ps-online);
  }

  .pcard-tag-inline {
    font-size: calc(10.5px * var(--text-scale, 1));
    font-weight: 600;
    letter-spacing: 0.14em;
    color: var(--text-muted);
    margin-bottom: 6px;
  }

  .pcard-body {
    position: relative; z-index: 2;
    padding: 42px 24px 24px;
    background: linear-gradient(transparent, #121316dd 28%);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .pcard-body.is-full {
    height: 100%; padding-top: 28px;
  }

  .pcard-body strong {
    font-size: calc(25px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .pcard-body p {
    font-size: calc(20px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }

  .pcard-actions {
    margin-top: 15px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .pcard-btn {
    width: 100%;
    height: 40px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.1);
    font-size: calc(13.5px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .pcard-btn.is-primary {
    background: rgb(var(--fg-rgb) / 0.22);
  }

  .pcard-btn.is-danger {
    background: rgba(255, 77, 79, 0.22);
    color: #ff9a9c;
  }

  .pcard-transport {
    margin-top: auto;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 14px;
  }

  .mini-circle {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    background: rgb(var(--fg-rgb) / 0.1);
    color: var(--fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .mini-circle.is-main {
    width: 50px;
    height: 50px;
    background: rgb(var(--fg-rgb) / 0.22);
  }

  .telemetry-rows {
    margin-top: 8px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .tel-row,
  .cc-quick-sheet :global(.tel-row) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: calc(13.5px * var(--text-scale, 1));
  }

  .tel-row span,
  .cc-quick-sheet :global(.tel-row span) {
    color: var(--text-secondary);
    font-weight: 300;
  }

  .tel-row strong,
  .cc-quick-sheet :global(.tel-row strong) {
    font-size: calc(13.5px * var(--text-scale, 1));
    font-weight: 500;
  }

  /* Quick Sheet Popover */
  .cc-quick-sheet {
    position: relative; left: var(--dock-offset);
    width: 500px; max-height: 680px;
    padding: 20px 24px;
    border-radius: 16px;
    background: rgba(13, 27, 43, 0.89);
    backdrop-filter: blur(12px);
    border: 1px solid var(--border-bright);
    box-shadow: 0 28px 64px rgb(var(--shade-rgb) / 0.8);
    display: flex;
    flex-direction: column;
    gap: 14px;
    overflow-y: auto;
    transform-origin: bottom center;
    animation: sheetPop 340ms var(--ease-ps-expo);
  }

  :global(.is-ingame-overlay) .cc-quick-sheet {
    background: rgba(12, 23, 37, 0.95);
    backdrop-filter: none;
  }

  .sheet-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .sheet-head h3 {
    font-size: calc(28px * var(--text-scale, 1));
    font-weight: 400;
  }

  .sheet-back {
    font-size: calc(13px * var(--text-scale, 1));
    color: var(--text-muted);
    cursor: pointer;
  }

  .profile-sheet-head {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 4px 0;
  }

  .ps-lg-avatar {
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: linear-gradient(140deg, var(--g1), var(--g2));
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: calc(16px * var(--text-scale, 1));
    font-weight: 600;
    flex-shrink: 0;
  }

  .profile-sheet-head strong {
    display: block;
    font-size: calc(16px * var(--text-scale, 1));
    font-weight: 500;
  }

  .profile-sheet-head span {
    font-size: calc(12.5px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  .switcher-active-box {
    padding: 12px;
    border-radius: 12px;
    background: rgb(var(--fg-rgb) / 0.08);
    border: 1px solid rgb(var(--fg-rgb) / 0.14);
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-bottom: 4px;
  }

  .switcher-active-top {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .switcher-active-actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .sw-live-label {
    color: var(--ps-online) !important;
    font-weight: 500;
  }

  .switcher-game-row {
    width: 100%;
    padding: 8px 10px;
    border-radius: 10px;
    background: rgb(var(--fg-rgb) / 0.05);
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    cursor: pointer;
  }

  .switcher-game-row:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.15);
  }

  .sw-thumb {
    width: 42px;
    height: 42px;
    border-radius: 9px;
    object-fit: cover;
  }

  .sw-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .sw-copy strong {
    font-size: calc(14.5px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sw-copy span {
    font-size: calc(12px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  .cc-quick-sheet :global(.sheet-slider) {
    width: 100%;
    text-align: left;
    padding: 12px 14px;
    border-radius: 12px;
    background: rgb(var(--fg-rgb) / 0.06);
    display: flex;
    flex-direction: column;
    gap: 10px;
    cursor: pointer;
  }

  .cc-quick-sheet :global(.row-between) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: calc(14px * var(--text-scale, 1));
  }

  .cc-quick-sheet :global(.bar-track) {
    width: 100%;
    height: 5px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.14);
    overflow: hidden;
  }

  .cc-quick-sheet :global(.bar-fill) {
    width: 100%;
    height: 100%;
    background: var(--fg);
    transform-origin: left center;
  }

  .cc-quick-sheet :global(.sheet-kv-list),
  .cc-quick-sheet :global(.sheet-list) {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .cc-quick-sheet :global(.sheet-row-btn) {
    width: 100%;
    text-align: left;
    padding: 11px 14px;
    border-radius: 10px;
    background: rgb(var(--fg-rgb) / 0.06);
    font-size: calc(14.5px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--fg);
    cursor: pointer;
  }

  .cc-quick-sheet :global(.sheet-row-btn[data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.16);
  }

  .cc-quick-sheet :global(.mode-row) {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .cc-quick-sheet :global(.mode-row strong) { font-weight: 400; }
  .cc-quick-sheet :global(.mode-row span) { font-size: calc(12.5px * var(--text-scale, 1)); font-weight: 300; color: var(--text-muted); }
  .cc-quick-sheet :global(.mode-row.is-current strong) { color: var(--accent); }

  .sheet-notif-item {
    padding: 10px 12px;
    border-radius: 10px;
    background: rgb(var(--fg-rgb) / 0.05);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  button.sheet-notif-item { width: 100%; text-align: left; overflow-wrap: anywhere; }

  .sheet-notif-item span {
    display: block;
    font-size: calc(12px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  /* Lower Tier: Bare Circular White PS5 Icon Bar */
  .cc-dock-area {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }

  .cc-icon-bar {
    display: flex;
    align-items: center;
    gap: var(--dock-gap, 56px);
    padding: 4px;
  }

  .dock-icon-btn {
    width: 60px;
    height: 60px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: rgb(var(--fg-rgb) / 0.88);
    background: transparent;
    cursor: pointer;
  }

  .dock-icon-btn.is-mic-muted {
    background: rgba(245, 158, 11, 0.14);
  }

  .dock-icon-btn:global([data-focused="true"]),
  .dock-icon-btn.is-sheet-open {
    background: rgb(var(--fg-rgb) / 0.18);
    color: var(--fg);
    transform: scale3d(1.08, 1.08, 1);
  }

  .dock-icon-btn svg { width: 36px; height: 36px; }
  .dock-avatar {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    background: linear-gradient(140deg, var(--g1), var(--g2));
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: calc(12px * var(--text-scale, 1));
    font-weight: 600;
    color: var(--fg);
  }

  .dock-active-caption {
    height: 20px;
    font-size: calc(15px * var(--text-scale, 1));
    font-weight: 300;
    letter-spacing: 0.01em;
    color: rgb(var(--fg-rgb) / 0.92);
  }

  .cc-bottom-hints {
    position: fixed;
    right: var(--safe-x);
    bottom: 30px;
  }

  @keyframes ccFade {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @keyframes ccRise {
    from {
      opacity: 0;
      transform: translate3d(0, 26px, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }

  @keyframes sheetPop {
    from {
      opacity: 0;
      transform: scale3d(0.95, 0.95, 1) translate3d(0, 12px, 0);
    }
    to {
      opacity: 1;
      transform: scale3d(1, 1, 1) translate3d(0, 0, 0);
    }
  }
</style>
