<!-- A setting row that does something when selected: one option in a list, or a value that
     changes each time. `value` shows on the right and `detail` on a second line. -->
<script lang="ts">
  import { focusable, type FocusableOptions } from "../../focus.svelte";
  import { playSelect } from "../../sound";

  type Place = Omit<FocusableOptions, "onSelect" | "onLeft" | "onRight">;

  let {
    label,
    onselect,
    focus,
    value,
    detail,
    selected,
  }: {
    label: string;
    onselect: () => void;
    focus: Place;
    value?: string;
    detail?: string;
    /** Marks the current option in a list. */
    selected?: boolean;
  } = $props();
</script>

<button
  class="control-row ps-focus"
  class:is-selected={selected}
  aria-pressed={selected}
  disabled={focus.disabled}
  use:focusable={{ ...focus, onSelect: () => { playSelect(); onselect(); } }}
>
  <span class="control-row-line"><span>{label}</span>{#if value}<strong>{value}</strong>{/if}</span>
  {#if detail}<span class="control-row-detail">{detail}</span>{/if}
</button>
