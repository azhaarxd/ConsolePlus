<script lang="ts">
  // The one background behind the intro, the wake screen ("Press the PS button") and profile
  // selection. It stays mounted across all three, so nothing cuts when the intro dissolves:
  //   intro   – the gradient and ribbons fade up from black under the Console+ mark
  //   wake    – the same ribbons keep flowing behind the prompt
  //   profile – the ribbons dim while the overhead light and its motes fade in
  //   settled – everything fades into the Home wall as Home arrives
  import { untrack } from "svelte";
  import { startWave, type WaveHandle } from "../../graphics/bootWave";
  import { startField } from "../../graphics/startupField";
  import { wakePalette } from "../../graphics/wakePalettes";
  import { deck } from "../../state/deck.svelte";
  import { themes } from "../../state/themes.svelte";

  let { effects }: { effects: "full" | "reduced" | "off" } = $props();

  let wave = $state<HTMLCanvasElement>();
  let light = $state<HTMLCanvasElement>();
  let motes = $state<HTMLCanvasElement>();
  let handle: WaveHandle | undefined;

  // Only a fresh start with full effects plays the reveal; otherwise the backdrop is shown at once.
  const reveal = untrack(() => deck.stage === "boot" && effects === "full");
  // A theme can set these colours; otherwise Settings > Wake Screen Colours does.
  const palette = $derived(themes.backdrop ?? wakePalette(deck.settings.wakeTheme));
  const phase = $derived(deck.stage === "boot" ? "wake" : deck.stage === "main" ? "settled" : "profile");
  const paused = $derived(!deck.windowRevealed || deck.sessionLocked);

  $effect(() => {
    if (paused || !wave) return;
    const still = effects !== "full";
    handle = startWave(wave, { palette: untrack(() => palette), still, reveal });
    return () => {
      handle?.stop();
      handle = undefined;
    };
  });

  $effect(() => {
    handle?.setPalette(palette);
  });

  $effect(() => {
    if (paused || phase === "wake" || effects === "off" || !light || !motes) return;
    return startField(light, motes, effects !== "full");
  });
</script>

<div
  class="system-backdrop"
  class:reveal
  data-phase={phase}
  style="--sb-0: {palette.base[0]}; --sb-1: {palette.base[1]}; --sb-2: {palette.base[2]}; --sb-3: {palette.base[3]}; --sb-particles: {palette.particleFilter}"
  aria-hidden="true"
>
  <div class="blackout"></div>
  <div class="base"></div>
  <canvas class="wave" bind:this={wave}></canvas>
  <canvas class="light" bind:this={light}></canvas>
  <canvas class="motes" bind:this={motes}></canvas>
  <div class="vignette"></div>
</div>

<style>
  .system-backdrop {
    position: absolute;
    inset: 0;
    isolation: isolate;
    overflow: hidden;
    pointer-events: none;
    /* What remains once the startup layers fade: the Home wall. */
    background: var(--system-wall);
  }

  .blackout,
  .base,
  .vignette,
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .blackout {
    background: #000000;
    transition: opacity 760ms ease-in-out;
  }

  .base {
    background: radial-gradient(
      ellipse 130% 95% at 50% 64%,
      var(--sb-0) 0%,
      var(--sb-1) 22%,
      var(--sb-2) 45%,
      var(--sb-3) 70%,
      #000000 100%
    );
    transition: opacity 760ms ease-in-out, background 600ms ease;
  }

  .reveal .base {
    animation: base-up 2200ms ease-out 100ms backwards;
  }

  .wave {
    transition: opacity 1200ms ease-in-out;
  }

  .light,
  .motes {
    opacity: 0;
    transition: opacity 1000ms ease-in-out;
  }

  .motes {
    mix-blend-mode: plus-lighter;
    filter: var(--sb-particles, none);
  }

  .vignette {
    background: radial-gradient(ellipse 85% 80% at 50% 50%, transparent 55%, rgb(var(--shade-rgb) / 0.75) 100%);
    transition: opacity 760ms ease-in-out;
  }

  /* Profile selection: the overhead light takes over from the ribbons. */
  [data-phase="profile"] .wave {
    opacity: 0.32;
  }

  [data-phase="profile"] .light,
  [data-phase="profile"] .motes {
    opacity: 1;
  }

  /* Home is arriving: hand over to the Home wall. */
  [data-phase="settled"] :is(.blackout, .base, .wave, .light, .motes, .vignette) {
    opacity: 0;
  }

  @keyframes base-up {
    from { opacity: 0; }
    to { opacity: 1; }
  }
</style>
