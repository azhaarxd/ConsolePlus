<script lang="ts">
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { themes } from "../../state/themes.svelte";
  import PluginWidget from "../theme/PluginWidget.svelte";
  import { playSelect } from "../../sound";
  import ActionHints from "../common/ActionHints.svelte";

  const ribbonItem = $derived(deck.activeRibbonItem);
  const game = $derived(ribbonItem.kind === "game" ? ribbonItem.game : null);
  const trophyData = $derived(game ? deck.trophiesFor(game.id) : null);
  const nextTrophy = $derived(
    trophyData?.entries.find((t) => !t.unlocked) ?? null
  );

  function formatPlaytime(mins: number): string {
    if (mins <= 0) return "0h";
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    if (h === 0) return `${m}m`;
    return m > 0 ? `${h}h ${m}m` : `${h}h`;
  }

  function formatRelativeDate(iso?: string): { primary: string; sub: string } {
    if (!iso) return { primary: "Start New Adventure", sub: "Official Activity • Ready" };
    const date = new Date(iso);
    const diffMs = Date.now() - date.getTime();
    const diffHours = Math.max(0, Math.floor(diffMs / 3600000));
    let primary = "";
    if (diffHours < 1) primary = "Resume Recent Session";
    else if (diffHours < 24) primary = `Played ${diffHours}h Ago`;
    else {
      const days = Math.floor(diffHours / 24);
      primary = days === 1 ? "Played Yesterday" : `Played ${days} Days Ago`;
    }
    return {
      primary,
      sub: `Activity • ${date.toLocaleDateString("en-US", {
        month: "numeric",
        day: "numeric",
        year: "numeric",
      })}`,
    };
  }

  const lastPlayedInfo = $derived(formatRelativeDate(game?.lastPlayed));
  const lastSession = $derived(
    game ? (deck.lastSessionMinutes[game.id] ?? 0) : 0
  );
</script>

