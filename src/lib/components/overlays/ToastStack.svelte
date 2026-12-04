<script lang="ts">
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";
  import PlayStationLogo from "../common/PlayStationLogo.svelte";
</script>

<aside class="toast-stack" aria-live="polite">
  {#each deck.toasts as toast (toast.id)}
    <div class="ps-toast">
      <div class="toast-row">
        <div class="toast-glyph">
          {#if toast.kind === "game-found"}
            <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="1.9">
              <circle cx="12" cy="12" r="9" />
              <circle cx="12" cy="12" r="3" />
            </svg>
          {:else if toast.kind === "session" || toast.kind === "trophy"}
            <svg viewBox="0 0 24 24" width="21" height="21" fill="currentColor" style="color: var(--trophy-gold)">
              <path d="M18 4V3H6v1H3v4c0 2.55 1.92 4.63 4.39 4.94A5.01 5.01 0 0 0 11 15.9V19H7v2h10v-2h-4v-3.1a5.01 5.01 0 0 0 3.61-2.96C19.08 12.63 21 10.55 21 8V4h-3Z" />
            </svg>
          {:else}
            <PlayStationLogo size={20} />
          {/if}
        </div>

        <div class="toast-copy">
          <strong class="toast-title">{toast.title}</strong>
          {#if toast.subtitle}
            <span class="toast-sub">{toast.subtitle}</span>
          {/if}
        </div>

        <button
          class="toast-close"
          aria-label="Dismiss"
          onclick={() => deck.dismissToast(toast.id)}
        >
          ✕
        </button>
      </div>

      {#if toast.kind === "game-found" && toast.foundGame}
        <div class="toast-actions">
          <button
            class="toast-btn is-primary ps-focus"
            style="--focus-radius: 999px"
            use:focusable={{
              id: `toast-add-${toast.id}`,
              scope: "main",
              zone: "toast-actions",
              row: 0,
              col: 0,
              downZone: "topbar",
              onSelect: () => deck.acceptFoundGameToast(toast),
            }}
          >
            <ButtonGlyph button="square" size={16} />
            <span>Add to Home</span>
          </button>

          <button
            class="toast-btn ps-focus"
            style="--focus-radius: 999px"
            use:focusable={{
              id: `toast-ignore-${toast.id}`,
              scope: "main",
              zone: "toast-actions",
              row: 0,
              col: 1,
              downZone: "topbar",
              onSelect: () => deck.ignoreFoundGameToast(toast),
            }}
          >
            <ButtonGlyph button="triangle" size={16} />
            <span>Dismiss</span>
          </button>
        </div>
      {/if}
    </div>
  {/each}
</aside>

<style>
  .toast-stack {
    position: fixed;
    top: 31px;
    right: 32px;
    z-index: 88;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 10px;
    pointer-events: none;
  }

  /* 1:1 PS5 Top-Right Frosted Notification Card (positioned cleanly below TopBar Clock) */
  .ps-toast {
    pointer-events: auto;
    min-width: 350px;
    max-width: 540px;
    padding: 14px 18px;
    border-radius: 14px;
    background: var(--bg-sheet);
    border: 1px solid var(--border-subtle);
    box-shadow: 0 22px 52px rgb(var(--shade-rgb) / 0.76);
    backdrop-filter: blur(26px);
    display: flex;
    flex-direction: column;
    gap: 12px;
    animation: psToastSlide 480ms var(--ease-ps-expo);
    will-change: transform, opacity;
  }

  .toast-row {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .toast-glyph {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: rgb(var(--fg-rgb) / 0.08);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg);
    flex-shrink: 0;
  }

  .toast-copy {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .toast-title {
    font-size: calc(14.5px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
  }

  .toast-sub {
    font-size: calc(12.5px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }

  .toast-close {
    font-size: calc(12px * var(--text-scale, 1));
    color: var(--text-muted);
    cursor: pointer;
    padding: 4px;
  }

  .toast-actions {
    display: flex;
    gap: 8px;
  }

  .toast-btn {
    flex: 1;
    height: 36px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.1);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    font-size: calc(12.5px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
    cursor: pointer;
  }

  .toast-btn.is-primary {
    background: rgb(var(--fg-rgb) / 0.22);
  }

  @keyframes psToastSlide {
    from {
      opacity: 0;
      transform: translate3d(48px, 0, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }
</style>
