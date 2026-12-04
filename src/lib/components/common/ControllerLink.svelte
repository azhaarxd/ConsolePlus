<script lang="ts">
  import ControllerBlueprint from "./ControllerBlueprint.svelte";
  import { controllerState } from "../../input.svelte";
  import { deck } from "../../state/deck.svelte";
  import type { ControllerLink } from "../../types";

  let {
    compact = false,
    toast = false,
    keyboard = false,
    splash = false,
    battery = false,
  }: {
    compact?: boolean;
    toast?: boolean;
    keyboard?: boolean;
    splash?: boolean;
    battery?: boolean;
  } = $props();

  const hasPad = $derived(
    !keyboard &&
      (Boolean(deck.systemStatus.controller?.connected) ||
        deck.controllerLink === "connected" ||
        controllerState.gamepadId !== null)
  );
  const state = $derived<ControllerLink>(
    keyboard ? "keyboard" : hasPad ? "connected" : deck.controllerLink
  );
  const searching = $derived(state === "searching" || state === "connecting");
  const controllerName = $derived(
    deck.systemStatus.controller?.connected && deck.systemStatus.controller.name
      ? deck.systemStatus.controller.name
      : controllerState.gamepadId
        ? controllerState.gamepadId.replace(/\s*\(.*?\)\s*/g, "").trim() || "Wireless Controller"
        : "Wireless Controller"
  );
  const battPct = $derived(deck.systemStatus.controller?.battery);
  const battBars = $derived(
    battPct == null ? 3 : battPct >= 70 ? 3 : battPct >= 35 ? 2 : battPct > 8 ? 1 : 0
  );

  const labels: Record<ControllerLink, string> = {
    idle: "DualSense Wireless Controller",
    searching: "Searching for controller…",
    connecting: "Connecting controller…",
    connected: "Controller connected",
    keyboard: "Keyboard & Mouse",
    unpaired: "No controller paired",
    unavailable: "Bluetooth unavailable",
  };
</script>

