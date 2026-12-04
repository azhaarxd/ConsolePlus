<script lang="ts">
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { playSelect } from "../../sound";
  import ActionHints from "../common/ActionHints.svelte";

  const game = $derived(deck.focusedGame);
  const isPinned = $derived(game ? deck.isGamePinned(game.id) : false);
  const isRunning = $derived(Boolean(game && deck.runningGameId === game.id));
  const rowOffset = $derived(isRunning ? 1 : 0);
</script>

{#if game}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="menu-scrim" onclick={() => deck.closeOverlay()}>
    <div class="ps-popover" onclick={(e) => e.stopPropagation()}>
      <button
        class="menu-row ps-focus"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "gm-play",
          scope: "game-menu",
          zone: "game-menu-list",
          row: 0,
          col: 0,
          onSelect: () => deck.triggerLaunchGame(game.id),
        }}
      >
        <span>{isRunning ? "Resume Game" : "Play Game"}</span>
      </button>

      {#if isRunning}
        <button
          class="menu-row is-danger ps-focus"
          style="--focus-radius: 8px"
          use:focusable={{
            id: "gm-close-game",
            scope: "game-menu",
            zone: "game-menu-list",
            row: 1,
            col: 0,
            onSelect: async () => {
              deck.closeOverlay(true);
              await deck.triggerCloseGame();
            },
          }}
        >
          <span>Close Game</span>
        </button>
      {/if}

      <button
        class="menu-row ps-focus"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "gm-pin",
          scope: "game-menu",
          zone: "game-menu-list",
          row: 1 + rowOffset,
          col: 0,
          onSelect: () => {
            playSelect();
            deck.togglePinGame(game.id);
            deck.closeOverlay(true);
          },
        }}
      >
        <span>Keep in Home</span>
        <span class="row-check">{isPinned ? "✓" : ""}</span>
      </button>

      <button
        class="menu-row ps-focus"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "gm-trophies",
          scope: "game-menu",
          zone: "game-menu-list",
          row: 2 + rowOffset,
          col: 0,
          onSelect: () => {
            playSelect();
            deck.openOverlay("trophies", { trophyGameId: game.id });
          },
        }}
      >
        <span>Trophies</span>
        <span class="row-chevron">›</span>
      </button>

      <button
        class="menu-row ps-focus"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "gm-art",
          scope: "game-menu",
          zone: "game-menu-list",
          row: 3 + rowOffset,
          col: 0,
          onSelect: async () => {
            playSelect();
            deck.closeOverlay(true);
            await deck.refreshGameArt(game.id);
          },
        }}
      >
        <span>Check for Artwork</span>
      </button>

      <button
        class="menu-row ps-focus"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "gm-edit",
          scope: "game-menu",
          zone: "game-menu-list",
          row: 4 + rowOffset,
          col: 0,
          onSelect: () => {
            playSelect();
            deck.openOverlay("settings", {
              section: "games",
              editGameId: game.id,
            });
          },
        }}
      >
        <span>Manage Game Content</span>
        <span class="row-chevron">›</span>
      </button>

      <button
        class="menu-row ps-focus"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "gm-info",
          scope: "game-menu",
          zone: "game-menu-list",
          row: 5 + rowOffset,
          col: 0,
          onSelect: () => {
            playSelect();
            deck.openOverlay("game-info");
          },
        }}
      >
        <span>Information</span>
        <span class="row-chevron">›</span>
      </button>

      <div class="divider"></div>

      <button
        class="menu-row is-danger ps-focus"
        style="--focus-radius: 8px"
        use:focusable={{
          id: "gm-remove",
          scope: "game-menu",
          zone: "game-menu-list",
          row: 6 + rowOffset,
          col: 0,
          onSelect: async () => {
            const title = game.title;
            playSelect();
            deck.closeOverlay(true);
            if (!(await deck.deleteGame(game.id))) return;
            deck.pushToast({
              title: `Deleted ${title}`,
              kind: "info",
            });
          },
        }}
      >
        <span>Delete</span>
      </button>
    </div>

    <div class="menu-hints">
      <ActionHints
        hints={[
          { button: "cross", label: "Select" },
          { button: "circle", label: "Back" },
        ]}
      />
    </div>
  </div>
{/if}

<style>
  .menu-scrim {
    position: fixed;
    inset: 0;
    z-index: 55;
    background: rgba(8, 10, 15, 0.42);
    display: flex;
    align-items: flex-end;
    justify-content: flex-start;
    padding: 0 0 74px calc(var(--focal-x) + 350px);
    animation: scrimFade 160ms ease;
  }

  .ps-popover {
    width: 312px;
    padding: 8px;
    border-radius: 12px;
    background: var(--bg-sheet);
    border: 1px solid var(--border-bright);
    box-shadow: 0 26px 58px rgb(var(--shade-rgb) / 0.82);
    backdrop-filter: blur(30px);
    display: flex;
    flex-direction: column;
    gap: 2px;
    animation: popScale 220ms var(--ease-ps-expo);
    transform-origin: left bottom;
    will-change: transform, opacity;
  }

  .menu-row {
    width: 100%;
    text-align: left;
    padding: 11px 15px;
    border-radius: 8px;
    font-size: calc(15px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--fg);
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
  }

  .menu-row:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.15);
  }

  .row-chevron,
  .row-check {
    font-size: calc(16px * var(--text-scale, 1));
    color: rgb(var(--fg-rgb) / 0.7);
  }

  .menu-row.is-danger {
    color: var(--ps-danger);
  }

  .divider {
    height: 1px;
    margin: 4px 10px;
    background: rgb(var(--fg-rgb) / 0.1);
  }

  .menu-hints {
    position: fixed;
    right: var(--safe-x);
    bottom: 34px;
  }

  @keyframes scrimFade {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @keyframes popScale {
    from {
      opacity: 0;
      transform: scale3d(0.94, 0.94, 1);
    }
    to {
      opacity: 1;
      transform: scale3d(1, 1, 1);
    }
  }
</style>
