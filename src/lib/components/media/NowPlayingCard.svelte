<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../../api";
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { formatDuration } from "../../mediaTime";

  let {
    scope = "main",
    zone = "media-controls",
    upZone = "media-cta",
    downZone,
    compact = false,
  }: {
    scope?: string;
    zone?: string;
    upZone?: string;
    downZone?: string;
    compact?: boolean;
  } = $props();

  const np = $derived(deck.nowPlaying);
  let now = $state(Date.now());
  const position = $derived(deck.positionNow(now));
  const length = $derived(np?.lengthMs ?? 0);
  const seekable = $derived(Boolean(np?.canSeek));

  /** MPRIS players, to choose which one the controls follow. */
  let players = $state<api.MediaPlayerInfo[]>([]);
  const chosen = $derived(players.find((player) => player.chosen));
  const showPlayers = $derived(!deck.localPlayerShown && (players.length > 1 || Boolean(chosen)));

  async function loadPlayers() {
    try {
      players = await api.media_players();
    } catch {
      players = [];
    }
  }

  /** Automatic, then each player in turn. */
  async function nextPlayer() {
    const order: (string | null)[] = [null, ...players.map((player) => player.name)];
    const next = order[(order.indexOf(chosen?.name ?? null) + 1) % order.length];
    try {
      await api.set_media_player(next);
    } catch (error) {
      deck.pushToast({ title: "Could not switch players", subtitle: String(error), kind: "info" });
    }
    await loadPlayers();
  }

  onMount(() => {
    void loadPlayers();
    const clock = setInterval(() => { now = Date.now(); }, 500);
    const players = setInterval(() => void loadPlayers(), 10_000);
    return () => { clearInterval(clock); clearInterval(players); };
  });

  /** Buttons in order, so columns follow whether seeking is offered. */
  const buttons = $derived([
    ...(seekable ? ["back"] : []), "prev", "toggle", "next", ...(seekable ? ["forward"] : []),
  ]);
  const col = (name: string) => buttons.indexOf(name);
  function place(name: string, row = 0) {
    return { id: `${scope}-${zone}-${name}`, scope, zone, row, col: row === 0 ? col(name) : 0, upZone, downZone };
  }
</script>