{#if game}
  <section
    class="game-hub-below-fold"
    class:is-active={deck.hubScrolled}
    aria-label="Game Hub and Activities"
  >
    <div class="hub-top-bar">
      <div class="hub-game-chip">
        {#if game.art.grid}
          <img src={game.art.grid} alt="" class="hub-mini-cover" />
        {/if}
        <div class="hub-chip-text">
          <strong>{game.title}</strong>
          <span>Official Game Hub • Activities & Trophies</span>
        </div>
      </div>

      <ActionHints
        hints={[
          { button: "cross", label: "Start Activity" },
          { button: "circle", label: "Back to Top" },
        ]}
      />
    </div>

    <div class="cards-row">
      <!-- Card 1: Resume Activity -->
      <button
        class="ps-landscape-card ps-focus ps-has-frame"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "activity-last-played",
          scope: "main",
          zone: "home-activity",
          row: 0,
          col: 0,
          upZone: "home-actions",
          onFocus: () => deck.setHubScrolled(true),
          onSelect: () => deck.triggerLaunchGame(game.id),
        }}
      >
        <span class="ps-focus-frame" aria-hidden="true"></span>
        <div class="card-surface">
          {#if game.art.hero || game.art.grid}
            <img src={game.art.hero ?? game.art.grid} alt="" class="card-bg" />
          {/if}
          <div class="card-shade"></div>
          <div class="card-content">
            <span class="card-badge-circle">
              <svg viewBox="0 0 24 24" width="14" height="14" fill="currentColor">
                <path d="M8 5.5v13l10.5-6.5L8 5.5Z" />
              </svg>
            </span>
            <span class="card-meta">{lastPlayedInfo.sub}</span>
            <strong class="card-caption">{lastPlayedInfo.primary}</strong>
          </div>
        </div>
      </button>

      <!-- Card 2: Next Trophy Milestone -->
      <button
        class="ps-landscape-card ps-focus ps-has-frame"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "activity-trophy-challenge",
          scope: "main",
          zone: "home-activity",
          row: 0,
          col: 1,
          upZone: "home-actions",
          onFocus: () => deck.setHubScrolled(true),
          onSelect: () => {
            playSelect();
            deck.openOverlay("trophies", { trophyGameId: game.id });
          },
        }}
      >
        <span class="ps-focus-frame" aria-hidden="true"></span>
        <div class="card-surface is-tonal-blue">
          {#if game.art.grid}
            <img src={game.art.grid} alt="" class="card-bg is-soft" />
          {/if}
          <div class="card-shade"></div>
          <div class="card-content">
            <span class="card-meta">
              Trophy Progress • {trophyData?.progressPct ?? 0}%
            </span>
            <strong class="card-caption">
              {nextTrophy?.title ?? (trophyData?.entries.length ? "All Trophies Unlocked" : "Trophies")}
            </strong>
            <div class="mini-progress">
              <div
                class="mini-fill is-blue"
                style="transform: scaleX({(trophyData?.progressPct ?? 0) / 100})"
              ></div>
            </div>
          </div>
        </div>
      </button>

      <!-- Card 3: Total Playtime & Runner -->
      <button
        class="ps-landscape-card ps-focus ps-has-frame"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "activity-last-session",
          scope: "main",
          zone: "home-activity",
          row: 0,
          col: 2,
          upZone: "home-actions",
          onFocus: () => deck.setHubScrolled(true),
          onSelect: () => {
            playSelect();
            deck.openOverlay("settings", {
              section: "games",
              editGameId: game.id,
            });
          },
        }}
      >
        <span class="ps-focus-frame" aria-hidden="true"></span>
        <div class="card-surface is-tonal-slate">
          <div class="card-shade"></div>
          <div class="card-content">
            <span class="card-meta">
              {lastSession > 0 ? `Last Session • ${lastSession}m` : "Playtime & Display"}
            </span>
            <strong class="card-big-stat">{formatPlaytime(game.playtimeMinutes)}</strong>
            <span class="card-meta">
              {game.useGamescope
                ? `Gamescope ${game.gamescopeArgs ?? "-f"}`
                : "Native Wayland • Configure"}
            </span>
          </div>
        </div>
      </button>

      <!-- Card 4: Official SteamGridDB Artwork -->
      <button
        class="ps-landscape-card ps-focus ps-has-frame"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "activity-refresh-art",
          scope: "main",
          zone: "home-activity",
          row: 0,
          col: 3,
          upZone: "home-actions",
          onFocus: () => deck.setHubScrolled(true),
          onSelect: async () => {
            playSelect();
            await deck.refreshGameArt(game.id);
          },
        }}
      >
        <span class="ps-focus-frame" aria-hidden="true"></span>
        <div class="card-surface is-tonal-obsidian">
          {#if game.art.hero}
            <img src={game.art.hero} alt="" class="card-bg is-soft" />
          {/if}
          <div class="card-shade"></div>
          <div class="card-content">
            <span class="card-meta">Media & Artwork</span>
            <strong class="card-caption">Refresh Official Artwork</strong>
          </div>
        </div>
      </button>
    </div>
    {#if themes.widgets("home").length}
      <!-- Plugin widgets for Home (Settings > Themes and Plugins), a row of their own. -->
      <div class="cards-row plugin-row">
        {#each themes.widgets("home") as item, index (item.key)}
          <PluginWidget plugin={item.plugin} widget={item.widget} url={item.url}
            focus={{ id: `activity-plugin-${index}`, scope: "main", zone: "home-activity", row: 1, col: index, onFocus: () => deck.setHubScrolled(true) }} />
        {/each}
      </div>
    {/if}
  </section>
{/if}

<style>
  .game-hub-below-fold {
    position: relative;
    z-index: 16;
    padding: 20px var(--safe-x) 84px var(--focal-x);
    display: flex;
    flex-direction: column;
    gap: 24px;
    opacity: 0;
    pointer-events: none;
    transition: opacity 340ms var(--ease-ps-expo);
    will-change: opacity;
  }

  .game-hub-below-fold.is-active {
    opacity: 1;
    pointer-events: auto;
  }

  .hub-top-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .hub-game-chip {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .hub-mini-cover {
    width: 44px;
    height: 44px;
    border-radius: 10px;
    object-fit: cover;
    border: 1px solid rgb(var(--fg-rgb) / 0.16);
  }

  .hub-chip-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .hub-chip-text strong {
    font-size: calc(18px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
  }

  .hub-chip-text span {
    font-size: calc(12.5px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }

  .cards-row {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 18px;
  }

  .plugin-row {
    margin-top: 18px;
  }

  .ps-landscape-card {
    width: 100%;
    height: 186px;
    border-radius: 8px;
    cursor: pointer;
    text-align: left;
  }

  .card-surface {
    position: relative;
    width: 100%;
    height: 100%;
    border-radius: 8px;
    overflow: hidden;
    background: #171a22;
    border: 1px solid var(--border-subtle);
    box-shadow: 0 22px 48px rgb(var(--shade-rgb) / 0.68);
  }

  .card-surface.is-tonal-blue {
    background: linear-gradient(135deg, #003791 0%, #0a1224 100%);
  }

  .card-surface.is-tonal-slate {
    background: linear-gradient(135deg, #222632 0%, #0d1017 100%);
  }

  .card-surface.is-tonal-obsidian {
    background: linear-gradient(135deg, #1b1e27 0%, #0b0d12 100%);
  }

  .card-bg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0.8;
  }

  .card-bg.is-soft {
    opacity: 0.28;
    filter: blur(8px);
  }

  .card-shade {
    position: absolute;
    inset: 0;
    background: linear-gradient(
      180deg,
      rgba(8, 10, 15, 0.08) 0%,
      rgba(8, 10, 15, 0.72) 68%,
      rgba(8, 10, 15, 0.96) 100%
    );
  }

  .card-content {
    position: relative;
    z-index: 2;
    height: 100%;
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: 5px;
  }

  .card-badge-circle {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: rgb(var(--fg-rgb) / 0.92);
    color: #0b0d12;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    margin-bottom: 4px;
  }

  .card-meta {
    font-size: calc(12px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }

  .card-caption {
    font-size: calc(15.5px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .card-big-stat {
    font-size: calc(30px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }

  .mini-progress {
    margin-top: 6px;
    width: 100%;
    height: 4px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.16);
    overflow: hidden;
  }

  .mini-fill {
    width: 100%;
    height: 100%;
    background: var(--fg);
    transform-origin: left center;
  }

  .mini-fill.is-blue {
    background: var(--ps-cyan);
  }
</style>
