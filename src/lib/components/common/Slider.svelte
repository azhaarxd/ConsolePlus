<!-- A setting row with a value bar. Left and right step the value; Select runs `onselect` if given. -->
<script lang="ts">
  import { focusable, type FocusableOptions } from "../../focus.svelte";
  import { playMove, playSelect } from "../../sound";

  type Place = Omit<FocusableOptions, "onSelect" | "onLeft" | "onRight">;

  let {
    label,
    value,
    onchange,
    focus,
    min = 0,
    max = 100,
    step = 5,
    format = (value: number) => `${value}%`,
    onselect,
  }: {
    label: string;
    value: number;
    onchange: (value: number) => void;
    focus: Place;
    min?: number;
    max?: number;
    step?: number;
    format?: (value: number) => string;
    onselect?: () => void;
  } = $props();

  function nudge(direction: -1 | 1): true {
    const next = Math.min(max, Math.max(min, value + direction * step));
    if (next !== value) {
      onchange(next);
      playMove();
    }
    return true;
  }

  const fraction = $derived(max > min ? (value - min) / (max - min) : 0);
</script>

<button
  class="control-row ps-focus"
  role="slider"
  aria-label={label}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={value}
  aria-valuetext={format(value)}
  use:focusable={{
    ...focus,
    onLeft: () => nudge(-1),
    onRight: () => nudge(1),
    onSelect: () => { if (onselect) { playSelect(); onselect(); } },
  }}
>
  <span class="control-row-line"><span>{label}</span><strong>{format(value)}</strong></span>
  <span class="control-slider-track">
    <span class="control-slider-fill" style="transform: scaleX({fraction})"></span>
  </span>
</button>
