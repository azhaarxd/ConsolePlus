<script lang="ts">
  import { onMount } from "svelte";
  import { storage_usage, type StorageVolume } from "../../api";
  import { focusable } from "../../focus.svelte";
  import { deck, type WelcomeWallpaper } from "../../state/deck.svelte";
  import { playSelect } from "../../sound";
  import ActionHints from "../common/ActionHints.svelte";
  import ControllerBlueprint from "../common/ControllerBlueprint.svelte";

  const cab = $derived(deck.trophyCabinet);
  const battPct = $derived(deck.systemStatus.controller?.battery ?? 84);
  // The real disk: the one holding /home (where games usually live), else the system disk.
  let volume = $state<StorageVolume | null>(null);
  const storagePct = $derived(volume ? Math.round((volume.used / Math.max(1, volume.size)) * 100) : 0);
  onMount(() => {
    storage_usage()
      .then((usage) => { volume = usage.volumes.find((entry) => entry.mount === "/home") ?? usage.volumes[0] ?? null; })
      .catch(() => { volume = null; });
  });

  function size(bytes: number): string {
    const gb = bytes / 1024 ** 3;
    return gb >= 1000 ? `${(gb / 1024).toFixed(1)} TB` : `${Math.round(gb)} GB`;
  }

  const WALLPAPER_LABELS: Record<WelcomeWallpaper, string> = {
    cobalt: "PlayStation Cobalt",
    golden: "Golden Spark Bokeh",
    nebula: "Astro Galaxy",
    shapes: "PlayStation Shapes",
    obsidian: "Obsidian Smoke",
  };

  const recentGame = $derived(deck.orderedGames[0] ?? null);
</script>

