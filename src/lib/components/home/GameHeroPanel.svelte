<script lang="ts">
  import { get_game_stats } from "../../api";
  import type { GameStats } from "../../types";
  import { playTime } from "../../statistics";
  import { sourceLabel } from "../../gameSource";
  import { focusManager, focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { playSelect } from "../../sound";
  import ExplorePanel from "./ExplorePanel.svelte";
  import WelcomeHub from "./WelcomeHub.svelte";

  const ribbonItem = $derived(deck.activeRibbonItem);
  const game = $derived(ribbonItem.kind === "game" ? ribbonItem.game : null);

  const isRunning = $derived(Boolean(game && deck.runningGameId === game.id));
  const introHidden = $derived(
    deck.homeIntroPhase === "pre" || deck.homeIntroPhase === "sweep"
  );
  const actionFocused = $derived(
    focusManager.focusedId === "home-play-btn" ||
      focusManager.focusedId === "home-options-btn" ||
      focusManager.focusedId === "game-statistics" ||
      focusManager.focusedId === "home-trophy-card"
  );

  const tagline = $derived.by(() => {
    if (!game) return "";
    const t = game.title.toLowerCase();
    if (t.includes("spider-man")) return "Be Greater.";
    if (t.includes("god of war")) return "In the end, there will be only chaos.";
    if (t.includes("red dead redemption")) return "Outlaws for Life.";
    return sourceLabel(game);
  });

  let stats = $state<GameStats | null>(null);
  $effect(() => {
    const selected = game;
    let active = true;
    stats = null;
    if (selected) void get_game_stats(selected.id).then(result => {
      if (active) stats = result;
    }).catch(error => { if (active) deck.reportCommandError("Could not load game statistics", error); });
    return () => { active = false; };
  });

  const trophySummary = $derived(game ? deck.trophiesFor(game.id) : null);
</script>

{#if ribbonItem.kind === "explore"}
  <ExplorePanel />
{:else if ribbonItem.kind === "welcome"}
  {#if !introHidden}
    <WelcomeHub />
  {/if}
{:else if ribbonItem.kind === "store" || ribbonItem.kind === "service"}
  <section class="hero-panel" class:is-intro-hidden={introHidden}>
    <div class="hero-left">
      <div class="identity">
        
        <h1 class="game-title">{ribbonItem.title}</h1>
        <p class="game-tagline">
          {ribbonItem.id === "ps-plus" ? "The PlayStation Plus Collection" : ribbonItem.id === "cloud" ? "GeForce NOW, Xbox Cloud Gaming, Amazon Luna and Boosteroid" : "Explore games and collections."}
        </p>
      </div>

      <div class="cta-row">
        <button
          class="play-pill ps-focus ps-has-frame"
          style="--focus-radius: 999px"
          use:focusable={{
            id: "home-play-btn",
            scope: "main",
            zone: "home-actions",
            row: 0,
            col: 0,
            upZone: "home-tiles",
            onSelect: () => {
              playSelect();
              deck.openOverlay(ribbonItem.kind === "service" ? ribbonItem.id : "ps-store");
            },
          }}
        >
          <span class="ps-focus-frame" aria-hidden="true"></span>
          <span>{ribbonItem.kind === "service" ? "Explore" : "Browse Store"}</span>
        </button>
      </div>
    </div>
  </section>
{:else if ribbonItem.kind === "library"}
  <section class="hero-panel" class:is-intro-hidden={introHidden}>
    <div class="hero-left">
      <div class="identity">
        <span class="store-eyebrow">YOUR COLLECTION</span>
        <h1 class="game-title">Game Library</h1>
        <p class="game-tagline">
          {deck.games.length} Installed Titles • {deck.totalPlaytimeHours}h Total Playtime
        </p>
      </div>

      <div class="cta-row">
        <button
          class="play-pill ps-focus ps-has-frame"
          style="--focus-radius: 999px"
          use:focusable={{
            id: "home-play-btn",
            scope: "main",
            zone: "home-actions",
            row: 0,
            col: 0,
            upZone: "home-tiles",
            onSelect: () => {
              playSelect();
              deck.openOverlay("game-library");
            },
          }}
        >
          <span class="ps-focus-frame" aria-hidden="true"></span>
          <span>View All Games</span>
        </button>
        <button class="play-pill ps-focus" use:focusable={{
          id: "library-statistics", scope: "main", zone: "home-actions", row: 0, col: 1, upZone: "home-tiles",
          onSelect: () => deck.openStatistics(),
        }}>Statistics</button>
      </div>
    </div>
  </section>
{:else if game}
  <section
    class="hero-panel"
    class:is-intro-hidden={introHidden}
  >
    <div class="hero-left">
      {#key game.id}
        <div class="identity">
          {#if game.art.logo}
            <img src={game.art.logo} alt={game.title} class="game-logo" />
          {:else}
            <h1 class="game-title">{game.title}</h1>
          {/if}

          <p class="game-tagline">{tagline}</p>
        </div>
      {/key}

      <div class="cta-row">
        <button
          class="play-pill ps-focus ps-has-frame"
          class:is-running={isRunning}
          style="--focus-radius: 999px"
          use:focusable={{
            id: "home-play-btn",
            scope: "main",
            zone: "home-actions",
            row: 0,
            col: 0,
            upZone: "home-tiles",
            downZone: "home-activity",
            onFocus: () => deck.setHubScrolled(false),
            onSelect: () => {
              deck.triggerLaunchGame(game.id);
            },
          }}
        >
          <span class="ps-focus-frame" aria-hidden="true"></span>
          <span>{isRunning ? "Resume Game" : "Play Game"}</span>
        </button>

        <button
          class="more-circle ps-focus ps-has-frame"
          style="--focus-radius: 999px"
          aria-label="Game Options"
          use:focusable={{
            id: "home-options-btn",
            scope: "main",
            zone: "home-actions",
            row: 0,
            col: 1,
            upZone: "home-tiles",
            downZone: "home-activity",
            onFocus: () => deck.setHubScrolled(false),
            onSelect: () => {
              playSelect();
              deck.openOverlay("game-menu");
            },
          }}
        >
          <span class="ps-focus-frame" aria-hidden="true"></span>
          <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor" aria-hidden="true">
            <circle cx="6.5" cy="12" r="1.75" />
            <circle cx="12" cy="12" r="1.75" />
            <circle cx="17.5" cy="12" r="1.75" />
          </svg>
        </button>
        <button class="play-pill ps-focus" use:focusable={{
          id: "game-statistics", scope: "main", zone: "home-actions", row: 0, col: 2,
          upZone: "home-tiles", downZone: "home-activity", onFocus: () => deck.setHubScrolled(false),
          onSelect: () => deck.openStatistics(game.id),
        }}>Statistics</button>
      </div>
    </div>

    <!-- Bottom-Right Interactive 1:1 PS5 Progress, Playtime & Trophy Card -->
    {#key game.id}
      <button
        class="ps-trophy-telemetry ps-focus ps-has-frame"
        style="--focus-radius: 14px"
        aria-label="View Game Trophies"
        use:focusable={{
          id: "home-trophy-card",
          scope: "main",
          zone: "home-actions",
          row: 0,
          col: 3,
          upZone: "home-tiles",
          downZone: "home-activity",
          onFocus: () => deck.setHubScrolled(false),
          onSelect: () => {
            playSelect();
            deck.openOverlay("trophies", { trophyGameId: game.id });
          },
        }}
      >
        <span class="ps-focus-frame" aria-hidden="true"></span>
        <div class="telemetry-stat">
          <span class="tel-label">Trophy progress</span>
          <strong class="tel-val">{trophySummary?.progressPct ?? 0}%</strong>
        </div>

        <div class="telemetry-divider"></div>

        <div class="telemetry-stat">
          <span class="tel-label">{stats ? `Played · ${stats.sessions} ${stats.sessions === 1 ? "session" : "sessions"}` : "Played"}</span>
          <strong class="tel-val">{playTime(stats?.totalMs ?? game.playtimeMinutes * 60000)}</strong>
        </div>

        <div class="telemetry-divider"></div>

        <div class="trophy-mini-counts">
          <div class="trophy-badge" aria-hidden="true">
            <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor">
              <path d="M18 4V3H6v1H3v4c0 2.55 1.92 4.63 4.39 4.94A5.01 5.01 0 0 0 11 15.9V19H7v2h10v-2h-4v-3.1a5.01 5.01 0 0 0 3.61-2.96C19.08 12.63 21 10.55 21 8V4h-3ZM5 8V6h1v4.82C4.84 10.4 5 9.3 5 8Zm14 0c0 1.3.16 2.4-1 2.82V6h1v2Z" />
            </svg>
          </div>
          {#if trophySummary}
            <div class="earned-fraction">
              <strong>
                {trophySummary.count}/{trophySummary.entries.length}
              </strong>
              <span>Trophies</span>
            </div>
          {/if}
        </div>
      </button>
    {/key}

    <div class="hub-cue" class:is-visible={actionFocused && !deck.hubScrolled}>
      <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8">
        <path d="M6 9l6 6 6-6" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </div>
  </section>
{/if}

<style>
  .hero-panel {
    position: relative;
    z-index: 16;
    margin-top: auto;
    width: 100%;
    padding: 0 var(--safe-x) 140px var(--focal-x);
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 42px;
    opacity: 1;
    transform: translate3d(0, 0, 0);
    transition:
      opacity 720ms var(--ease-ps-expo) 180ms,
      transform 820ms var(--ease-ps-expo) 180ms;
    will-change: transform, opacity;
  }

  .hero-panel.is-intro-hidden {
    opacity: 0;
    transform: translate3d(0, 22px, 0);
    transition: none;
  }

  .hero-left {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 26px;
    max-width: 760px;
  }

  .identity {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 14px;
    animation: gameSwitchSettle 380ms var(--ease-ps-expo);
    will-change: transform, opacity;
  }

  .store-eyebrow {
    font-size: calc(11.5px * var(--text-scale, 1));
    font-weight: 600;
    letter-spacing: 0.16em;
    color: rgb(var(--fg-rgb) / 0.72);
  }

  .game-logo {
    height: 152px;
    width: auto;
    max-width: 670px;
    object-fit: contain;
    object-position: left bottom;
    filter: drop-shadow(0 8px 26px rgb(var(--shade-rgb) / 0.76));
  }

  .game-title {
    font-size: 62px;
    font-weight: 300;
    letter-spacing: -0.02em;
    line-height: 1.08;
    color: var(--fg);
    text-shadow: 0 4px 24px rgb(var(--shade-rgb) / 0.8);
  }

  .game-tagline {
    font-size: calc(28px * var(--text-scale, 1));
    font-weight: 300;
    letter-spacing: 0.004em;
    color: rgb(var(--fg-rgb) / 0.86);
    text-shadow: 0 2px 14px rgb(var(--shade-rgb) / 0.88);
  }

  .cta-row {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .play-pill {
    width: 282px;
    height: 65px;
    border-radius: var(--radius-pill);
    background: rgba(32, 35, 42, 0.82);
    border: 1px solid rgb(var(--fg-rgb) / 0.12);
    backdrop-filter: blur(24px);
    color: var(--fg);
    font-size: calc(25px * var(--text-scale, 1));
    font-weight: 600;
    letter-spacing: 0.005em;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 14px 34px rgb(var(--shade-rgb) / 0.48);
    cursor: pointer;
  }

  .play-pill:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.24);
    /* A glow in the colour of the game's art (HeroBackdrop sets --game-accent). */
    box-shadow: 0 14px 34px rgb(var(--shade-rgb) / 0.48), 0 0 36px -6px var(--game-accent);
  }

  .play-pill.is-running {
    background: rgb(var(--accent-rgb) / 0.36);
  }

  .more-circle {
    width: 65px;
    height: 65px;
    border-radius: 50%;
    background: rgba(32, 35, 42, 0.82);
    border: 1px solid rgb(var(--fg-rgb) / 0.12);
    backdrop-filter: blur(24px);
    color: var(--fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 14px 34px rgb(var(--shade-rgb) / 0.48);
    cursor: pointer;
  }

  .more-circle:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.24);
  }

  /* Authentic PS5 Bottom-Right Interactive Progress & Trophy Widget */
  .ps-trophy-telemetry {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 12px 22px;
    border-radius: 14px;
    background: rgba(22, 24, 31, 0.72);
    border: 1px solid rgb(var(--fg-rgb) / 0.1);
    backdrop-filter: blur(22px);
    text-align: left;
    cursor: pointer;
    animation: gameSwitchSettle 420ms var(--ease-ps-expo);
  }

  .ps-trophy-telemetry:global([data-focused="true"]) {
    background: rgba(38, 42, 52, 0.88);
  }

  .telemetry-stat {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .tel-label {
    font-size: calc(11.5px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--text-secondary);
  }

  .tel-val {
    font-size: calc(23px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }

  .telemetry-divider {
    width: 1px;
    height: 30px;
    background: rgb(var(--fg-rgb) / 0.12);
  }

  .trophy-mini-counts {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .trophy-badge {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: rgba(242, 196, 78, 0.12);
    color: var(--trophy-gold);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .earned-fraction {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .earned-fraction strong {
    font-size: calc(16px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }

  .earned-fraction span {
    font-size: calc(11.5px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  .hub-cue {
    position: absolute;
    left: calc(var(--focal-x) + 130px);
    bottom: 26px;
    color: rgb(var(--fg-rgb) / 0.48);
    opacity: 0;
    transform: translate3d(0, -4px, 0);
    transition:
      opacity 220ms ease,
      transform 260ms var(--ease-ps-expo);
    pointer-events: none;
  }

  .hub-cue.is-visible {
    opacity: 1;
    transform: translate3d(0, 0, 0);
  }

  @keyframes gameSwitchSettle {
    from {
      opacity: 0;
      transform: translate3d(10px, 0, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }
</style>
