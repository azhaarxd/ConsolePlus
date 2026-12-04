<script lang="ts">
  import { onMount } from "svelte";
  import { deck } from "../../state/deck.svelte";
  import { prompts } from "../../prompts.svelte";
  import { playBootChime, playSelect, unlockAudio } from "../../sound";
  import BrandMark from "../common/BrandMark.svelte";
  import WaveIntro from "./WaveIntro.svelte";

  // With full effects, launch plays the wave intro, which dissolves into the wake
  // screen at INTRO_HANDOFF_MS. With reduced effects it is a single fade from black.
  const INTRO_HANDOFF_MS = 5000;
  const INTRO_DISSOLVE_MS = 900;

  let leaving = $state(false);
  let introDissolving = $state(false);
  let introDone = $state(false);
  let canAdvance = false;
  let chimed = false;

  let wakeTimer: ReturnType<typeof setTimeout> | undefined;
  let guardTimer: ReturnType<typeof setTimeout> | undefined;
  let introTimer: ReturnType<typeof setTimeout> | undefined;
  let introEndTimer: ReturnType<typeof setTimeout> | undefined;

  function wake() {
    if (!canAdvance || leaving) return;
    leaving = true;
    unlockAudio();
    playSelect();
    // The prompt fades first. The light field holds before the welcome heading arrives.
    wakeTimer = setTimeout(() => deck.completeBoot(), deck.effectsMode === "full" ? 1140 : 100);
  }

  $effect(() => {
    if (deck.windowRevealed && !chimed) {
      chimed = true;
      playBootChime();
      if (deck.effectsMode !== "full") {
        canAdvance = true;
        return;
      }
      guardTimer = setTimeout(() => {
        canAdvance = true;
      }, 520);
      introTimer = setTimeout(() => {
        introDissolving = true;
        introEndTimer = setTimeout(() => {
          introDone = true;
        }, INTRO_DISSOLVE_MS);
      }, INTRO_HANDOFF_MS);
    }
  });

  onMount(() => {
    const advance = (event: Event) => {
      event.preventDefault();
      wake();
    };
    window.addEventListener("consoleplus:boot-advance", advance);
    return () => {
      clearTimeout(wakeTimer);
      clearTimeout(guardTimer);
      clearTimeout(introTimer);
      clearTimeout(introEndTimer);
      window.removeEventListener("consoleplus:boot-advance", advance);
    };
  });
</script>

<button
  class="wake-screen"
  class:leaving
  onclick={wake}
  aria-label="Press the {prompts.guideName} on your controller"
