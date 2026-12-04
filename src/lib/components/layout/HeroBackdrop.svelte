<script lang="ts">
  import { untrack } from "svelte";
  import { exploreStories } from "../../explore";
  import { art_palette, type ArtPalette } from "../../api";
  import { deck, type WelcomeWallpaper } from "../../state/deck.svelte";
  import { themes } from "../../state/themes.svelte";

  let slotA = $state<string>("");
  let slotB = $state<string>("");
  let activeSlot = $state<0 | 1>(0);

  const preloadedUrls = new Set<string>();

  function preloadImage(url?: string) {
    if (!url || preloadedUrls.has(url)) return;
    preloadedUrls.add(url);
    const img = new Image();
    img.src = url;
    img.decode?.().catch(() => {});
  }

  function hashHue(title: string): number {
    let h = 0;
    for (let i = 0; i < title.length; i++) {
      h = (h * 31 + title.charCodeAt(i)) % 360;
    }
    return h;
  }

  const ribbonItem = $derived(deck.activeRibbonItem);

  // Colours from the focused game's art (art.rs), kept per image; --game-accent follows them.
  const palettes = new Map<string, ArtPalette | null>();
  let palette = $state<ArtPalette | null>(null);
  const paletteSource = $derived(
    deck.activeTab === "games" && ribbonItem.kind === "game"
      ? (ribbonItem.game.art.hero ?? ribbonItem.game.art.grid ?? null)
      : null
  );
  $effect(() => {
    const url = paletteSource;
    if (!url) {
      palette = null;
      return;
    }
    if (palettes.has(url)) {
      palette = palettes.get(url) ?? null;
      return;
    }
    let current = true;
    // Wait for scrubbing to settle before decoding art.
    const timer = setTimeout(() => {
      void art_palette(url).then((found) => {
        palettes.set(url, found);
        if (current) palette = found;
      }).catch(() => palettes.set(url, null));
    }, 140);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });
  $effect(() => {
    const root = document.documentElement.style;
    if (palette) root.setProperty("--game-accent", palette.accent);
    else root.removeProperty("--game-accent");
  });

  /** A theme's wallpaper for the screen shown, where there's no game art. */
  const wallpaper = $derived.by(() => {
    if (deck.activeTab === "games" && ribbonItem.kind !== "welcome" && ribbonItem.kind !== "library") return null;
    return themes.wallpaper(deck.activeTab === "games" ? "home" : deck.activeTab);
  });

  const targetHero = $derived.by(() => {
    if (deck.activeTab === "apps") return "";
    if (deck.activeTab === "media") {
      return deck.focusedMediaApp?.icon ?? "";
    }
    if (ribbonItem.kind === "explore") return exploreStories[deck.exploreStory].background;
    if (ribbonItem.kind === "service") return ribbonItem.id === "ps-plus" ? "/console/plus-november.webp" : "";
    if (ribbonItem.kind === "game") {
      return ribbonItem.game.art.hero ?? ribbonItem.game.art.grid ?? "";
    }
    return "";
  });

  const WALLPAPER_THEMES: Record<WelcomeWallpaper, string> = {
    cobalt:
      "radial-gradient(ellipse 84% 64% at 76% 24%, rgba(0, 112, 209, 0.56) 0%, rgba(0, 55, 145, 0.34) 44%, #0b0d12 86%)",
    golden:
      "radial-gradient(ellipse 80% 60% at 74% 26%, rgba(234, 162, 42, 0.42) 0%, rgba(16, 52, 118, 0.36) 48%, #0b0d12 86%)",
    nebula:
      "radial-gradient(ellipse 82% 62% at 72% 28%, rgba(88, 101, 242, 0.46) 0%, rgba(0, 112, 209, 0.28) 46%, #0b0d12 86%)",
    shapes:
      "radial-gradient(ellipse 78% 62% at 78% 22%, rgba(0, 168, 255, 0.42) 0%, rgba(28, 34, 52, 0.45) 50%, #0b0d12 88%)",
    obsidian:
      "radial-gradient(ellipse 76% 58% at 74% 26%, rgba(62, 70, 86, 0.36) 0%, rgba(22, 25, 34, 0.45) 48%, #090b0f 88%)",
  };

  const atmosphericBg = $derived.by(() => {
    if (deck.activeTab === "apps") {
      return "radial-gradient(ellipse 80% 62% at 72% 24%, rgba(54, 66, 92, 0.42) 0%, rgba(20, 24, 34, 0.5) 50%, #0a0c11 88%)";
    }
    if (deck.activeTab === "games") {
      if (ribbonItem.kind === "store") {
        return "radial-gradient(ellipse 86% 68% at 76% 26%, rgba(0, 112, 209, 0.68) 0%, rgba(0, 55, 145, 0.46) 44%, #080b14 88%)";
      }
      if (ribbonItem.kind === "welcome") {
        return WALLPAPER_THEMES[deck.welcomeWallpaper];
      }
      if (ribbonItem.kind === "library") {
        return "radial-gradient(ellipse 80% 60% at 74% 28%, rgba(36, 78, 148, 0.44) 0%, rgba(18, 24, 38, 0.48) 50%, #0a0c11 88%)";
      }
    }
    if (palette && deck.activeTab === "games") {
      return `radial-gradient(ellipse 52% 44% at 80% 30%, ${palette.accent}38 0%, transparent 72%), radial-gradient(ellipse at 74% 40%, ${palette.base}d9 0%, ${palette.deep}b3 50%, #0b0d12 86%)`;
    }
    const hue = hashHue(
      deck.activeTab === "media"
        ? (deck.focusedMediaApp?.name ?? "Media")
        : (deck.focusedGame?.title ?? "Console+")
    );
    return `radial-gradient(ellipse at 74% 40%, hsla(${hue}, 62%, 22%, 0.66) 0%, hsla(${(hue + 34) % 360}, 48%, 9%, 0.48) 50%, #0b0d12 86%)`;
  });

  const parallaxX = $derived.by(() => {
    if (deck.activeTab === "media") {
      const idx = deck.mediaApps.findIndex((m) => m.id === deck.focusedMediaId);
      return Math.min(36, Math.max(0, idx) * 4) * -1;
    }
    const idx = deck.ribbonItems.findIndex((r) => r.id === deck.focusedRibbonId);
    return Math.min(36, Math.max(0, idx) * 4) * -1;
  });

  const stageTransform = $derived.by(() => {
    if (deck.activeTab === "games" && ribbonItem.kind === "explore") return "none";
    if (deck.homeIntroPhase === "pre" || deck.homeIntroPhase === "sweep") {
      return `translate3d(${parallaxX}px, 0, 0) scale3d(1.07, 1.07, 1)`;
    }
    if (deck.hubScrolled) {
      return `translate3d(${parallaxX}px, -44px, 0) scale3d(1.04, 1.04, 1)`;
    }
    return `translate3d(${parallaxX}px, 0, 0) scale3d(1.015, 1.015, 1)`;
  });

  $effect(() => {
    const url = targetHero;
    const fallback = ribbonItem.kind === "game" ? ribbonItem.game.art.grid : undefined;
    let current = true;
    const show = (decoded: string) => {
      if (!current) return;
      const previous = untrack(() => activeSlot);
      if (previous === 0) { slotB = decoded; activeSlot = 1; }
      else { slotA = decoded; activeSlot = 0; }
    };
    async function decode() {
      if (!url) { show(""); return; }
      // A slow or missing cover must never replace the image of a more recently focused game.
      for (const src of new Set([url, fallback])) {
        if (!current || !src) continue;
        const image = new Image();
        image.src = src;
        try { await image.decode(); show(src); return; } catch { /* Try the game's alternate artwork. */ }
      }
      show("");
    }
    void decode();
    return () => { current = false; };
  });

  // Preload neighbor hero art so horizontal ribbon scrubbing never hitches
  $effect(() => {
    if (deck.activeTab !== "games") return;
    const idx = deck.orderedGames.findIndex((g) => g.id === deck.focusedGameId);
    if (idx < 0) return;
    preloadImage(deck.orderedGames[idx - 1]?.art.hero);
    preloadImage(deck.orderedGames[idx + 1]?.art.hero);
  });

