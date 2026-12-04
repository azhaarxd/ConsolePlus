<script lang="ts">
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { playSelect } from "../../sound";
  import ActionHints from "../common/ActionHints.svelte";

  type LibTab = "installed" | "collection" | "pinned";
  type SortMode = "recent" | "playtime" | "alpha";

  let activeLibTab = $state<LibTab>("installed");
  let sortMode = $state<SortMode>("recent");

  const SORT_LABELS: Record<SortMode, string> = {
    recent: "Sort: Recent",
    playtime: "Sort: Playtime",
    alpha: "Sort: A–Z",
  };

  const filteredGames = $derived.by(() => {
    let list = [...deck.games];
    if (activeLibTab === "pinned") {
      list = list.filter((g) => deck.isGamePinned(g.id));
    }
    if (sortMode === "playtime") {
      list.sort((a, b) => (b.playtimeMinutes || 0) - (a.playtimeMinutes || 0));
    } else if (sortMode === "alpha") {
      list.sort((a, b) => a.title.localeCompare(b.title));
    } else {
      list.sort((a, b) => {
        const ta = a.lastPlayed ? Date.parse(a.lastPlayed) : 0;
        const tb = b.lastPlayed ? Date.parse(b.lastPlayed) : 0;
        return tb - ta;
      });
    }
    return list;
  });

  function cycleSort() {
    playSelect();
    const order: SortMode[] = ["recent", "playtime", "alpha"];
    sortMode = order[(order.indexOf(sortMode) + 1) % order.length];
  }

  function formatHours(mins: number): string {
    if (mins <= 0) return "New";
    const h = Math.floor(mins / 60);
    return h > 0 ? `${h}h played` : `${mins}m played`;
  }
</script>

