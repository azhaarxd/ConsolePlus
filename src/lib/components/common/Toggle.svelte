<!-- An on/off setting row. Select flips it. -->
<script lang="ts">
  import { focusable, type FocusableOptions } from "../../focus.svelte";
  import { playSelect } from "../../sound";

  type Place = Omit<FocusableOptions, "onSelect" | "onLeft" | "onRight">;

  let {
    label,
    checked,
    onchange,
    focus,
    onText = "On",
    offText = "Off",
  }: {
    label: string;
    checked: boolean;
    onchange: (checked: boolean) => void;
    focus: Place;
    onText?: string;
    offText?: string;
  } = $props();
</script>

<button
  class="control-row ps-focus"
  role="switch"
  aria-checked={checked}
  use:focusable={{ ...focus, onSelect: () => { playSelect(); onchange(!checked); } }}
>
  <span class="control-row-line"><span>{label}</span><strong>{checked ? onText : offText}</strong></span>
</button>
