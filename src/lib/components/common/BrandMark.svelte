<script lang="ts">
  import {
    BRAND_MARK_PLUS,
    BRAND_MARK_PLUS_WIDTH,
    BRAND_MARK_RING,
    BRAND_MARK_RING_WIDTH,
    BRAND_MARK_SIZE,
  } from "../../graphics/brandMark";

  let { size = 40, class: className = "" }: { size?: number; class?: string } = $props();
</script>

<svg
  class={className}
  viewBox="0 0 {BRAND_MARK_SIZE} {BRAND_MARK_SIZE}"
  width={size}
  height={size}
  fill="none"
  stroke="currentColor"
  stroke-linecap="round"
  aria-hidden="true"
>
  <path d={BRAND_MARK_RING} stroke-width={BRAND_MARK_RING_WIDTH} />
  <path d={BRAND_MARK_PLUS} stroke-width={BRAND_MARK_PLUS_WIDTH} />
</svg>
