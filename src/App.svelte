<script lang="ts">
  import { fade } from "svelte/transition";
  import { onMount } from "svelte";
  import { IS_MOCK, set_cursor_hidden } from "./lib/api";
  import { paintSystemWall } from "./lib/graphics/systemLight";
  import { controllerState, initInputSystem } from "./lib/input.svelte";
  import { HOME_AMBIENT_URL, setAudioSuspended, setBgmTrack } from "./lib/sound";
  import { deck } from "./lib/state/deck.svelte";
  import { prompts } from "./lib/prompts.svelte";

  import SystemBackdrop from "./lib/components/boot/SystemBackdrop.svelte";
  import ExploreStory from "./lib/components/home/ExploreStory.svelte";
  import BootIntro from "./lib/components/boot/BootIntro.svelte";
  import LaunchStatus from "./lib/components/boot/LaunchStatus.svelte";
  import DrivePrompt from "./lib/components/drive/DrivePrompt.svelte";
  import LaunchTransition from "./lib/components/boot/LaunchTransition.svelte";
  import ProfileSelect from "./lib/components/boot/ProfileSelect.svelte";
  import RunningSuspend from "./lib/components/boot/RunningSuspend.svelte";
  import ControllerLink from "./lib/components/common/ControllerLink.svelte";
  import ActivityCards from "./lib/components/home/ActivityCards.svelte";
  import GameContextMenu from "./lib/components/home/GameContextMenu.svelte";
  import GameHeroPanel from "./lib/components/home/GameHeroPanel.svelte";
  import TileRow from "./lib/components/home/TileRow.svelte";
  import AmbientParticles from "./lib/components/layout/AmbientParticles.svelte";
  import HeroBackdrop from "./lib/components/layout/HeroBackdrop.svelte";
  import TopBar from "./lib/components/layout/TopBar.svelte";
  import MediaView from "./lib/components/media/MediaView.svelte";
  import AppsView from "./lib/components/apps/AppsView.svelte";
  import AppBoxes from "./lib/components/apps/AppBoxes.svelte";
  import PolkitDialog from "./lib/components/overlays/PolkitDialog.svelte";
  import ControlCenter from "./lib/components/overlays/ControlCenter.svelte";
  import GameLibraryModal from "./lib/components/overlays/GameLibraryModal.svelte";
  import PSStoreModal from "./lib/components/overlays/PSStoreModal.svelte";
  import SearchOverlay from "./lib/components/overlays/SearchOverlay.svelte";
  import GameStore from "./lib/components/overlays/GameStore.svelte";
  import StoreFront from "./lib/components/overlays/StoreFront.svelte";
  import CloudHub from "./lib/components/overlays/CloudHub.svelte";
  import MediaLibrary from "./lib/components/media/MediaLibrary.svelte";
  import ThemeScreen from "./lib/components/theme/ThemeScreen.svelte";
  import { focusManager } from "./lib/focus.svelte";
  import { themes } from "./lib/state/themes.svelte";
  import SettingsModal from "./lib/components/overlays/SettingsModal.svelte";
  import ToastStack from "./lib/components/overlays/ToastStack.svelte";
  import Statistics from "./lib/components/overlays/Statistics.svelte";
  import TrophiesModal from "./lib/components/overlays/TrophiesModal.svelte";

  let width = $state(window.innerWidth);
  let height = $state(window.innerHeight);
  const screenScale = $derived(Math.min(width / 1920, height / 1080) || 1);
  const isTransparentGameOverlay = $derived(
    !IS_MOCK && deck.inGameOverlayActive
  );
  const wall = document.createElement("canvas");
  const effects = $derived(deck.effectsMode);
  const textScale = $derived(Math.min(150, Math.max(100, deck.settings.textScale ?? 100)) / 100);
  $effect(() => prompts.set(deck.promptFamily, deck.confirmEast));
  // On the root, so layers outside the scaled screen (dialogs, toasts) follow too.
  $effect(() => document.documentElement.style.setProperty("--text-scale", String(textScale)));
  $effect(() => {
    const root = document.documentElement;
    if (deck.settings.highContrast) root.dataset.contrast = "high"; else delete root.dataset.contrast;
    root.toggleAttribute("data-lightweight", Boolean(deck.settings.lightweight));
  });
  const motionMs = $derived(effects === "full" ? 145 : effects === "reduced" ? 70 : 0);
  $effect(() => { if (deck.windowRevealed && effects !== "off") paintSystemWall(wall, width, height); });
  $effect(() => setAudioSuspended(!deck.windowRevealed || deck.sessionLocked || deck.suspendedForGame));
  $effect(() => {
    document.documentElement.classList.toggle("is-ingame-overlay", isTransparentGameOverlay);
  });
  $effect(() => {
    const hideCursor = deck.isControllerConnected;
    document.documentElement.classList.toggle("is-controller-connected", hideCursor);
    void set_cursor_hidden(hideCursor);
  });

  onMount(() => {
    const stopPreferences = deck.watchPreferences();
    let cleanupDeck: (() => void) | undefined;
    let cleanupInput: (() => void) | undefined;

    if (IS_MOCK) {
      deck.windowRevealed = true;
    }

    deck.init().then((fn) => {
      cleanupDeck = fn;
    });
    void themes.load();
    const stopResetChord = themes.watchResetChord();

    initInputSystem((btn) => {
      deck.handleControllerButton(btn);
    }).then((fn) => {
      cleanupInput = fn;
    });

    return () => {
      stopPreferences();
      stopResetChord();
      cleanupDeck?.();
      cleanupInput?.();
    };
  });

  // The active theme's look (tokens, fonts, stylesheet, sounds).
  $effect(() => {
    void themes.apply(themes.active);
  });
  const ambientUrl = $derived(themes.ambient ?? HOME_AMBIENT_URL);
  const homeScreen = $derived(themes.screenUrl("home"));
  const mediaScreen = $derived(themes.screenUrl("media"));
  const appsScreen = $derived(themes.screenUrl("apps"));

  $effect(() => {
    if (!controllerState.pressedButtons.ps || deck.stage !== "main") return;
    const timer = setTimeout(() => deck.goHome(), 550);
    return () => clearTimeout(timer);
  });

  let settledGameMusic: string | null = null;

  // 1:1 PS5 Background Music Director
  $effect(() => {
    const stage = deck.stage;
    const tab = deck.activeTab;
    const overlay = deck.overlay;
    const launching = Boolean(deck.launchingGameId);
    const suspended = deck.suspendedForGame;
    const homeMusic = deck.settings.homeMusic !== false;
    const externalPlaying = Boolean(deck.nowPlaying?.playing);
    const introPhase = deck.homeIntroPhase;
    const ribbon = deck.activeRibbonItem;
    const gameMusic = ribbon.kind === "game" ? (ribbon.game.art.music ?? null) : null;

    if (
      !deck.windowRevealed ||
      stage === "boot" ||
      launching ||
      suspended ||
      Boolean(deck.runningGameId) ||
      !homeMusic ||
      (tab === "media" && externalPlaying)
    ) {
      settledGameMusic = null;
      setBgmTrack(null, { forceSilence: true, ducked: Boolean(overlay) });
      return;
    }

    const ducked = overlay !== null;

    if (stage === "profile") {
      settledGameMusic = null;
      setBgmTrack(ambientUrl, {
        isGameTheme: false,
        ducked: false,
        forceSilence: false,
      });
      return;
    }

    if (
      tab === "media" ||
      introPhase === "pre" ||
      introPhase === "sweep" ||
      !gameMusic
    ) {
      settledGameMusic = null;
      setBgmTrack(ambientUrl, {
        isGameTheme: false,
        ducked,
        forceSilence: false,
      });
      return;
    }

    if (settledGameMusic === gameMusic) {
      setBgmTrack(gameMusic, {
        isGameTheme: true,
        ducked,
        forceSilence: false,
      });
      return;
    }

    setBgmTrack(ambientUrl, {
      isGameTheme: false,
      ducked,
      forceSilence: false,
    });

    const timer = setTimeout(() => {
      settledGameMusic = gameMusic;
      setBgmTrack(gameMusic, {
        isGameTheme: true,
        ducked: deck.overlay !== null,
        forceSilence: false,
      });
    }, 420);

    return () => clearTimeout(timer);
  });
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />
<div
  class="console-screen"
  data-effects={effects}
  data-shell-hidden={!deck.windowRevealed}
  inert={deck.sessionLocked}
  class:is-ingame-overlay={isTransparentGameOverlay}
  style="--screen-scale: {screenScale}"
