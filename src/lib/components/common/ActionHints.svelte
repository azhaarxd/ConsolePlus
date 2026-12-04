<script lang="ts">
  import type { ControllerButton } from "../../types";
  import ButtonGlyph from "./ButtonGlyph.svelte";

  let {
    hints,
    align = "right",
  }: {
    hints: Array<{ button: ControllerButton; label: string }>;
    align?: "left" | "center" | "right" | "between";
  } = $props();
</script>

<footer
  class="ps-action-hints"
  class:is-left={align === "left"}
  class:is-center={align === "center"}
  class:is-between={align === "between"}
  aria-hidden="true"
>
  {#each hints as hint (hint.button + hint.label)}
    <span class="hint-item">
      <ButtonGlyph button={hint.button} size={19} />
      <span class="hint-label">{hint.label}</span>
    </span>
  {/each}
</footer>

<style>
  .ps-action-hints {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 24px;
    pointer-events: none;
  }

  .ps-action-hints.is-left {
    justify-content: flex-start;
  }

  .ps-action-hints.is-center {
    justify-content: center;
  }

  .ps-action-hints.is-between {
    justify-content: space-between;
  }

  .hint-item {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .hint-label {
    font-size: calc(14px * var(--text-scale, 1));
    font-weight: 300;
    letter-spacing: 0.01em;
    color: rgba(241, 245, 249, 0.84);
  }
</style>