</script>

<div
  class="hero-backdrop"
  class:exploring={deck.activeTab === "games" && ribbonItem.kind === "explore"}
  aria-hidden="true"
>
  <div class="parallax-stage" style="transform: {stageTransform}">
    <div
      class="procedural-atmosphere"
      style="background: {atmosphericBg}"
    ></div>
    {#if wallpaper}
      {#key wallpaper.url}
        {#if wallpaper.video}
          <video class="theme-wallpaper" src={wallpaper.url} autoplay muted loop playsinline></video>
        {:else}
          <img class="theme-wallpaper" src={wallpaper.url} alt="" />
        {/if}
      {/key}
    {/if}

    {#if deck.activeTab === "games" && ribbonItem.kind === "welcome" && deck.welcomeWallpaper === "shapes"}
      <!-- Subtle PlayStation Geometric Watermark when Shapes Theme is active -->
      <svg class="ps-shapes-watermark" viewBox="0 0 600 220" fill="none" stroke="rgba(255,255,255,0.06)" stroke-width="5">
        <polygon points="95,38 148,132 42,132" />
        <circle cx="235" cy="88" r="48" />
        <path d="M332 42L424 134M424 42L332 134" stroke-linecap="round" />
        <rect x="472" y="42" width="92" height="92" rx="8" />
      </svg>
    {/if}

    {#if slotA}
      <img
        src={slotA}
        alt=""
        class="hero-layer"
        class:is-media-blur={deck.activeTab === "media"}
        class:is-active={activeSlot === 0}
      />
    {/if}
    {#if slotB}
      <img
        src={slotB}
        alt=""
        class="hero-layer"
        class:is-media-blur={deck.activeTab === "media"}
        class:is-active={activeSlot === 1}
      />
    {/if}
  </div>

  <div class="vignette-left"></div>
  <div class="vignette-top"></div>
  <div class="vignette-bottom"></div>
  <div class="intro-or-hub-veil" class:pre={deck.homeIntroPhase === "pre"}
    class:sweeping={deck.homeIntroPhase === "sweep"} class:hub={deck.hubScrolled}></div>
</div>

<style>
  .hero-backdrop {
    position: fixed;
    inset: 0;
    z-index: 0;
    overflow: hidden;
    background: var(--bg-deep);
    pointer-events: none;
  }

  .parallax-stage {
    position: absolute;
    inset: -38px;
    transition: transform 1350ms var(--ease-ps-expo);
    will-change: transform;
  }

  .theme-wallpaper {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    animation: wallpaperIn 420ms ease;
  }

  @keyframes wallpaperIn {
    from { opacity: 0; }
  }

  .procedural-atmosphere {
    position: absolute;
    inset: 0;
    transition: background 720ms ease;
  }

  .ps-shapes-watermark {
    position: absolute;
    right: 6%;
    top: 16%;
    width: 640px;
    height: auto;
    pointer-events: none;
  }

  .hero-layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center center;
    opacity: 0;
    transform: scale3d(1.045, 1.045, 1);
    transition:
      opacity 680ms cubic-bezier(0.22, 1, 0.36, 1),
      transform 1350ms var(--ease-ps-expo);
    will-change: transform, opacity;
  }

  .hero-layer.is-media-blur {
    filter: blur(52px) saturate(1.3) brightness(0.42);
  }

  .hero-layer.is-active {
    opacity: 1;
    transform: scale3d(1.005, 1.005, 1);
  }

  .vignette-left {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(
        ellipse 66% 78% at 6% 84%,
        rgba(11, 13, 18, 0.88) 0%,
        rgba(11, 13, 18, 0.42) 52%,
        transparent 84%
      ),
      linear-gradient(
        90deg,
        rgba(11, 13, 18, 0.92) 0%,
        rgba(11, 13, 18, 0.64) 24%,
        rgba(11, 13, 18, 0.16) 50%,
        transparent 76%
      );
    transition: opacity 600ms ease;
  }

  .vignette-top {
    position: absolute;
    inset: 0;
    background: linear-gradient(
      180deg,
      rgba(11, 13, 18, 0.72) 0%,
      rgba(11, 13, 18, 0.22) 15%,
      transparent 30%
    );
    transition: opacity 600ms ease;
  }

  .vignette-bottom {
    position: absolute;
    inset: 0;
    background: linear-gradient(
      180deg,
      transparent 54%,
      rgba(11, 13, 18, 0.58) 80%,
      rgba(11, 13, 18, 0.96) 96%,
      var(--bg-deep) 100%
    );
    transition: opacity 600ms ease;
  }

  .intro-or-hub-veil { position: absolute; inset: 0; background: var(--system-wall); opacity: 0; pointer-events: none; }
  .intro-or-hub-veil.pre { opacity: 1; }
  .intro-or-hub-veil.sweeping { animation: open-wall 350ms 550ms ease both; }
  .intro-or-hub-veil.hub { background: #090a0e; opacity: .4; }
  .exploring .parallax-stage { inset: 0; }
  .exploring .hero-layer { transform: none; }
  .exploring .vignette-left, .exploring .vignette-top, .exploring .vignette-bottom { opacity: 0; }
  @keyframes open-wall { from { opacity: 1; } to { opacity: 0; } }
</style>
