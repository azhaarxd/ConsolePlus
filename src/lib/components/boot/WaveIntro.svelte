<script lang="ts">
  import BrandMark from "../common/BrandMark.svelte";

  // The intro's foreground: the wordmark appears, then the Console+ mark, which shrinks onto the
  // mark in the wake screen's button as this layer dissolves (see BootIntro). The wave of light
  // behind it is SystemBackdrop, which stays on screen through the wake and profile screens.
</script>

<div class="wave-intro">
  <!-- Centred on the wake screen's button so the mark lands on it. -->
  <div class="mark-point">
    <span class="company">CONSOLE+</span>
    <span class="brand-logo"><BrandMark size={150} /></span>
  </div>
</div>

<style>
  .wave-intro {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }

  .mark-point {
    position: absolute;
    top: 52.2%;
    left: 49.9%;
    width: 0;
    height: 0;
  }

  .company,
  .brand-logo {
    position: absolute;
    left: 0;
    top: 0;
    translate: -50% -50%;
    opacity: 0;
  }

  .company {
    white-space: nowrap;
    font-size: 44px;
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

  .brand-logo {
    display: block;
    width: 150px;
    height: 150px;
    color: var(--fg);
    filter: drop-shadow(0 0 22px rgba(140, 190, 255, 0.55)) drop-shadow(0 0 60px rgba(60, 120, 255, 0.35));
    animation: brand-logo 2300ms cubic-bezier(0.22, 1, 0.36, 1) 3200ms forwards;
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
     upsampled), hold, then shrink to the size of the wake button's mark (46px) and fade
     as the intro dissolves into the wake screen. */
  @keyframes brand-logo {
    0% { opacity: 0; scale: 0.94; }
    30% { opacity: 1; scale: 1; }
    66% { opacity: 1; scale: 1; }
    100% { opacity: 0.2; scale: 0.307; }
  }
</style>
