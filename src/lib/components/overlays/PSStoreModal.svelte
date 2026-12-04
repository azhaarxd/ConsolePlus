<script lang="ts">
  import { sourceLabel } from "../../gameSource";
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import ActionHints from "../common/ActionHints.svelte";

  const infoGame = $derived(deck.focusedGame);
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="modal-scrim" onclick={() => deck.closeOverlay()}>
  {#if infoGame}
    <!-- Authentic 1:1 PS5 "Information" Technical Metadata Sheet -->
    <div class="info-sheet" onclick={(e) => e.stopPropagation()} role="dialog" aria-label="Game Information" tabindex="-1">
      <header class="sheet-top">
        <h2>Information</h2>
        <span>{infoGame.title}</span>
      </header>

      <div class="kv-table">
        <div class="kv-row">
          <span>Title</span>
          <strong>{infoGame.title}</strong>
        </div>
        <div class="kv-row">
          <span>Source</span>
          <strong>{sourceLabel(infoGame)}</strong>
        </div>
        <div class="kv-row">
          <span>Total Playtime</span>
          <strong>{Math.floor(infoGame.playtimeMinutes / 60)}h {infoGame.playtimeMinutes % 60}m</strong>
        </div>
        <div class="kv-row">
          <span>Display Compositor</span>
          <strong>
            {infoGame.useGamescope
              ? `Gamescope (${infoGame.gamescopeArgs || "-f"})`
              : "Native Wayland"}
          </strong>
        </div>
        <div class="kv-row">
          <span>Launch Command</span>
          <code>{infoGame.launchCmd}</code>
        </div>
        {#if infoGame.workingDir}
          <div class="kv-row">
            <span>Install Location</span>
            <code>{infoGame.workingDir}</code>
          </div>
        {/if}
        <div class="kv-row">
          <span>Last Played</span>
          <strong>
            {infoGame.lastPlayed
              ? new Date(infoGame.lastPlayed).toLocaleString()
              : "Never"}
          </strong>
        </div>
      </div>

      <div class="sheet-footer">
        <button
          class="ok-pill ps-focus ps-has-frame"
          style="--focus-radius: 999px"
          use:focusable={{
            id: "info-ok-btn",
            scope: "game-info",
            zone: "info-actions",
            row: 0,
            col: 0,
            onSelect: () => deck.closeOverlay(),
          }}
        >
          <span class="ps-focus-frame" aria-hidden="true"></span>
          <span>OK</span>
        </button>
      </div>
    </div>
  {/if}

  <div class="modal-hints">
    <ActionHints
      hints={[
        { button: "cross", label: "Select" },
        { button: "circle", label: "Back" },
      ]}
    />
  </div>
</div>

<style>
  .modal-scrim {
    position: fixed;
    inset: 0;
    z-index: 64;
    background: rgba(8, 10, 15, 0.88);
    backdrop-filter: blur(28px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 40px var(--safe-x);
    animation: fade 200ms ease;
  }

  .info-sheet {
    width: 100%;
    max-width: 680px;
    padding: 32px 36px;
    border-radius: 18px;
    background: var(--bg-sheet);
    border: 1px solid var(--border-bright);
    box-shadow: 0 28px 64px rgb(var(--shade-rgb) / 0.82);
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  .sheet-top h2 {
    font-size: calc(26px * var(--text-scale, 1));
    font-weight: 300;
  }

  .sheet-top span {
    font-size: calc(14px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  .kv-table {
    display: flex;
    flex-direction: column;
    border-top: 1px solid var(--border-subtle);
  }

  .kv-row {
    padding: 12px 0;
    border-bottom: 1px solid rgb(var(--fg-rgb) / 0.06);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    font-size: calc(14px * var(--text-scale, 1));
  }

  .kv-row span {
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .kv-row strong,
  .kv-row code {
    text-align: right;
    color: var(--fg);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .kv-row code {
    font-size: calc(12.5px * var(--text-scale, 1));
    color: rgb(var(--fg-rgb) / 0.86);
  }

  .sheet-footer {
    display: flex;
    justify-content: center;
  }

  .ok-pill {
    width: 200px;
    height: 46px;
    border-radius: var(--radius-pill);
    background: var(--bg-pill-focus);
    font-size: calc(15px * var(--text-scale, 1));
    font-weight: 600;
    cursor: pointer;
  }

  .modal-hints {
    position: fixed;
    right: var(--safe-x);
    bottom: 32px;
  }

  @keyframes fade {
    from { opacity: 0; }
    to { opacity: 1; }
  }
</style>