>
  {#if deck.windowRevealed}
    <!-- Launch: the wave intro, or with reduced effects a fade up from black -->
    {#if deck.effectsMode === "full" && !introDone}
      <div class="intro-stage" class:is-dissolving={introDissolving} aria-hidden="true">
        <WaveIntro />
      </div>
    {:else if deck.effectsMode === "reduced"}
      <div class="power-on-fade" aria-hidden="true"></div>
    {/if}

    <!-- Wake medallion and prompt -->
    <!-- Hidden while the intro plays over the shared backdrop; fades in as the intro dissolves. -->
    <div class="wake-prompt-stage" class:is-waiting={deck.effectsMode === "full" && !introDissolving && !introDone}>
      <span class="wake-copy">Press the {prompts.guideName} on your controller.</span>
      <span class="signal" aria-hidden="true">
        <span class="halo"></span>
        <span class="ripple first"></span>
        <span class="ripple second"></span>
        <span class="medallion">
          <BrandMark size={46} />
        </span>
      </span>
    </div>
  {:else}
    <div class="pre-reveal-blackout" aria-hidden="true"></div>
  {/if}
</button>

<style>
  .wake-screen {
    position: absolute;
    inset: 0;
    z-index: 4;
    width: 100%;
    height: 100%;
    cursor: pointer;
    transition: opacity 280ms ease-in;
  }

  .wake-screen.leaving {
    opacity: 0;
    pointer-events: none;
  }

  .pre-reveal-blackout {
    position: absolute;
    inset: 0;
    background: #000000;
  }

  /* -------------------------------------------------------------------------
     Power on
     ------------------------------------------------------------------------- */
  .power-on-fade {
    position: absolute;
    inset: 0;
    z-index: 6;
    background: #000000;
    pointer-events: none;
    animation: powerOn 900ms ease-out forwards;
  }

  @keyframes powerOn {
    from { opacity: 1; }
    to { opacity: 0; }
  }

  .intro-stage {
    position: absolute;
    inset: 0;
    z-index: 6;
    pointer-events: none;
    transition: opacity 900ms cubic-bezier(0.4, 0, 0.2, 1);
  }

  .intro-stage.is-dissolving {
    opacity: 0;
  }

  /* -------------------------------------------------------------------------
     Wake Medallion & Prompt
     ------------------------------------------------------------------------- */
  .wake-prompt-stage {
    position: absolute;
    inset: 0;
    pointer-events: none;
    transition: opacity 900ms cubic-bezier(0.4, 0, 0.2, 1);
  }

  .wake-prompt-stage.is-waiting {
    opacity: 0;
  }

  .wake-copy {
    position: absolute;
    top: 21.63%;
    left: 0;
    width: 100%;
    text-align: center;
    font-size: calc(30px * var(--text-scale, 1));
    font-weight: 300;
    letter-spacing: 0.01em;
    color: #eeeef1;
    text-shadow: 0 2px 18px rgb(var(--shade-rgb) / 0.55);
  }

  .signal {
    --period: 5.6s;
    position: absolute;
    top: 52.2%;
    left: 49.9%;
    width: 0;
    height: 0;
    color: #171719;
  }

  .medallion,
  .ripple,
  .halo {
    position: absolute;
    left: 0;
    top: 0;
    translate: -50% -50%;
    border-radius: 50%;
  }

  .medallion {
    width: 85px;
    height: 85px;
    display: grid;
    place-items: center;
    background: #fdfdfd;
    box-shadow:
      0 0 26px rgb(var(--fg-rgb) / 0.45),
      0 0 60px rgba(130, 195, 255, 0.24);
    animation: face var(--period) linear infinite;
  }

  .halo {
    width: 268px;
    height: 268px;
    background: radial-gradient(
      circle,
      #f4e5e3d4 0%,
      #f2dcdb7d 25%,
      #dec4c34a 37%,
      #cfb7be11 53%,
      transparent 70%
    );
    animation: bloom var(--period) linear infinite;
  }

  .ripple {
    width: 192px;
    height: 192px;
    border: solid #fffcfb;
  }

  .first {
    animation: outer var(--period) linear infinite;
  }

  .second {
    animation: inner var(--period) linear infinite;
  }

  /* -------------------------------------------------------------------------
     Keyframes
     ------------------------------------------------------------------------- */
  @keyframes face {
    0%, 23.4%, 62%, 100% { opacity: 1; color: #171719; }
    26%, 27.2% { opacity: .37; color: #18181c; }
    29% { opacity: .77; }
    30.5% { opacity: 1; color: #3c393e; }
    33.5% { color: #817c82; }
    36.5%, 38% { color: #d7d0d3; }
    42% { color: #625d62; }
    48% { color: #252329; }
  }

  @keyframes outer {
    0%, 27.2%, 100% { scale: .63; opacity: 0; border-width: 16px; }
    28.8% { scale: .79; opacity: 1; border-width: 12px; }
    31.4% { scale: .89; opacity: 1; border-width: 7px; }
    35.5% { scale: .96; opacity: 1; border-width: 3px; }
    37.9% { scale: .985; opacity: .65; border-width: 2px; }
    40%, 44% { scale: 1; opacity: 0; border-width: 1px; }
  }

  @keyframes inner {
    0%, 30.7%, 100% { scale: .43; opacity: 0; border-width: 8px; }
    32.5% { scale: .57; opacity: .9; border-width: 6px; }
    35.5% { scale: .72; opacity: .94; border-width: 4.5px; }
    40% { scale: .84; opacity: .85; border-width: 3px; }
    45.5% { scale: .94; opacity: .78; border-width: 2.5px; box-shadow: 0 0 9px #efd8da99, inset 0 0 8px #efd8da60; }
    50% { scale: 1; opacity: .62; border-width: 1.8px; }
    60%, 64% { scale: 1.07; opacity: 0; border-width: 1px; }
  }

  @keyframes bloom {
    0%, 28%, 62%, 100% { opacity: 0; }
    32% { opacity: .29; }
    36.5%, 38% { opacity: 1; }
    42% { opacity: .60; }
    47% { opacity: .32; }
    55% { opacity: .12; }
  }

  :global(.console-screen:not([data-effects="full"])) .halo,
  :global(.console-screen:not([data-effects="full"])) .ripple { display: none; }
  :global(.console-screen:not([data-effects="full"])) .medallion { animation: none; }
</style>