<div class="ps-library-page">
  <h1>Game Library</h1>

  <header class="lib-header">
    <div class="lib-tabs">
      <button
        class="lib-tab ps-focus"
        class:is-selected={activeLibTab === "installed"}
        style="--focus-radius: 999px"
        use:focusable={{
          id: "lib-tab-installed",
          scope: "game-library",
          zone: "lib-top",
          row: 0,
          col: 0,
          downZone: "lib-grid",
          onSelect: () => {
            playSelect();
            activeLibTab = "installed";
          },
        }}
      >
        Installed ({deck.games.length})
      </button>

      <button
        class="lib-tab ps-focus"
        class:is-selected={activeLibTab === "collection"}
        style="--focus-radius: 999px"
        use:focusable={{
          id: "lib-tab-collection",
          scope: "game-library",
          zone: "lib-top",
          row: 0,
          col: 1,
          downZone: "lib-grid",
          onSelect: () => {
            playSelect();
            activeLibTab = "collection";
          },
        }}
      >
        Your Collection ({deck.games.length})
      </button>

      <button
        class="lib-tab ps-focus"
        class:is-selected={activeLibTab === "pinned"}
        style="--focus-radius: 999px"
        use:focusable={{
          id: "lib-tab-pinned",
          scope: "game-library",
          zone: "lib-top",
          row: 0,
          col: 2,
          downZone: "lib-grid",
          onSelect: () => {
            playSelect();
            activeLibTab = "pinned";
          },
        }}
      >
        Kept in Home ({deck.pinnedGameIds.length})
      </button>
    </div>

    <div class="lib-header-right">
      <button
        class="sort-pill ps-focus"
        style="--focus-radius: 999px"
        use:focusable={{
          id: "lib-sort-btn",
          scope: "game-library",
          zone: "lib-top",
          row: 0,
          col: 3,
          downZone: "lib-grid",
          onSelect: cycleSort,
        }}
      >
        {SORT_LABELS[sortMode]}
      </button>

      <button
        class="sort-pill is-add ps-focus"
        style="--focus-radius: 999px"
        use:focusable={{
          id: "lib-add-btn",
          scope: "game-library",
          zone: "lib-top",
          row: 0,
          col: 4,
          downZone: "lib-grid",
          onSelect: () => {
            playSelect();
            deck.openOverlay("settings", { section: "games", editGameId: null });
          },
        }}
      >
        + Add Game
      </button>

      <time class="clock">{deck.clockText}</time>
    </div>
  </header>

  <main class="lib-grid-scroll" data-focus-scroll>
    {#if filteredGames.length === 0}
      <div class="empty-state">
        <p>No games in this filter yet. Press Options on any game on Home and select "Keep in Home".</p>
      </div>
    {:else}
      <div class="poster-grid">
        {#each filteredGames as g, idx (g.id)}
          <button
            class="poster-card ps-focus ps-has-frame"
            style="--focus-radius: 16px"
            use:focusable={{
              id: `lib-item-${g.id}`,
              scope: "game-library",
              zone: "lib-grid",
              row: Math.floor(idx / 6) + 1,
              col: idx % 6,
              upZone: idx < 6 ? "lib-top" : undefined,
              onSelect: () => {
                playSelect();
                deck.focusGameOnHome(g.id);
              },
            }}
          >
            <span class="ps-focus-frame" aria-hidden="true"></span>
            <div class="poster-art">
              {#if g.art.grid}
                <img src={g.art.grid} alt={g.title} loading="lazy" />
              {:else}
                <span class="poster-fallback">{g.title.slice(0, 2).toUpperCase()}</span>
              {/if}
              <span class="platform-tag">
                {g.title.toLowerCase().includes("god of war iii") ? "PS4" : "PC"}
              </span>
              {#if deck.isGamePinned(g.id)}
                <span class="pinned-dot" title="Kept in Home">★</span>
              {/if}
            </div>
            <strong class="poster-title">{g.title}</strong>
            <span class="poster-sub">{formatHours(g.playtimeMinutes)}</span>
          </button>
        {/each}
      </div>
    {/if}
  </main>

  <div class="lib-hints">
    <ActionHints
      hints={[
        { button: "cross", label: "View on Home" },
        { button: "circle", label: "Back" },
      ]}
    />
  </div>
</div>

<style>
  .ps-library-page {
    position: fixed;
    inset: 0;
    z-index: 64;
    background: var(--system-wall);
    display: flex;
    flex-direction: column;
    padding: 61px var(--safe-x) 74px;
    overflow: hidden;
    animation: libFade 220ms ease;
  }

  h1 { font-weight: 300; font-size: 45px; margin-bottom: 40px; }

  .lib-header {
    position: relative;
    z-index: 3;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 24px;
    border-bottom: none;
  }

  .lib-tabs {
    display: flex;
    align-items: center;
    gap: 28px;
  }

  .lib-tab {
    padding: 6px 14px;
    margin: 0 -14px;
    border-radius: var(--radius-pill);
    font-size: calc(30px * var(--text-scale, 1));
    font-weight: 300;
    color: rgb(var(--fg-rgb) / 0.54);
    cursor: pointer;
  }

  .lib-tab.is-selected {
    color: var(--fg);
    font-weight: 600;
  }

  .lib-header-right {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .sort-pill {
    height: 38px;
    padding: 0 16px;
    border-radius: var(--radius-pill);
    background: var(--bg-pill-rest);
    border: 1px solid var(--border-subtle);
    font-size: calc(20px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    cursor: pointer;
  }

  .sort-pill.is-add {
    background: rgb(var(--accent-rgb) / 0.35);
    border-color: rgba(0, 168, 255, 0.4);
  }

  .clock {
    margin-left: 10px;
    font-size: calc(22px * var(--text-scale, 1));
    font-weight: 300;
    font-variant-numeric: tabular-nums;
  }

  .lib-grid-scroll {
    position: relative;
    z-index: 3;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 28px 10px 36px;
  }

  .poster-grid {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 35px 18px;
  }

  .poster-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    text-align: left;
    cursor: pointer;
  }

  .poster-art {
    position: relative;
    width: 100%;
    aspect-ratio: 1 / 1;
    border-radius: 9px;
    overflow: hidden;
    background: #171a22;
    border: 1px solid var(--border-subtle);
    box-shadow: 0 18px 36px rgb(var(--shade-rgb) / 0.58);
  }

  .poster-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .poster-fallback {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: calc(32px * var(--text-scale, 1));
    font-weight: 600;
  }

  .platform-tag {
    position: absolute;
    left: 10px;
    bottom: 10px;
    padding: 2px 6px;
    border-radius: 4px;
    background: rgba(8, 10, 15, 0.78);
    border: 1px solid rgb(var(--fg-rgb) / 0.45);
    font-size: calc(10px * var(--text-scale, 1));
    font-weight: 700;
    letter-spacing: 0.06em;
  }

  .pinned-dot {
    position: absolute;
    right: 10px;
    top: 10px;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: rgba(8, 10, 15, 0.75);
    color: var(--trophy-gold);
    font-size: calc(12px * var(--text-scale, 1));
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .poster-title {
    width: 100%;
    font-size: calc(14.5px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .poster-sub {
    margin-top: -4px;
    font-size: calc(12px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }

  .empty-state {
    height: 260px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-secondary);
    font-weight: 300;
  }

  .lib-hints {
    position: fixed;
    right: var(--safe-x);
    bottom: 30px;
    z-index: 5;
  }

  @keyframes libFade {
    from { opacity: 0; }
    to { opacity: 1; }
  }
</style>
