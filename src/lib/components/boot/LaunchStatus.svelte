<script lang="ts">
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";

  const game = $derived(deck.games.find((item) => item.id === deck.launchingGameId));
  const close = () => void deck.triggerCloseGame();
</script>

<!-- The launch transition covers the screen while a game starts. This only appears
     on top of it if the game is slow to open a window, so it can still be closed. -->
{#if game && deck.waitingForGameWindow}
  <aside class="launch-status" aria-label="Game launch">
    <span role="status">Still waiting for {game.title} to open a window</span>
    {#if deck.waitingForGameWindow}
      <button
        type="button"
        disabled={Boolean(deck.closingGameId)}
        use:focusable={{
          id: "launch-close-game",
          scope: "main",
          zone: "home-actions",
          row: 0,
          col: 3,
          onSelect: close,
        }}
      >
        {deck.closingGameId ? "Closing…" : "Close Game"}
      </button>
    {/if}
  </aside>
{/if}

<style>
  .launch-status {
    position: absolute;
    right: 2rem;
    bottom: 2rem;
    z-index: 90;
    display: flex;
    align-items: center;
    gap: 1rem;
    max-width: calc(100% - 4rem);
    padding: 0.8rem 1.2rem;
    border-radius: 0.75rem;
    background: #101725ee;
    color: var(--fg);
  }

  button {
    padding: 0.5rem 1rem;
    border-radius: 1rem;
    background: var(--fg);
    color: #101725;
    white-space: nowrap;
  }

  button:focus-visible,
  button:global([data-focused="true"]) {
    outline: 2px solid white;
    outline-offset: 3px;
  }
</style>