<!-- Authentic 1:1 PS5 Welcome Hub Modular Bento Dashboard -->
<section class="welcome-hub" aria-label="Welcome Hub">
  <div class="welcome-head">
    <div class="greeting">
      <h1>Welcome, {deck.activeProfile.name}</h1>
      <p>Customize your console space • {WALLPAPER_LABELS[deck.welcomeWallpaper]}</p>
    </div>

    <div class="welcome-actions">
      <button
        class="wp-pill ps-focus ps-has-frame"
        style="--focus-radius: 999px"
        use:focusable={{
          id: "wh-wallpaper-btn",
          scope: "main",
          zone: "welcome-widgets",
          row: 0,
          col: 3,
          upZone: "home-tiles",
          onSelect: () => {
            playSelect();
            deck.cycleWelcomeWallpaper();
          },
        }}
      >
        <span class="ps-focus-frame" aria-hidden="true"></span>
        <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.9">
          <rect x="3" y="4" width="18" height="16" rx="3" />
          <circle cx="8.5" cy="9.5" r="1.6" />
          <path d="M21 15l-4.5-4.5L7 20" />
        </svg>
        <span>Change Background</span>
      </button>
    </div>
  </div>

  <div class="widgets-grid">
    <!-- Widget 1: storage on this computer -->
    <button
      class="wh-widget ps-focus ps-has-frame"
      style="--focus-radius: 16px"
      use:focusable={{
        id: "wh-storage",
        scope: "main",
        zone: "welcome-widgets",
        row: 1,
        col: 0,
        upZone: "home-tiles",
        onSelect: () => {
          playSelect();
          deck.openOverlay("game-library");
        },
      }}
    >
      <span class="ps-focus-frame" aria-hidden="true"></span>
      <div class="w-top">
        <span class="w-kicker">STORAGE</span>
        <span class="w-sub">{deck.games.length} Games Installed</span>
      </div>
      <div class="w-bottom">
        <div class="storage-vals">
          {#if volume}
            <strong>{size(volume.available)}</strong>
            <span>Free of {size(volume.size)}</span>
          {:else}
            <strong>—</strong>
            <span>Checking storage…</span>
          {/if}
        </div>
        <div class="ps-bar">
          <div class="ps-bar-fill" style="transform: scaleX({storagePct / 100})"></div>
        </div>
      </div>
    </button>

    <!-- Widget 2: Trophy Level & Platinum/Gold/Silver/Bronze Summary -->
    <button
      class="wh-widget is-wide ps-focus ps-has-frame"
      style="--focus-radius: 16px"
      use:focusable={{
        id: "wh-trophies",
        scope: "main",
        zone: "welcome-widgets",
        row: 1,
        col: 1,
        upZone: "home-tiles",
        onSelect: () => {
          playSelect();
          deck.openOverlay("trophies", { trophyGameId: recentGame?.id ?? null });
        },
      }}
    >
      <span class="ps-focus-frame" aria-hidden="true"></span>
      <div class="w-top">
        <span class="w-kicker">TROPHIES</span>
        <span class="lvl-pill">Level {cab.level}</span>
      </div>

      <div class="trophy-ranks-row">
        <div class="rank-col">
          <span class="cup is-plat">★</span>
          <strong>{cab.totals.platinum}</strong>
          <small>Platinum</small>
        </div>
        <div class="rank-col">
          <span class="cup is-gold">●</span>
          <strong>{cab.totals.gold}</strong>
          <small>Gold</small>
        </div>
        <div class="rank-col">
          <span class="cup is-silver">●</span>
          <strong>{cab.totals.silver}</strong>
          <small>Silver</small>
        </div>
        <div class="rank-col">
          <span class="cup is-bronze">●</span>
          <strong>{cab.totals.bronze}</strong>
          <small>Bronze</small>
        </div>
      </div>

      <div class="ps-bar">
        <div class="ps-bar-fill is-gold" style="transform: scaleX({Math.max(0.08, cab.nextLevelPct / 100)})"></div>
      </div>
    </button>

    <!-- Widget 3: DualSense Wireless Controller Battery -->
    <button
      class="wh-widget ps-focus ps-has-frame"
      style="--focus-radius: 16px"
      use:focusable={{
        id: "wh-controller",
        scope: "main",
        zone: "welcome-widgets",
        row: 1,
        col: 2,
        upZone: "home-tiles",
        onSelect: () => {
          playSelect();
          deck.openOverlay("settings", { section: "controller" });
        },
      }}
    >
      <span class="ps-focus-frame" aria-hidden="true"></span>
      <div class="w-top">
        <span class="w-kicker">ACCESSORIES</span>
        <span class="w-sub">
          {deck.systemStatus.controller?.connected ? "Connected" : "Ready"}
        </span>
      </div>
      <div class="ctrl-mini-art">
        <ControllerBlueprint monochrome={false} />
      </div>
      <div class="w-bottom-inline">
        <strong>DualSense</strong>
        <span class="batt-pct">{battPct}%</span>
      </div>
    </button>

    <!-- Widget 4: Recent Session / Playtime Resume -->
    <button
      class="wh-widget ps-focus ps-has-frame"
      style="--focus-radius: 16px"
      use:focusable={{
        id: "wh-playtime",
        scope: "main",
        zone: "welcome-widgets",
        row: 1,
        col: 3,
        upZone: "home-tiles",
        onSelect: () => {
          if (recentGame) {
            deck.focusGameOnHome(recentGame.id);
          }
        },
      }}
    >
      <span class="ps-focus-frame" aria-hidden="true"></span>
      {#if recentGame?.art.hero || recentGame?.art.grid}
        <img src={recentGame.art.hero ?? recentGame.art.grid} alt="" class="w-bg-art" />
        <div class="w-bg-shade"></div>
      {/if}
      <div class="w-top">
        <span class="w-kicker">RECENT ACTIVITY</span>
        <span class="w-sub">{deck.totalPlaytimeHours}h Total</span>
      </div>
      <div class="w-bottom">
        <strong class="recent-name">{recentGame?.title ?? "Add Your First Game"}</strong>
        <span class="recent-cta">Jump Back In ›</span>
      </div>
    </button>
  </div>

  <div class="wh-hints">
    <ActionHints
      hints={[
        { button: "cross", label: "Open Widget" },
        { button: "triangle", label: "Change Background" },
        { button: "ps", label: "Control Center" },
      ]}
    />
  </div>
</section>

<style>
  .welcome-hub {
    position: relative;
    z-index: 16;
    margin-top: auto;
    width: 100%;
    padding: 0 var(--safe-x) 64px var(--focal-x);
    display: flex;
    flex-direction: column;
    gap: 22px;
    animation: whReveal 420ms var(--ease-ps-expo);
  }

  .welcome-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 24px;
  }

  .greeting h1 {
    font-size: 38px;
    font-weight: 300;
    letter-spacing: -0.015em;
    color: var(--fg);
  }

  .greeting p {
    margin-top: 4px;
    font-size: calc(15px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }

  .wp-pill {
    height: 42px;
    padding: 0 18px;
    border-radius: var(--radius-pill);
    background: var(--bg-pill-rest);
    border: 1px solid var(--border-subtle);
    backdrop-filter: blur(20px);
    display: inline-flex;
    align-items: center;
    gap: 9px;
    font-size: calc(13.5px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    cursor: pointer;
  }

  .wp-pill:global([data-focused="true"]) {
    background: var(--bg-pill-focus);
  }

  .widgets-grid {
    display: grid;
    grid-template-columns: 1fr 1.45fr 1fr 1.1fr;
    gap: 16px;
  }

  .wh-widget {
    position: relative;
    height: 196px;
    padding: 18px 20px;
    border-radius: 16px;
    background: var(--bg-card);
    border: 1px solid var(--border-subtle);
    backdrop-filter: blur(26px);
    box-shadow: 0 20px 44px rgb(var(--shade-rgb) / 0.52);
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    text-align: left;
    overflow: hidden;
    cursor: pointer;
  }

  .wh-widget:global([data-focused="true"]) {
    background: var(--bg-card-hover);
  }

  .w-bg-art {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0.42;
  }

  .w-bg-shade {
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(14, 17, 24, 0.35) 0%, rgba(14, 17, 24, 0.92) 100%);
  }

  .w-top,
  .w-bottom,
  .w-bottom-inline,
  .trophy-ranks-row {
    position: relative;
    z-index: 2;
  }

  .w-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .w-kicker {
    font-size: calc(11px * var(--text-scale, 1));
    font-weight: 600;
    letter-spacing: 0.12em;
    color: var(--text-secondary);
  }

  .w-sub {
    font-size: calc(12px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-muted);
  }

  .lvl-pill {
    padding: 2px 9px;
    border-radius: var(--radius-pill);
    background: rgba(242, 196, 78, 0.16);
    border: 1px solid rgba(242, 196, 78, 0.4);
    font-size: calc(11.5px * var(--text-scale, 1));
    font-weight: 600;
    color: var(--trophy-gold);
  }

  .w-bottom {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .storage-vals {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }

  .storage-vals strong {
    font-size: calc(28px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }

  .storage-vals span {
    font-size: calc(12.5px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  .ps-bar {
    position: relative;
    z-index: 2;
    width: 100%;
    height: 6px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.14);
    overflow: hidden;
  }

  .ps-bar-fill {
    width: 100%;
    height: 100%;
    border-radius: var(--radius-pill);
    background: var(--accent);
    transform-origin: left center;
  }

  .ps-bar-fill.is-gold {
    background: var(--trophy-gold);
  }

  .trophy-ranks-row {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
    margin: 6px 0;
  }

  .rank-col {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
  }

  .cup {
    font-size: calc(13px * var(--text-scale, 1));
    line-height: 1;
  }
  .cup.is-plat { color: var(--trophy-platinum); }
  .cup.is-gold { color: var(--trophy-gold); }
  .cup.is-silver { color: var(--trophy-silver); }
  .cup.is-bronze { color: var(--trophy-bronze); }

  .rank-col strong {
    font-size: calc(22px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }

  .rank-col small {
    font-size: calc(11px * var(--text-scale, 1));
    color: var(--text-muted);
  }

  .ctrl-mini-art {
    position: relative;
    z-index: 2;
    width: 112px;
    align-self: center;
    margin: -4px 0;
  }

  .w-bottom-inline {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .w-bottom-inline strong {
    font-size: calc(15px * var(--text-scale, 1));
    font-weight: 500;
  }

  .batt-pct {
    font-size: calc(14px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--ps-online);
    font-variant-numeric: tabular-nums;
  }

  .recent-name {
    font-size: calc(18px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .recent-cta {
    font-size: calc(13px * var(--text-scale, 1));
    color: rgb(var(--fg-rgb) / 0.8);
  }

  .wh-hints {
    position: fixed;
    right: var(--safe-x);
    bottom: 24px;
    z-index: 20;
  }

  @keyframes whReveal {
    from {
      opacity: 0;
      transform: translate3d(0, 14px, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }
</style>