{#if toast}
  <!-- Authentic PS5 Top-Corner Controller Connected Notification Card -->
  <div class="ps5-ctrl-toast" role="status" aria-live="polite">
    <div class="toast-icon-wrap">
      <svg class="toast-ctrl-svg" viewBox="0 0 36 24" aria-hidden="true">
        <path
          fill="currentColor"
          d="M7 2c3-1 5 0 7 2h8c2-2 5-3 7-2 4 2 5 7 6 16 0 4-3 6-6 3l-5-6H12l-5 6c-3 3-6 1-6-3C2 9 3 4 7 2Z"
        />
      </svg>
      <span class="toast-lightbar" aria-hidden="true"></span>
    </div>

    <div class="toast-copy">
      <div class="toast-title-row">
        <strong>{controllerName}</strong>
        <span class="player-pill">P1</span>
      </div>
      <div class="toast-sub-row">
        <span>Connected</span>
        <span class="dot">•</span>
        <span class="ps5-batt-shell" aria-label={battPct != null ? `Battery ${battPct}%` : "Connected"}>
          <i class:is-lit={battBars >= 1}></i>
          <i class:is-lit={battBars >= 2}></i>
          <i class:is-lit={battBars >= 3}></i>
        </span>
        {#if battPct != null}
          <span class="batt-pct">{battPct}%</span>
        {/if}
      </div>
    </div>
  </div>
{:else if compact}
  <!-- Authentic 1:1 PS5 Top-Right / Control Center DualSense + 3-Segment Battery Indicator -->
  <div
    class="ps5-ctrl-pill"
    class:is-searching={searching}
    style="--lamp: {state === 'connected' ? '#38a8ff' : '#f59e0b'}"
  >
    {#if keyboard}
      <span class="keyboard-icon" aria-hidden="true">⌨</span>
    {:else}
      <svg class="mini-ctrl-icon" viewBox="0 0 36 24" aria-hidden="true">
        <path
          fill="currentColor"
          d="M7 2c3-1 5 0 7 2h8c2-2 5-3 7-2 4 2 5 7 6 16 0 4-3 6-6 3l-5-6H12l-5 6c-3 3-6 1-6-3C2 9 3 4 7 2Z"
        />
      </svg>
    {/if}

    {#if state === "connected"}
      <span class="ctrl-status-label">{controllerName}</span>
      {#if battery}
        <span class="ps5-batt-shell" aria-label={battPct != null ? `Controller battery ${battPct}%` : "Connected"}>
          <i class:is-lit={battBars >= 1}></i>
          <i class:is-lit={battBars >= 2}></i>
          <i class:is-lit={battBars >= 3}></i>
        </span>
      {/if}
    {:else}
      <span class="ctrl-status-label">{labels[state]}</span>
    {/if}
  </div>
{:else}
  <!-- Full Clean DualSense Card Illustration (e.g., Settings / Accessories Sheet) -->
  <div
    class="ps5-ctrl-showcase"
    class:is-splash={splash}
    style="--lamp: {state === 'connected' ? '#0070d1' : '#f59e0b'}"
  >
    <div class="showcase-art">
      <ControllerBlueprint monochrome={false} />
    </div>
    <div class="showcase-meta">
      <strong>{state === "connected" ? controllerName : labels[state]}</strong>
      {#if state === "connected" && battPct != null}
        <span>Connected • Battery {battPct}%</span>
      {:else if state === "connected"}
        <span>Controller connected • Player 1</span>
      {:else}
        <span>{labels[state]}</span>
      {/if}
    </div>
  </div>
{/if}

<style>
  .keyboard-icon { font-size: calc(30px * var(--text-scale, 1)); }

  .ps5-ctrl-toast {
    display: flex;
    align-items: center;
    gap: 16px;
    min-width: 310px;
    max-width: 440px;
    padding: 14px 20px;
    color: var(--fg);
    pointer-events: none;
  }

  .toast-icon-wrap {
    position: relative;
    width: 52px;
    height: 44px;
    border-radius: 12px;
    background: rgb(var(--accent-rgb) / 0.22);
    border: 1px solid rgba(96, 180, 255, 0.35);
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }

  .toast-ctrl-svg {
    width: 32px;
    color: var(--fg);
    filter: drop-shadow(0 2px 8px rgba(56, 168, 255, 0.55));
  }

  .toast-lightbar {
    position: absolute;
    bottom: 5px;
    width: 18px;
    height: 2.5px;
    border-radius: var(--radius-pill);
    background: #38a8ff;
    box-shadow: 0 0 8px #38a8ff;
  }

  .toast-copy {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .toast-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .toast-title-row strong {
    font-size: calc(15.5px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .player-pill {
    padding: 1px 7px;
    border-radius: var(--radius-pill);
    font-size: calc(11px * var(--text-scale, 1));
    font-weight: 600;
    letter-spacing: 0.04em;
    background: rgb(var(--fg-rgb) / 0.16);
    color: rgb(var(--fg-rgb) / 0.92);
    flex-shrink: 0;
  }

  .toast-sub-row {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: calc(13px * var(--text-scale, 1));
    color: rgb(var(--fg-rgb) / 0.76);
  }

  .dot {
    opacity: 0.55;
  }

  .batt-pct {
    font-variant-numeric: tabular-nums;
    font-size: calc(12.5px * var(--text-scale, 1));
    color: rgb(var(--fg-rgb) / 0.86);
  }

  .ps5-ctrl-pill {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    padding: 5px 10px;
    border-radius: var(--radius-pill);
    color: rgb(var(--fg-rgb) / 0.94);
    pointer-events: none;
  }

  .mini-ctrl-icon {
    width: 30px;
    display: inline-flex;
    align-items: center;
  }

  .ps5-batt-shell {
    position: relative;
    width: 24px;
    height: 12px;
    padding: 2px;
    border-radius: 2.5px;
    border: 1.3px solid rgb(var(--fg-rgb) / 0.82);
    display: inline-grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 1.5px;
  }

  .ps5-batt-shell::after {
    content: "";
    position: absolute;
    right: -3.2px;
    top: 2.6px;
    width: 2px;
    height: 4.4px;
    border-radius: 0 1px 1px 0;
    background: rgb(var(--fg-rgb) / 0.82);
  }

  .ps5-batt-shell i {
    border-radius: 1px;
    background: rgb(var(--fg-rgb) / 0.18);
  }

  .ps5-batt-shell i.is-lit {
    background: var(--fg);
  }

  .ctrl-status-label {
    font-size: calc(13.5px * var(--text-scale, 1));
    font-weight: 400;
    color: rgb(var(--fg-rgb) / 0.88);
    max-width: 220px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* ------------------------------------------------------------------------
     Clean DualSense Showcase (Accessories Sheet)
     ------------------------------------------------------------------------ */
  .ps5-ctrl-showcase {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 8px 0 4px;
  }

  .showcase-art {
    width: 176px;
    filter: drop-shadow(0 16px 28px rgb(var(--shade-rgb) / 0.65));
  }

  .ps5-ctrl-showcase.is-splash .showcase-art {
    width: 132px;
  }

  .showcase-meta {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
  }

  .showcase-meta strong {
    font-size: calc(14px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
  }

  .showcase-meta span {
    font-size: calc(12px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }
</style>
