<script lang="ts">
  import { onMount } from "svelte";
  import { startBootWave } from "../../graphics/bootWave";
  import { PS_LOGO, PS_LOGO_HEIGHT, PS_LOGO_WIDTH } from "../../graphics/psLogo";

  // PS3-style startup, as if the PS5 did it: the wave of light flows in, the company
  // name appears, then the PlayStation logo, which shrinks onto the PS button of the
  // wake screen underneath as this layer dissolves (see BootIntro).
  let canvas: HTMLCanvasElement;
  onMount(() => startBootWave(canvas));
</script>

<div class="wave-intro">
  <div class="backdrop"></div>
  <canvas bind:this={canvas}></canvas>
  <div class="vignette"></div>

  <!-- Centred on the wake screen's PS button so the logo lands on it. -->
  <div class="mark-point">
    <span class="company">SONY INTERACTIVE ENTERTAINMENT</span>
    <svg class="ps-logo" viewBox="0 0 {PS_LOGO_WIDTH} {PS_LOGO_HEIGHT}" width="150" height="116">
      <path d={PS_LOGO} fill="#ffffff" />
    </svg>
  </div>
</div>

<style>
  .wave-intro {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: #000000;
  }

  .backdrop {
    position: absolute;
    inset: 0;
    background: radial-gradient(ellipse 130% 95% at 50% 64%, #0a1a40 0%, #071232 22%, #040a1d 45%, #02050e 70%, #000000 100%);
    opacity: 0;
    animation: fade-in 2200ms ease-out 100ms forwards;
  }

  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .vignette {
    position: absolute;
    inset: 0;
    background: radial-gradient(ellipse 85% 80% at 50% 50%, transparent 55%, rgba(0, 0, 0, 0.75) 100%);
  }

  .mark-point {
    position: absolute;
    top: 52.2%;
    left: 49.9%;
    width: 0;
    height: 0;
  }

  .company,
  .ps-logo {
    position: absolute;
    left: 0;
    top: 0;
    translate: -50% -50%;
    opacity: 0;
  }

  .company {
    white-space: nowrap;
    font-size: 34px;
    font-weight: 300;
    letter-spacing: 0.36em;
    padding-left: 0.36em;
    color: transparent;
    background: linear-gradient(100deg, #e4ebfa 0%, #e4ebfa 42%, #ffffff 50%, #e4ebfa 58%, #e4ebfa 100%);
    background-size: 320% 100%;
    background-position: 100% 0;
    -webkit-background-clip: text;
    background-clip: text;
    filter: drop-shadow(0 0 16px rgba(120, 170, 255, 0.35));
    animation:
      company 2500ms cubic-bezier(0.22, 1, 0.36, 1) 800ms forwards,
      shine 1700ms ease-in-out 1100ms forwards;
  }

  .ps-logo {
    filter: drop-shadow(0 0 22px rgba(140, 190, 255, 0.55)) drop-shadow(0 0 60px rgba(60, 120, 255, 0.35));
    animation: ps-logo 2300ms cubic-bezier(0.22, 1, 0.36, 1) 3200ms forwards;
  }

  @keyframes fade-in {
    to { opacity: 1; }
  }

  @keyframes company {
    0% { opacity: 0; letter-spacing: 0.62em; padding-left: 0.62em; filter: blur(6px) drop-shadow(0 0 16px rgba(120, 170, 255, 0.35)); }
    36% { opacity: 1; letter-spacing: 0.38em; padding-left: 0.38em; filter: blur(0) drop-shadow(0 0 16px rgba(120, 170, 255, 0.35)); }
    76% { opacity: 1; }
    100% { opacity: 0; letter-spacing: 0.32em; padding-left: 0.32em; filter: blur(2px) drop-shadow(0 0 16px rgba(120, 170, 255, 0)); }
  }

  @keyframes shine {
    from { background-position: 100% 0; }
    to { background-position: 0% 0; }
  }

  /* Fade in sharp (growing slightly, never scaled above full size so it isn't
     upsampled), hold, then shrink to the size of the PS button's glyph (46px) and fade
     as the wave screen dissolves into the wake screen. */
  @keyframes ps-logo {
    0% { opacity: 0; scale: 0.94; }
    30% { opacity: 1; scale: 1; }
    66% { opacity: 1; scale: 1; }
    100% { opacity: 0.2; scale: 0.307; }
  }
</style>
