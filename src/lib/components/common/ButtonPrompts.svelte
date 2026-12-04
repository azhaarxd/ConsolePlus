<script lang="ts">
  import { deck } from "../../state/deck.svelte";
  import ButtonGlyph from "./ButtonGlyph.svelte";
  import type { ControllerButton } from "../../types";

  type PromptEntry = { button: ControllerButton; label: string };

  const prompts = $derived.by<PromptEntry[]>(() => {
    if (deck.overlay === "control-center") {
      return [
        { button: "cross", label: "Select" },
        { button: "circle", label: "Close" },
        { button: "ps", label: "Dismiss" },
      ];
    }
    if (deck.overlay === "search") {
      return [
        { button: "cross", label: "Key / Open" },
        { button: "square", label: "Backspace" },
        { button: "triangle", label: "Space" },
        { button: "circle", label: "Close" },
      ];
    }
    if (deck.overlay === "settings" || deck.overlay === "game-menu") {
      return [
        { button: "cross", label: "Select" },
        { button: "circle", label: "Back" },
      ];
    }
    if (deck.activeTab === "games") {
      return [
        { button: "cross", label: "Select" },
        { button: "options", label: "Game Menu" },
        { button: "r1", label: "Media" },
        { button: "ps", label: "Control Center" },
      ];
    }
    return [
      { button: "cross", label: "Launch" },
      { button: "l1", label: "Games" },
      { button: "ps", label: "Control Center" },
    ];
  });
</script>

<div class="prompts-bar" aria-label="Controller shortcuts">
  {#each prompts as item (item.button + item.label)}
    <div class="prompt-item">
      <ButtonGlyph button={item.button} size={20} />
      <span>{item.label}</span>
    </div>
  {/each}
</div>

<style>
  .prompts-bar {
    position: fixed;
    right: 48px;
    bottom: 28px;
    z-index: 35;
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 8px 16px;
    border-radius: var(--radius-pill);
    background: rgba(8, 12, 24, 0.62);
    border: 1px solid rgb(var(--fg-rgb) / 0.1);
    backdrop-filter: blur(16px);
    pointer-events: none;
  }

  .prompt-item {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: calc(13px * var(--text-scale, 1));
    font-weight: 500;
    letter-spacing: 0.01em;
    color: rgba(241, 245, 249, 0.88);
  }
</style>
