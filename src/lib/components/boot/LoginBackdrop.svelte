<script lang="ts">
  import { startField } from "../../graphics/startupField";
  import { deck } from "../../state/deck.svelte";

  let light = $state<HTMLCanvasElement>();
  let motes = $state<HTMLCanvasElement>();
  let { effects }: { effects: "full" | "reduced" | "off" } = $props();

  $effect(() => {
    if (deck.windowRevealed && effects !== "off" && light && motes) {
      return startField(light, motes, effects !== "full");
    }
  });
</script>

<div
  class="login-field"
  class:entering={deck.stage === "boot" && deck.windowRevealed}
  class:settled={deck.stage === "main"}
  class:wake-background={deck.stage === "boot"}
  data-wake-theme={deck.settings.wakeTheme ?? "cobalt"}
  aria-hidden="true"
>
  {#if deck.stage === "boot"}
    <svg class="wake-wave" viewBox="0 0 1920 1080" preserveAspectRatio="xMidYMid slice">
      <g fill="none" stroke="var(--wake-wave)" stroke-width="1.25">
        <path d="M-80 700 C250 790 475 870 760 760 S1130 480 1430 580 1760 730 2020 700" />
        <path d="M-80 718 C270 805 500 870 770 750 S1130 495 1430 595 1760 745 2020 718" />
        <path d="M-80 736 C285 820 520 875 780 742 S1135 510 1430 610 1765 760 2020 736" />
        <path d="M-80 754 C300 835 535 880 790 734 S1140 525 1435 625 1770 775 2020 754" />
        <path d="M-80 772 C315 850 550 885 800 726 S1145 540 1440 640 1775 790 2020 772" />
        <path d="M-80 790 C330 865 565 890 810 718 S1150 555 1445 655 1780 805 2020 790" />
        <path d="M-80 808 C345 880 580 895 820 710 S1155 570 1450 670 1785 820 2020 808" />
        <path d="M-80 826 C360 895 595 900 830 702 S1160 585 1455 685 1790 835 2020 826" />
        <path d="M-80 844 C375 910 610 905 840 694 S1165 600 1460 700 1795 850 2020 844" />
        <path d="M-80 862 C390 925 625 910 850 686 S1170 615 1465 715 1800 865 2020 862" />
        <path d="M-80 880 C405 940 640 915 860 678 S1175 630 1470 730 1805 880 2020 880" />
      </g>
      <path
        d="M-80 790 C330 865 565 890 810 718 S1150 555 1445 655 1780 805 2020 790"
        fill="none"
        stroke="var(--wake-wave)"
        stroke-width="3"
        opacity=".55"
      />
    </svg>
  {/if}
  <canvas class="light" bind:this={light}></canvas>
  <canvas class="motes" bind:this={motes}></canvas>
</div>

<style>
  .login-field { position: absolute; inset: 0; isolation: isolate; pointer-events: none; background: var(--system-wall); }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
  .light { transition: opacity 1000ms ease-in-out; }
  .wake-background { background-color: var(--wake-base); background-image: radial-gradient(ellipse 75% 55% at 58% 70%, var(--wake-glow), transparent 78%); }
  .wake-wave { position: absolute; inset: 0; width: 100%; height: 100%; }
  .wake-background .light { display: none; }
  .wake-background .motes { filter: var(--wake-particle-filter, none); opacity: .94; }
  .settled .light { opacity: 0; }
  .entering { animation: illuminate 580ms linear both; }
  .motes { mix-blend-mode: plus-lighter; transition: opacity 760ms ease-in-out; }
  .settled .motes { opacity: 0; }
  .wake-background[data-wake-theme="cobalt"] {
    --wake-base: #02091d;
    --wake-glow: rgba(25, 68, 164, .28);
    --wake-wave: rgba(164, 199, 255, .9);
    --wake-particle-filter: none;
  }
  .wake-background[data-wake-theme="aurora"] {
    --wake-base: #03151c;
    --wake-glow: rgba(15, 123, 123, .3);
    --wake-wave: rgba(142, 255, 225, .88);
    --wake-particle-filter: hue-rotate(95deg) saturate(1.15);
  }
  .wake-background[data-wake-theme="violet"] {
    --wake-base: #0b0820;
    --wake-glow: rgba(105, 61, 190, .32);
    --wake-wave: rgba(199, 176, 255, .9);
    --wake-particle-filter: hue-rotate(210deg) saturate(1.2);
  }
  .wake-background[data-wake-theme="ember"] {
    --wake-base: #160b0d;
    --wake-glow: rgba(154, 63, 49, .3);
    --wake-wave: rgba(255, 190, 133, .9);
    --wake-particle-filter: hue-rotate(300deg) saturate(1.25);
  }
  @keyframes illuminate { from { filter: brightness(.50); } to { filter: brightness(1); } }
</style>
