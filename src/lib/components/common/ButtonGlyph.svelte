<script lang="ts">
  import type { ControllerButton } from "../../types";

  let {
    button,
    size = 22,
    active = false,
  }: {
    button: ControllerButton;
    size?: number;
    active?: boolean;
  } = $props();

  const isBumper = $derived(
    button === "l1" || button === "r1" || button === "l2" || button === "r2"
  );
  const isCapsule = $derived(button === "options" || button === "share");
</script>

<!-- Authentic PS5 Monochrome White/Silver DualSense OS Button Glyphs -->
<span
  class="glyph"
  class:is-bumper={isBumper}
  class:is-capsule={isCapsule}
  class:is-active={active}
  style="--glyph-size: {size}px"
  aria-hidden="true"
>
  {#if button === "cross"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <circle cx="12" cy="12" r="10.2" fill="rgba(255,255,255,0.92)" />
      <path d="M8.4 8.4L15.6 15.6M15.6 8.4L8.4 15.6" stroke="#090b10" stroke-width="2.15" stroke-linecap="round" />
    </svg>
  {:else if button === "circle"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <circle cx="12" cy="12" r="10.2" fill="rgba(255,255,255,0.92)" />
      <circle cx="12" cy="12" r="4.6" fill="none" stroke="#090b10" stroke-width="2.15" />
    </svg>
  {:else if button === "triangle"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <circle cx="12" cy="12" r="10.2" fill="rgba(255,255,255,0.92)" />
      <path d="M12 7.1L16.7 15.3H7.3L12 7.1Z" fill="none" stroke="#090b10" stroke-width="2.05" stroke-linejoin="round" />
    </svg>
  {:else if button === "square"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <circle cx="12" cy="12" r="10.2" fill="rgba(255,255,255,0.92)" />
      <rect x="7.9" y="7.9" width="8.2" height="8.2" rx="1.1" fill="none" stroke="#090b10" stroke-width="2.05" />
    </svg>
  {:else if button === "l1" || button === "r1" || button === "l2" || button === "r2"}
    <svg viewBox="0 0 34 20" width={Math.round(size * 1.45)} height={Math.round(size * 0.88)}>
      <rect x="1" y="2" width="32" height="16" rx="5.5" fill="rgba(255,255,255,0.9)" />
      <text x="17" y="13.5" text-anchor="middle" font-size="9.5" font-weight="700" fill="#090b10" letter-spacing="0.4">
        {button.toUpperCase()}
      </text>
    </svg>
  {:else if button === "options"}
    <svg viewBox="0 0 24 20" width={Math.round(size * 1.1)} height={Math.round(size * 0.9)}>
      <rect x="4.5" y="2" width="15" height="16" rx="7.5" fill="rgba(255,255,255,0.9)" />
      <path d="M9.2 7.6H14.8M9.2 10H14.8M9.2 12.4H14.8" stroke="#090b10" stroke-width="1.55" stroke-linecap="round" />
    </svg>
  {:else if button === "share"}
    <svg viewBox="0 0 24 20" width={Math.round(size * 1.1)} height={Math.round(size * 0.9)}>
      <rect x="4.5" y="2" width="15" height="16" rx="7.5" fill="rgba(255,255,255,0.9)" />
      <path d="M9.6 12.6L8.6 7.8M12 12.2V7.2M14.4 12.6L15.4 7.8" stroke="#090b10" stroke-width="1.5" stroke-linecap="round" />
    </svg>
  {:else if button === "ps"}
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <circle cx="12" cy="12" r="10.4" fill="rgba(255,255,255,0.16)" stroke="currentColor" stroke-width="1.45" />
      <g transform="translate(5.4 6.72) scale(0.1074)">
        <path
          fill="currentColor"
          d="M2.49,69.39c-4.61,3.07-3.07,8.9,6.75,11.67c10.13,3.38,21.18,4.3,31.93,2.46c0.61,0,1.23-0.31,1.54-0.31V72.76l-10.44,3.38c-3.99,1.23-7.98,1.54-11.97,0.61c-3.07-0.92-2.46-2.76,1.23-4.3l21.18-7.37V53.73L13.23,63.86C9.55,65.09,5.86,66.93,2.49,69.39L2.49,69.39z M73.71,23.33v29.78c12.59,6.14,22.41,0,22.41-15.96c0-16.27-5.83-23.64-22.72-29.47C64.5,4.6,55.29,1.84,46.08,0v88.73l21.49,6.45V20.57c0-3.38,0-5.83,2.46-4.91C73.41,16.58,73.71,19.96,73.71,23.33L73.71,23.33z M113.63,62.32c-8.9-3.07-18.42-4.3-27.63-3.38c-4.91,0.31-9.52,1.54-13.82,3.07l-0.92,0.31V74.3l19.96-7.37c3.99-1.23,7.98-1.54,11.97-0.61c3.07,0.92,2.46,2.76-1.23,4.3l-30.7,11.36v11.67l42.37-15.66c3.07-1.23,5.83-2.76,8.29-5.22C124.07,69.69,123.15,65.39,113.63,62.32L113.63,62.32z"
        />
      </g>
    </svg>
  {:else}
    <!-- Monochrome PS5 D-Pad directional badge -->
    <svg viewBox="0 0 24 24" width={size} height={size}>
      <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="rgba(255,255,255,0.16)" stroke="currentColor" stroke-width="1.35" />
      {#if button === "up"}
        <path d="M12 7.5L16.5 13.5H7.5L12 7.5Z" fill="currentColor" />
      {:else if button === "down"}
        <path d="M12 16.5L16.5 10.5H7.5L12 16.5Z" fill="currentColor" />
      {:else if button === "left"}
        <path d="M7.5 12L13.5 7.5V16.5L7.5 12Z" fill="currentColor" />
      {:else}
        <path d="M16.5 12L10.5 7.5V16.5L16.5 12Z" fill="currentColor" />
      {/if}
    </svg>
  {/if}
</span>

<style>
  .glyph {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: rgba(248, 250, 252, 0.95);
    line-height: 0;
    flex-shrink: 0;
    transition: transform 140ms ease, opacity 140ms ease;
  }

  .glyph.is-active {
    transform: scale3d(1.16, 1.16, 1);
    color: var(--fg);
  }
</style>