<div class="now-playing-card" class:is-compact={compact}>
  <div class="track-info">
    {#if np?.art}
      <img src={np.art} alt={np.title} class="album-art" />
    {:else}
      <div class="album-placeholder">♫</div>
    {/if}

    <div class="track-meta">
      <span class="kicker">{np?.playing ? "Playing Now" : "Paused"}{np?.player ? ` · ${np.player}` : ""}</span>
      <strong class="track-title">{np?.title ?? "No Active Media"}</strong>
      <span class="track-artist">{np?.artist ?? "MPRIS • Spotify / Media Player"}</span>
      {#if length > 0}
        <div class="progress" role="progressbar" aria-label="Playback position"
          aria-valuemin={0} aria-valuemax={length} aria-valuenow={position}>
          <span class="bar"><span class="fill" style="width: {Math.min(100, (position / length) * 100)}%"></span></span>
          <span class="times">{formatDuration(position)} / {formatDuration(length)}</span>
        </div>
      {/if}
    </div>
  </div>

  <div class="transport-column">
    <div class="transport-controls">
      {#if seekable}
        <button class="transport-btn is-small ps-focus" style="--focus-radius: 999px" aria-label="Back 10 Seconds"
          use:focusable={{ ...place("back"), onSelect: () => deck.seekMedia(-10_000) }}>
          <svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
            <path d="M4 12a8 8 0 1 0 2.4-5.7M4 4v4h4" /><text x="12" y="15.5" font-size="7" text-anchor="middle" fill="currentColor" stroke="none">10</text>
          </svg>
        </button>
      {/if}
      <button class="transport-btn ps-focus" style="--focus-radius: 999px" aria-label="Previous Track"
        use:focusable={{ ...place("prev"), onSelect: () => deck.sendMediaControl("prev") }}>
        <svg viewBox="0 0 24 24" width="19" height="19" fill="currentColor">
          <path d="M6 6h2v12H6V6zm3.5 6 8.5 6V6l-8.5 6z" />
        </svg>
      </button>

      <button class="transport-btn is-primary ps-focus" style="--focus-radius: 999px" aria-label={np?.playing ? "Pause" : "Play"}
        use:focusable={{ ...place("toggle"), onSelect: () => deck.sendMediaControl(np?.playing ? "pause" : "play") }}>
        {#if np?.playing}
          <svg viewBox="0 0 24 24" width="21" height="21" fill="currentColor">
            <path d="M6 5h4v14H6V5zm8 0h4v14h-4V5z" />
          </svg>
        {:else}
          <svg viewBox="0 0 24 24" width="21" height="21" fill="currentColor">
            <path d="M8 5v14l11-7L8 5z" />
          </svg>
        {/if}
      </button>

      <button class="transport-btn ps-focus" style="--focus-radius: 999px" aria-label="Next Track"
        use:focusable={{ ...place("next"), onSelect: () => deck.sendMediaControl("next") }}>
        <svg viewBox="0 0 24 24" width="19" height="19" fill="currentColor">
          <path d="M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z" />
        </svg>
      </button>
      {#if seekable}
        <button class="transport-btn is-small ps-focus" style="--focus-radius: 999px" aria-label="Forward 10 Seconds"
          use:focusable={{ ...place("forward"), onSelect: () => deck.seekMedia(10_000) }}>
          <svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
            <path d="M20 12a8 8 0 1 1-2.4-5.7M20 4v4h-4" /><text x="12" y="15.5" font-size="7" text-anchor="middle" fill="currentColor" stroke="none">10</text>
          </svg>
        </button>
      {/if}
    </div>
    {#if showPlayers}
      <button class="player-chip ps-focus" style="--focus-radius: 999px"
        use:focusable={{ ...place("player", 1), onSelect: () => void nextPlayer() }}>
        Controls: {chosen?.identity ?? "Automatic"} ›
      </button>
    {/if}
  </div>
</div>

<style>
  .now-playing-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    padding: 18px 24px;
    border-radius: 16px;
    background: rgba(24, 27, 36, 0.78);
    border: 1px solid rgb(var(--fg-rgb) / 0.09);
    backdrop-filter: blur(22px);
    max-width: 580px;
  }

  .now-playing-card.is-compact {
    flex-direction: column;
    align-items: stretch;
    padding: 16px;
    gap: 16px;
  }

  .track-info {
    display: flex;
    align-items: center;
    gap: 16px;
    min-width: 0;
  }

  .album-art,
  .album-placeholder {
    width: 62px;
    height: 62px;
    border-radius: 10px;
    flex-shrink: 0;
    object-fit: cover;
  }

  .album-placeholder {
    background: rgb(var(--fg-rgb) / 0.08);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: calc(24px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  .track-meta {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    flex: 1;
  }

  .kicker {
    font-size: calc(12px * var(--text-scale, 1));
    font-weight: 300;
    color: rgba(226, 232, 240, 0.62);
  }

  .track-title {
    font-size: calc(18px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .track-artist {
    font-size: calc(13.5px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .transport-controls {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    flex-shrink: 0;
  }

  .transport-btn {
    width: 44px;
    height: 44px;
    border-radius: 50%;
    background: rgb(var(--fg-rgb) / 0.1);
    color: var(--fg);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .transport-btn.is-small {
    width: 38px;
    height: 38px;
    background: rgb(var(--fg-rgb) / 0.06);
  }

  .transport-column {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    flex-shrink: 0;
  }

  .player-chip {
    padding: 5px 14px;
    border-radius: 999px;
    background: rgb(var(--fg-rgb) / 0.08);
    color: var(--text-secondary);
    font-size: calc(13px * var(--text-scale, 1));
    cursor: pointer;
  }

  .progress {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 6px;
  }

  .bar {
    flex: 1;
    min-width: 90px;
    height: 4px;
    border-radius: 2px;
    background: rgb(var(--fg-rgb) / 0.16);
    overflow: hidden;
  }

  .fill {
    display: block;
    height: 100%;
    background: var(--fg);
    transition: width 480ms linear;
  }

  .times {
    font-size: calc(12px * var(--text-scale, 1));
    font-variant-numeric: tabular-nums;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .transport-btn.is-primary {
    width: 50px;
    height: 50px;
    background: rgb(var(--fg-rgb) / 0.2);
  }
</style>
