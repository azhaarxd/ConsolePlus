<script lang="ts">
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";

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
</script>

<div class="now-playing-card" class:is-compact={compact}>
  <div class="track-info">
    {#if np?.art}
      <img src={np.art} alt={np.title} class="album-art" />
    {:else}
      <div class="album-placeholder">♫</div>
    {/if}

    <div class="track-meta">
      <span class="kicker">{np?.playing ? "Playing Now" : "Paused"}</span>
      <strong class="track-title">{np?.title ?? "No Active Media"}</strong>
      <span class="track-artist">{np?.artist ?? "MPRIS • Spotify / Media Player"}</span>
    </div>
  </div>

  <div class="transport-controls">
    <button
      class="transport-btn ps-focus"
      style="--focus-radius: 999px"
      aria-label="Previous Track"
      use:focusable={{
        id: `${scope}-${zone}-prev`,
        scope,
        zone,
        row: 0,
        col: 0,
        upZone,
        downZone,
        onSelect: () => deck.sendMediaControl("prev"),
      }}
    >
      <svg viewBox="0 0 24 24" width="19" height="19" fill="currentColor">
        <path d="M6 6h2v12H6V6zm3.5 6 8.5 6V6l-8.5 6z" />
      </svg>
    </button>

    <button
      class="transport-btn is-primary ps-focus"
      style="--focus-radius: 999px"
      aria-label={np?.playing ? "Pause" : "Play"}
      use:focusable={{
        id: `${scope}-${zone}-toggle`,
        scope,
        zone,
        row: 0,
        col: 1,
        upZone,
        downZone,
        onSelect: () => deck.sendMediaControl(np?.playing ? "pause" : "play"),
      }}
    >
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

    <button
      class="transport-btn ps-focus"
      style="--focus-radius: 999px"
      aria-label="Next Track"
      use:focusable={{
        id: `${scope}-${zone}-next`,
        scope,
        zone,
        row: 0,
        col: 2,
        upZone,
        downZone,
        onSelect: () => deck.sendMediaControl("next"),
      }}
    >
      <svg viewBox="0 0 24 24" width="19" height="19" fill="currentColor">
        <path d="M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z" />
      </svg>
    </button>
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

  .transport-btn.is-primary {
    width: 50px;
    height: 50px;
    background: rgb(var(--fg-rgb) / 0.2);
  }
</style>
