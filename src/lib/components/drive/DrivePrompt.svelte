<script lang="ts">
  import { fade } from "svelte/transition";
  import { deck } from "../../state/deck.svelte";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";
  import DriveStage from "./DriveStage.svelte";

  // Shown when a game's drive isn't connected. The game starts by itself once it is.
  const prompt = $derived(deck.drivePrompt);
</script>

{#if prompt}
  <div
    class="drive-prompt"
    transition:fade={{ duration: 280 }}
    role="dialog"
    aria-modal="true"
    aria-labelledby="drive-prompt-title"
  >
    <header>
      <h1 id="drive-prompt-title">
        {prompt.connected ? `${prompt.label} connected` : `Connect ${prompt.label}`}
      </h1>
      <p>
        {#if prompt.connected}
          Starting {prompt.title}…
        {:else}
          {prompt.title} is installed on {prompt.label}. Connect the drive to your laptop to play.
        {/if}
      </p>
    </header>

    <div class="stage">
      <DriveStage mode="connect" connected={prompt.connected} />
    </div>

    <footer>
      <div class="status" class:connected={prompt.connected} aria-live="polite">
        {#if prompt.connected}
          <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true">
            <path d="M5 12.5l4.5 4.5L19 7.5" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          Drive connected
        {:else}
          <span class="spinner" aria-hidden="true"></span>
          Waiting for {prompt.label}…
        {/if}
      </div>
      {#if !prompt.connected}
        <button class="cancel" onclick={() => deck.cancelDrivePrompt()}>
          <ButtonGlyph button="circle" size={26} />
          Cancel
        </button>
      {/if}
    </footer>
  </div>
{/if}

<style>
  .drive-prompt {
    position: absolute;
    inset: 0;
    z-index: 86;
    display: flex;
    flex-direction: column;
    align-items: center;
    color: var(--fg);
    background:
      radial-gradient(ellipse 70% 55% at 50% 62%, rgba(24, 58, 128, 0.55), transparent 70%),
      radial-gradient(ellipse 120% 90% at 50% 40%, rgba(6, 10, 22, 0.94), rgb(var(--shade-rgb) / 0.98));
    backdrop-filter: blur(18px);
  }

  header {
    margin-top: 118px;
    text-align: center;
  }

  h1 {
    margin: 0;
    font-size: 46px;
    font-weight: 300;
    letter-spacing: -0.005em;
  }

  p {
    margin: 18px 0 0;
    font-size: calc(24px * var(--text-scale, 1));
    font-weight: 300;
    color: rgba(235, 240, 250, 0.72);
  }

  .stage {
    position: relative;
    width: 1640px;
    height: 600px;
    margin-top: 34px;
  }

  footer {
    position: absolute;
    bottom: 92px;
    left: 0;
    right: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 34px;
  }

  .status {
    display: flex;
    align-items: center;
    gap: 14px;
    height: 56px;
    padding: 0 30px;
    border-radius: 28px;
    font-size: calc(22px * var(--text-scale, 1));
    font-weight: 400;
    background: rgb(var(--fg-rgb) / 0.07);
    border: 1px solid rgb(var(--fg-rgb) / 0.1);
    transition: background 300ms ease, color 300ms ease;
  }

  .status.connected {
    color: #0b1020;
    background: var(--fg);
  }

  .spinner {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    border: 2.5px solid rgb(var(--fg-rgb) / 0.22);
    border-top-color: #ffffff;
    animation: spin 900ms linear infinite;
  }

  .cancel {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: calc(22px * var(--text-scale, 1));
    font-weight: 300;
    color: rgb(var(--fg-rgb) / 0.85);
    cursor: pointer;
  }

  @keyframes spin {
    to { rotate: 360deg; }
  }
</style>
