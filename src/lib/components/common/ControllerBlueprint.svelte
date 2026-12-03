<script lang="ts">
  let {
    compact = false,
    monochrome = false,
  }: {
    compact?: boolean;
    monochrome?: boolean;
  } = $props();

  const uid = $props.id();
</script>

<!-- Authentic Sony PS5 DualSense Wireless Controller Clean Vector Illustration
     Zero CAD gridlines, zero engineering crosshairs — pure Sony industrial design -->
<svg
  class="dualsense-svg"
  class:is-compact={compact}
  class:is-mono={monochrome}
  viewBox="0 0 320 210"
  fill="none"
  aria-hidden="true"
  focusable="false"
>
  <defs>
    <linearGradient id="{uid}-shell" x1="160" y1="18" x2="160" y2="196" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color={monochrome ? "rgba(255,255,255,0.16)" : "#eef1f6"} />
      <stop offset="65%" stop-color={monochrome ? "rgba(255,255,255,0.08)" : "#d5dbe5"} />
      <stop offset="100%" stop-color={monochrome ? "rgba(255,255,255,0.04)" : "#b2bac8"} />
    </linearGradient>
    <linearGradient id="{uid}-core" x1="160" y1="84" x2="160" y2="188" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color={monochrome ? "rgba(255,255,255,0.09)" : "#1c2029"} />
      <stop offset="100%" stop-color={monochrome ? "rgba(255,255,255,0.04)" : "#0d0f14"} />
    </linearGradient>
    <linearGradient id="{uid}-touch" x1="160" y1="26" x2="160" y2="86" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color={monochrome ? "rgba(255,255,255,0.14)" : "#ebeff5"} />
      <stop offset="100%" stop-color={monochrome ? "rgba(255,255,255,0.06)" : "#cfd6e2"} />
    </linearGradient>
    <filter id="{uid}-glow" x="-30%" y="-30%" width="160%" height="160%">
      <feGaussianBlur stdDeviation="3.2" result="blur" />
      <feMerge>
        <feMergeNode in="blur" />
        <feMergeNode in="SourceGraphic" />
      </feMerge>
    </filter>
  </defs>

  <!-- L1 / R1 Shoulder Bumpers -->
  <path
    d="M66 34 C78 24, 102 22, 114 26 L112 36 C96 34, 78 36, 64 44 Z"
    fill={monochrome ? "rgba(255,255,255,0.14)" : "#1e222b"}
    stroke="rgba(255,255,255,0.38)"
    stroke-width={compact ? "2.4" : "1.2"}
  />
  <path
    d="M254 34 C242 24, 218 22, 206 26 L208 36 C224 34, 242 36, 256 44 Z"
    fill={monochrome ? "rgba(255,255,255,0.14)" : "#1e222b"}
    stroke="rgba(255,255,255,0.38)"
    stroke-width={compact ? "2.4" : "1.2"}
  />

  <!-- Lower Black DualSense Inner Core / Grip Seam -->
  <path
    d="M92 92 C104 82, 216 82, 228 92 L248 156 C242 174, 226 184, 214 176 L195 142 C188 130, 178 126, 160 126 C142 126, 132 130, 125 142 L106 176 C94 184, 78 174, 72 156 Z"
    fill="url(#{uid}-core)"
    stroke="rgba(255,255,255,0.26)"
    stroke-width={compact ? "2" : "1"}
  />

  <!-- Two-Tone Pearl White Outer Ergonomic Shell -->
  <path
    d="M110 28 H210 C236 28, 258 40, 270 62 C281 82, 289 114, 294 146 C298 171, 289 190, 272 194 C256 198, 242 188, 232 168 L216 134 C208 118, 198 100, 194 84 L126 84 C122 100, 112 118, 104 134 L88 168 C78 188, 64 198, 48 194 C31 190, 22 171, 26 146 C31 114, 39 82, 50 62 C62 40, 84 28, 110 28 Z"
    fill="url(#{uid}-shell)"
    stroke={monochrome ? "rgba(255,255,255,0.72)" : "rgba(255,255,255,0.5)"}
    stroke-width={compact ? "3.2" : "1.5"}
    stroke-linejoin="round"
  />

  <!-- Iconic DualSense Blue/Ice Lightbar Blades Flanking Touchpad -->
  <path
    class="lightbar"
    d="M111 31 L119 79 M209 31 L201 79"
    stroke="var(--lamp, #38a8ff)"
    stroke-width={compact ? "4.5" : "2.8"}
    stroke-linecap="round"
    filter={compact ? undefined : `url(#${uid}-glow)`}
  />

  <!-- Central Trapezoid DualSense Touchpad -->
  <path
    d="M114 29 H206 L199 77 C198 81, 195 83, 191 83 H129 C125 83, 122 81, 121 77 Z"
    fill="url(#{uid}-touch)"
    stroke={monochrome ? "rgba(255,255,255,0.55)" : "rgba(18,22,30,0.35)"}
    stroke-width={compact ? "2.4" : "1.2"}
  />

  {#if !compact}
    <!-- Create & Options Capsule Buttons -->
    <rect x="98" y="42" width="6" height="13" rx="3" transform="rotate(-14 98 42)" fill={monochrome ? "rgba(255,255,255,0.55)" : "#8c96a6"} />
    <rect x="216" y="40" width="6" height="13" rx="3" transform="rotate(14 216 40)" fill={monochrome ? "rgba(255,255,255,0.55)" : "#8c96a6"} />

    <!-- Left Crystal D-Pad -->
    <g fill={monochrome ? "rgba(255,255,255,0.22)" : "rgba(255,255,255,0.75)"} stroke={monochrome ? "rgba(255,255,255,0.62)" : "rgba(30,35,46,0.35)"} stroke-width="1.1">
      <rect x="70" y="54" width="12" height="14" rx="3.5" />
      <rect x="70" y="78" width="12" height="14" rx="3.5" />
      <rect x="56" y="67" width="14" height="12" rx="3.5" />
      <rect x="82" y="67" width="14" height="12" rx="3.5" />
    </g>

    <!-- Right Monochrome Crystal Action Buttons (PS5 DualSense signature clear monochrome!) -->
    <g fill={monochrome ? "rgba(255,255,255,0.2)" : "rgba(255,255,255,0.82)"} stroke={monochrome ? "rgba(255,255,255,0.65)" : "rgba(30,35,46,0.35)"} stroke-width="1.1">
      <circle cx="244" cy="57" r="6.8" />
      <circle cx="260" cy="73" r="6.8" />
      <circle cx="244" cy="89" r="6.8" />
      <circle cx="228" cy="73" r="6.8" />
    </g>

    <!-- Symmetrical DualSense Thumbsticks -->
    {#each [124, 196] as sx}
      <circle cx={sx} cy="106" r="16.5" fill={monochrome ? "rgba(255,255,255,0.12)" : "#11141c"} stroke="rgba(255,255,255,0.34)" stroke-width="1.2" />
      <circle cx={sx} cy="106" r="11.5" fill={monochrome ? "rgba(255,255,255,0.2)" : "#232834"} stroke="rgba(255,255,255,0.24)" stroke-width="1" />
    {/each}

    <!-- Central PS Button + Speaker Grille + Mic Mute Slit -->
    <g fill="rgba(255,255,255,0.35)">
      <circle cx="155" cy="91" r="1.1" />
      <circle cx="160" cy="91" r="1.1" />
      <circle cx="165" cy="91" r="1.1" />
      <circle cx="157.5" cy="94.5" r="1.1" />
      <circle cx="162.5" cy="94.5" r="1.1" />
    </g>

    <!-- Center PlayStation Emblem -->
    <circle class="ps-center-ring" cx="160" cy="107" r="8.5" fill={monochrome ? "rgba(255,255,255,0.22)" : "#141821"} stroke="var(--lamp, #ffffff)" stroke-width="1.3" />
    <g transform="translate(154.6 102.8) scale(0.088)">
      <path
        fill="#ffffff"
        d="M2.49,69.39c-4.61,3.07-3.07,8.9,6.75,11.67c10.13,3.38,21.18,4.3,31.93,2.46c0.61,0,1.23-0.31,1.54-0.31V72.76l-10.44,3.38c-3.99,1.23-7.98,1.54-11.97,0.61c-3.07-0.92-2.46-2.76,1.23-4.3l21.18-7.37V53.73L13.23,63.86C9.55,65.09,5.86,66.93,2.49,69.39L2.49,69.39z M73.71,23.33v29.78c12.59,6.14,22.41,0,22.41-15.96c0-16.27-5.83-23.64-22.72-29.47C64.5,4.6,55.29,1.84,46.08,0v88.73l21.49,6.45V20.57c0-3.38,0-5.83,2.46-4.91C73.41,16.58,73.71,19.96,73.71,23.33L73.71,23.33z M113.63,62.32c-8.9-3.07-18.42-4.3-27.63-3.38c-4.91,0.31-9.52,1.54-13.82,3.07l-0.92,0.31V74.3l19.96-7.37c3.99-1.23,7.98-1.54,11.97-0.61c3.07,0.92,2.46,2.76-1.23,4.3l-30.7,11.36v11.67l42.37-15.66c3.07-1.23,5.83-2.76,8.29-5.22C124.07,69.69,123.15,65.39,113.63,62.32L113.63,62.32z"
      />
    </g>

    <!-- Mic Mute Button Pill -->
    <rect x="155.5" y="118.5" width="9" height="2.6" rx="1.3" fill="rgba(255,255,255,0.45)" />
  {:else}
    <!-- Ultra-clean compact icon thumbsticks -->
    <circle cx="122" cy="106" r="15" fill="rgba(255,255,255,0.22)" stroke="rgba(255,255,255,0.65)" stroke-width="2.4" />
    <circle cx="198" cy="106" r="15" fill="rgba(255,255,255,0.22)" stroke="rgba(255,255,255,0.65)" stroke-width="2.4" />
  {/if}
</svg>

<style>
  .dualsense-svg {
    display: block;
    width: 100%;
    height: auto;
    overflow: visible;
  }

  .lightbar {
    animation: lightbarPulse 3.8s ease-in-out infinite;
  }

  @keyframes lightbarPulse {
    0%, 100% {
      opacity: 0.72;
    }
    50% {
      opacity: 1;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .lightbar {
      animation: none;
    }
  }

  :global(html.is-game-suspended) .lightbar {
    animation-play-state: paused;
  }
</style>