>
{#if deck.windowRevealed && !deck.suspendedForGame && !isTransparentGameOverlay && (deck.stage !== "main" || deck.homeIntroPhase === "pre")}
  <SystemBackdrop {effects} />
{/if}
{#if deck.suspendedForGame}
  <RunningSuspend />
{:else if deck.stage === "boot"}
  <BootIntro />
{:else}
  {#if deck.stage === "main"}
    <div
      class="deck-shell"
      class:entering={deck.homeIntroPhase === "pre"}
      class:is-ingame-overlay={isTransparentGameOverlay}
    >
      {#if deck.windowRevealed && !isTransparentGameOverlay}
        <HeroBackdrop />
        {#if effects === "full" && !deck.sessionLocked && deck.homeIntroPhase === "ready" && deck.overlay === null}
          <div class="home-atmosphere" aria-hidden="true"><AmbientParticles count={16} intensity={0.16} /></div>
        {/if}
      {/if}

      <div class="foreground-stage" class:behind-controls={deck.overlay === "control-center"} class:is-dimmed={deck.overlay !== null && deck.overlay !== "control-center"}
        inert={deck.overlay !== null || deck.shownBoxes.length > 0 || deck.homeIntroPhase === "pre" || deck.homeIntroPhase === "sweep"}>
        <TopBar />

        {#key deck.activeTab}
          <div
            class="tab-slide-stage"
            class:is-animated={deck.tabAnimTick > 0}
            style="--tab-slide-from: {deck.tabSlideDir * 48}px"
          >
            {#if deck.activeTab === "games" && homeScreen}
              <ThemeScreen screen="home" zone="home-tiles" url={homeScreen} />
            {:else if deck.activeTab === "apps" && appsScreen}
              <ThemeScreen screen="apps" zone="apps" url={appsScreen} />
            {:else if deck.activeTab === "media" && mediaScreen}
              <ThemeScreen screen="media" zone="media-tiles" url={mediaScreen} />
            {:else if deck.activeTab === "games"}
              <main
                class="games-scroll-stage"
                class:is-hub-scrolled={deck.hubScrolled}
                class:is-hub-deep={deck.hubScrolled && focusManager.focusedId?.startsWith("activity-plugin-")}
              >
                <div class="first-fold">
                  <TileRow />
                  <GameHeroPanel />
                </div>
                <ActivityCards />
              </main>
            {:else if deck.activeTab === "apps"}
              <AppsView />
            {:else}
              <MediaView />
            {/if}
          </div>
        {/key}
      </div>

      {#each deck.overlayStack as kind (kind)}
        <div class="overlay-layer" class:covered={kind !== deck.overlay && deck.overlayStack.includes(kind)} inert={kind !== deck.overlay} transition:fade={{ duration: motionMs }}>
          {#if kind === "game-menu"}
            <GameContextMenu />
          {:else if kind === "control-center"}
            <ControlCenter />
          {:else if kind === "search"}
            <SearchOverlay />
          {:else if kind === "settings"}
            <SettingsModal />
          {:else if kind === "game-library"}
            <GameLibraryModal />
          {:else if kind === "explore-story"}
            <ExploreStory />
          {:else if kind === "statistics"}
            <Statistics />
          {:else if kind === "trophies"}
            <TrophiesModal />
          {:else if kind === "ps-store"}
            <GameStore />
          {:else if kind === "ps-plus"}
            <StoreFront kind="ps-plus" />
          {:else if kind === "cloud"}
            <CloudHub />
          {:else if kind === "media-library"}
            <MediaLibrary />
          {:else if kind === "game-info"}
            <PSStoreModal />
          {/if}
        </div>
      {/each}

      {#if deck.shownBoxes.length > 0}
        <AppBoxes />
      {/if}

      <ToastStack />

      {#if deck.launchingGameId}
        <LaunchTransition />
        <LaunchStatus />
      {/if}

      {#if deck.drivePrompt}
        <DrivePrompt />
      {/if}
    </div>
  {/if}

  {#if deck.stage === "profile" || deck.profileDissolving}
    <ProfileSelect />
  {/if}
{/if}

  {#if deck.stage === "main" && (deck.homeIntroPhase === "pre" || deck.homeIntroPhase === "sweep")}
    <div
      class="home-intro-blackout"
      class:revealing={deck.homeIntroPhase === "sweep"}
      aria-hidden="true"
    ></div>
  {/if}

<!-- Password prompts can come at any stage, so they sit above everything. -->
{#if deck.polkitRequests.length > 0}
  <PolkitDialog />
{/if}

{#if !deck.suspendedForGame && !deck.launchingGameId && deck.windowRevealed && deck.showControllerNotice && deck.isControllerConnected}
  <div class="connection-notice" class:is-left={deck.overlay === "control-center"}>
    <ControllerLink toast />
  </div>
{/if}
</div>

<style>
  .console-screen {
    position: absolute; top: 0; left: 0;
    width: calc(100% / var(--screen-scale)); height: calc(100% / var(--screen-scale));
    transform-origin: top left; transform: scale(var(--screen-scale)); overflow: hidden;
    isolation: isolate; background: #14141d;
  }
  .console-screen.is-ingame-overlay,
  .deck-shell.is-ingame-overlay {
    background: transparent;
  }
  .home-intro-blackout {
    position: absolute;
    inset: 0;
    z-index: 81;
    background: #000;
    pointer-events: none;
    animation: intro-black-in 300ms ease-in both;
  }
  .home-intro-blackout.revealing {
    animation: intro-black-out 780ms var(--ease-ps-expo) both;
  }
  .deck-shell.entering { background: transparent; }
  .deck-shell.entering :global(.hero-backdrop) { visibility: hidden; }

  .home-atmosphere { position: absolute; inset: 0; pointer-events: none; overflow: hidden; }
  .home-atmosphere::before {
    content: ""; position: absolute; inset: -12%;
    background: radial-gradient(ellipse at 72% 32%, #8dcaff27, transparent 55%);
    animation: drift 18s ease-in-out infinite alternate;
  }
  @keyframes drift { to { transform: translate3d(-6%, 8%, 0); } }
  .console-screen[data-shell-hidden="true"] :global(*) { animation-play-state: paused !important; }
  .console-screen[data-effects="reduced"] :global(*) { animation-duration: 80ms !important; animation-iteration-count: 1 !important; transition-duration: 80ms !important; }
  .console-screen[data-effects="off"] :global(*) { animation-duration: 1ms !important; animation-delay: 0ms !important; animation-iteration-count: 1 !important; transition-duration: 0ms !important; }
  .overlay-layer { position: absolute; inset: 0; z-index: 60; }
  .overlay-layer.covered { display: none; }
  .overlay-layer[inert] { pointer-events: none; }
  .connection-notice {
    position: fixed;
    z-index: 96;
    top: 30px; right: 36px;
    display: flex; align-items: center;
    animation: notify-in 260ms var(--ease-ps-expo);
    border-radius: 14px;
    background: rgba(22, 25, 33, 0.94);
    border: 1px solid rgb(var(--fg-rgb) / 0.16);
    backdrop-filter: blur(24px);
    box-shadow: 0 18px 44px rgb(var(--shade-rgb) / 0.72);
    pointer-events: none;
  }
  .connection-notice.is-left {
    right: auto;
    left: 48px;
  }

  @keyframes notify-in { from { opacity: 0; transform: translateX(35px); } }

  .deck-shell {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
  }

  .foreground-stage {
    position: relative;
    z-index: 10;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    transition:
      transform 480ms var(--ease-ps-expo),
      opacity 380ms ease;
    will-change: transform, opacity;
  }

  .foreground-stage.behind-controls { opacity: 0; pointer-events: none; }

  .foreground-stage.is-dimmed {
    transform: scale3d(0.986, 0.986, 1);
    opacity: 0.34;
    pointer-events: none;
  }

  .tab-slide-stage {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .tab-slide-stage.is-animated {
    animation: tabCrossSlide 460ms var(--ease-ps-expo);
    will-change: transform, opacity;
  }

  .games-scroll-stage {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    transform: translate3d(0, 0, 0);
    transition: transform 680ms var(--ease-ps-expo);
    will-change: transform;
  }

  /* Responsive vertical Game Hub dive into Activity Cards */
  .games-scroll-stage.is-hub-scrolled {
    transform: translate3d(0, -340px, 0);
  }

  /* Plugin widgets sit in a row under the activity cards (ActivityCards). */
  .games-scroll-stage.is-hub-deep {
    transform: translate3d(0, -600px, 0);
  }

  /* Keep activities one fold below Home at every display height. */
  .first-fold {
    position: relative;
    flex: 0 0 100%;
    display: flex;
    flex-direction: column;
  }

  @keyframes tabCrossSlide {
    from {
      opacity: 0;
      transform: translate3d(var(--tab-slide-from, 48px), 0, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }
  @keyframes intro-black-in {
    from { opacity: 0; }
    to { opacity: 1; }
  }
  @keyframes intro-black-out {
    from { opacity: 1; }
    to { opacity: 0; }
  }
  .console-screen:not([data-effects="full"]) .home-intro-blackout { display: none; }
</style>
