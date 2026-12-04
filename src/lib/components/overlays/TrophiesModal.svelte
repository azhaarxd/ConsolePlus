<script lang="ts">
  import type { TrophyRank } from "../../types";
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { playSelect } from "../../sound";
  import ActionHints from "../common/ActionHints.svelte";

  let selectedGameId = $state<string | null>(deck.trophiesTargetGameId ?? deck.focusedGame?.id ?? null);
  const groups = $derived([...deck.orderedGames.map(g => ({ id: g.id as string | null, title: g.title, grid: g.art.grid })),
    { id: null, title: "Library milestones", grid: undefined }]);
  const selectedGame = $derived(groups.find(g => g.id === selectedGameId) ?? groups[groups.length - 1]);
  const summary = $derived(deck.trophiesFor(selectedGame.id));
  const cab = $derived(deck.trophyCabinet);

  const RANK_COLORS: Record<TrophyRank, string> = {
    platinum: "var(--trophy-platinum)",
    gold: "var(--trophy-gold)",
    silver: "var(--trophy-silver)",
    bronze: "var(--trophy-bronze)",
  };
</script>

<div class="ps-trophies-page">

  <div class="top-trophy-glow"></div>

  <header class="trophies-header">
    <div class="header-left">
      <div class="trophy-crest">
        <svg viewBox="0 0 24 24" width="28" height="28" fill="currentColor">
          <path d="M18 4V3H6v1H3v4c0 2.55 1.92 4.63 4.39 4.94A5.01 5.01 0 0 0 11 15.9V19H7v2h10v-2h-4v-3.1a5.01 5.01 0 0 0 3.61-2.96C19.08 12.63 21 10.55 21 8V4h-3Z" />
        </svg>
      </div>
      <div>
        <h1>Trophies</h1>
        <p>{deck.activeProfile.name} • Trophy Level {cab.level} ({cab.nextLevelPct}% to next level)</p>
      </div>
    </div>

    <div class="header-right">
      <div class="global-ranks">
        <span style="color: var(--trophy-platinum)">★ {cab.totals.platinum}</span>
        <span style="color: var(--trophy-gold)">● {cab.totals.gold}</span>
        <span style="color: var(--trophy-silver)">● {cab.totals.silver}</span>
        <span style="color: var(--trophy-bronze)">● {cab.totals.bronze}</span>
      </div>
      <time class="clock">{deck.clockText}</time>
    </div>
  </header>

  <div class="trophies-split">
    <!-- Left Column: Game Trophy Sets -->
    <aside class="games-col" data-focus-scroll>
      {#each groups as g, idx (g.id)}
        {@const gs = deck.trophiesFor(g.id)}
        <button
          class="t-game-row ps-focus"
          class:is-active={g.id === selectedGame?.id}
          style="--focus-radius: 12px"
          use:focusable={{
            id: `tr-game-${g.id}`,
            scope: "trophies",
            zone: "trophies-games",
            row: idx,
            col: 0,
            rightZone: "trophies-list",
            onFocus: () => {
              selectedGameId = g.id;
            },
            onSelect: () => {
              playSelect();
              selectedGameId = g.id;
            },
          }}
        >
          {#if g.grid}
            <img src={g.grid} alt="" class="t-thumb" />
          {:else}
            <div class="t-thumb is-fallback">{g.title.slice(0, 2).toUpperCase()}</div>
          {/if}
          <div class="t-game-meta">
            <strong>{g.title}</strong>
            <div class="t-prog-line">
              <div class="t-bar">
                <div class="t-fill" style="transform: scaleX({gs.progressPct / 100})"></div>
              </div>
              <span>{gs.progressPct}%</span>
            </div>
          </div>
        </button>
      {/each}
    </aside>

    <!-- Right Column: Trophy Cards for Selected Game -->
    <section class="trophy-cards-col">
      {#if selectedGame && summary}
        <div class="selected-banner">
          <div>
            <h2>{selectedGame.title}</h2>
            <span>
              Trophy progress • {summary.progressPct}% Complete
            </span>
          </div>
          <div class="banner-counts">
            <span style="color: var(--trophy-platinum)">★ {summary.earned.platinum}/{summary.total.platinum}</span>
            <span style="color: var(--trophy-gold)">● {summary.earned.gold}/{summary.total.gold}</span>
            <span style="color: var(--trophy-silver)">● {summary.earned.silver}/{summary.total.silver}</span>
            <span style="color: var(--trophy-bronze)">● {summary.earned.bronze}/{summary.total.bronze}</span>
          </div>
        </div>

        <div class="entries-list" data-focus-scroll>
          {#each summary.entries as entry, idx (entry.source + ":" + entry.id)}
            <button
              class="trophy-entry ps-focus"
              class:is-locked={!entry.unlocked}
              style="--focus-radius: 12px"
              use:focusable={{
                id: `tr-entry-${entry.source}-${entry.id}`,
                scope: "trophies",
                zone: "trophies-list",
                row: idx,
                col: 1,
                leftZone: "trophies-games",
                onSelect: () => selectedGame.id ? deck.focusGameOnHome(selectedGame.id) : deck.openStatistics(),
              }}
            >
              <div
                class="cup-medallion"
                style="--cup-color: {RANK_COLORS[entry.rank]}"
              >
                {#if entry.icon}<img class="badge-icon" src={entry.icon} alt="" loading="lazy" onerror={(e) => { e.currentTarget.setAttribute('hidden', ''); }} />{/if}
                <svg viewBox="0 0 24 24" width="24" height="24" fill="currentColor">
                  <path d="M18 4V3H6v1H3v4c0 2.55 1.92 4.63 4.39 4.94A5.01 5.01 0 0 0 11 15.9V19H7v2h10v-2h-4v-3.1a5.01 5.01 0 0 0 3.61-2.96C19.08 12.63 21 10.55 21 8V4h-3Z" />
                </svg>
              </div>

              <div class="entry-copy">
                <div class="entry-title-row">
                  <strong>{entry.title}</strong>
                  <span class="rank-label">{entry.rank.toUpperCase()}</span>
                </div>
                <p>{entry.source === "console" ? "Console+" : entry.source === "steam" ? "Steam" : "RetroAchievements"} · {entry.description}</p>
              </div>

              <div class="entry-status">
                <span class="status-badge" class:is-earned={entry.unlocked}>
                  {entry.unlocked ? "Earned" : "Not Earned"}
                </span>
                {#if entry.rarityPct != null}<small>{entry.rarityPct.toLocaleString(undefined, { maximumFractionDigits: 2 })}% of players</small>{/if}
              </div>
            </button>
          {/each}
        </div>
      {/if}
    </section>
  </div>

  <div class="footer-hints">
    <ActionHints
      hints={[
        { button: "cross", label: selectedGame.id ? "Go to Game" : "Statistics" },
        { button: "circle", label: "Back" },
      ]}
    />
  </div>
</div>

<style>
  .cup-medallion { position: relative; }
  .badge-icon { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; border-radius: inherit; }
  .ps-trophies-page {
    position: fixed;
    inset: 0;
    z-index: 64;
    background: var(--system-wall);
    display: flex;
    flex-direction: column;
    padding: 36px var(--safe-x) 44px;
    overflow: hidden;
    animation: fadePage 220ms ease;
  }

  .top-trophy-glow {
    position: absolute;
    top: -180px;
    right: 8%;
    width: 720px;
    height: 420px;
    border-radius: 50%;
    background: radial-gradient(
      circle,
      rgba(242, 196, 78, 0.14) 0%,
      rgb(var(--accent-rgb) / 0.08) 48%,
      transparent 74%
    );
    pointer-events: none;
  }

  .trophies-header {
    position: relative;
    z-index: 3;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 24px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .trophy-crest {
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: rgba(242, 196, 78, 0.14);
    color: var(--trophy-gold);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  h1 {
    font-size: calc(32px * var(--text-scale, 1));
    font-weight: 300;
    letter-spacing: -0.01em;
  }

  .header-left p {
    font-size: calc(13.5px * var(--text-scale, 1));
    color: var(--text-secondary);
    font-weight: 300;
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 28px;
  }

  .global-ranks {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 16px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.06);
    font-size: calc(14px * var(--text-scale, 1));
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }

  .clock {
    font-size: calc(22px * var(--text-scale, 1));
    font-weight: 300;
    font-variant-numeric: tabular-nums;
  }

  .trophies-split {
    position: relative;
    z-index: 3;
    flex: 1;
    min-height: 0;
    padding-top: 22px;
    display: grid;
    grid-template-columns: 350px 1fr;
    gap: 36px;
  }

  .games-col,
  .trophy-cards-col {
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 6px 10px 24px;
  }

  .t-game-row {
    width: 100%;
    padding: 10px 12px;
    border-radius: 12px;
    background: rgb(var(--fg-rgb) / 0.04);
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    cursor: pointer;
  }

  .t-game-row.is-active,
  .t-game-row:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.13);
  }

  .t-thumb {
    width: 48px;
    height: 48px;
    border-radius: 10px;
    object-fit: cover;
    flex-shrink: 0;
  }

  .t-thumb.is-fallback {
    background: #1f2430;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 600;
  }

  .t-game-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .t-game-meta strong {
    font-size: calc(14.5px * var(--text-scale, 1));
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .t-prog-line {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .t-bar {
    flex: 1;
    height: 5px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.14);
    overflow: hidden;
  }

  .t-fill {
    width: 100%;
    height: 100%;
    background: var(--accent);
    transform-origin: left center;
  }

  .t-prog-line span {
    font-size: calc(12px * var(--text-scale, 1));
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
  }

  .selected-banner {
    padding: 16px 20px;
    border-radius: 14px;
    background: rgb(var(--fg-rgb) / 0.06);
    border: 1px solid var(--border-subtle);
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 6px;
  }

  .selected-banner h2 {
    font-size: calc(21px * var(--text-scale, 1));
    font-weight: 400;
  }

  .selected-banner span {
    font-size: calc(13px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  .banner-counts {
    display: flex;
    gap: 14px;
    font-size: calc(14px * var(--text-scale, 1));
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }

  .entries-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-bottom: 24px;
  }

  .trophy-entry {
    width: 100%;
    padding: 14px 18px;
    border-radius: 12px;
    background: rgb(var(--fg-rgb) / 0.05);
    border: 1px solid rgb(var(--fg-rgb) / 0.06);
    display: flex;
    align-items: center;
    gap: 16px;
    text-align: left;
    cursor: pointer;
  }

  .trophy-entry:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.14);
  }

  .trophy-entry.is-locked {
    opacity: 0.56;
  }

  .cup-medallion {
    width: 46px;
    height: 46px;
    border-radius: 12px;
    background: rgb(var(--fg-rgb) / 0.07);
    color: var(--cup-color);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .entry-copy {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .entry-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .entry-title-row strong {
    font-size: calc(15.5px * var(--text-scale, 1));
    font-weight: 500;
  }

  .rank-label {
    font-size: calc(10px * var(--text-scale, 1));
    font-weight: 600;
    letter-spacing: 0.1em;
    color: var(--text-muted);
  }

  .entry-copy p {
    font-size: calc(13px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }

  .entry-status {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 3px;
  }

  .status-badge {
    font-size: calc(12.5px * var(--text-scale, 1));
    color: var(--text-muted);
  }

  .status-badge.is-earned {
    color: var(--ps-online);
    font-weight: 500;
  }

  .entry-status small {
    font-size: calc(11.5px * var(--text-scale, 1));
    color: var(--text-muted);
  }

  .footer-hints {
    position: fixed;
    right: var(--safe-x);
    bottom: 30px;
    z-index: 5;
  }

  @keyframes fadePage {
    from { opacity: 0; }
    to { opacity: 1; }
  }
</style>
