<script lang="ts">
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import NowPlayingCard from "./NowPlayingCard.svelte";
  import { themes } from "../../state/themes.svelte";
  import PluginWidget from "../theme/PluginWidget.svelte";

  const selectedIndex = $derived(
    Math.max(
      0,
      deck.mediaApps.findIndex((m) => m.id === deck.focusedMediaId)
    )
  );
  const selectedApp = $derived(deck.focusedMediaApp);

</script>

<div class="media-view">
  <section class="media-ribbon-viewport" aria-label="Media apps">
    <div
      class="media-track"
      style="--offset: {selectedIndex * -114}px"
    >
      {#each deck.mediaApps as app, idx (app.id)}
        {@const isSelected = idx === selectedIndex}
        {@const pushX = idx > selectedIndex ? 72 : idx < selectedIndex ? -6 : 0}
        <div
          class="media-slot"
          style="transform: translate3d({pushX}px, 0, 0)"
        >
          <button
            class="media-tile ps-focus ps-has-frame"
            class:is-expanded={isSelected}
            style="--focus-radius: 24px"
            use:focusable={{
              id: `media-tile-${app.id}`,
              scope: "main",
              zone: "media-tiles",
              row: 0,
              col: idx,
              upZone: "topbar",
              downZone: "media-cta",
              onFocus: () => {
                deck.focusedMediaId = app.id;
              },
              onSelect: () => {
                deck.focusedMediaId = app.id;
                deck.triggerMediaApp(app);
              },
            }}
          >
            <span class="ps-focus-frame" aria-hidden="true"></span>
            <span class="cover-wrap">
              {#if app.icon}
                <img src={app.icon} alt={app.name} class="media-icon" />
              {:else}
                <span class="media-fallback">{app.name.slice(0, 2).toUpperCase()}</span>
              {/if}
            </span>
          </button>

          <div class="media-caption" class:is-visible={isSelected}>
            <span>{app.name}</span>
          </div>
        </div>
      {/each}
    </div>
  </section>

  {#if selectedApp}
    <section class="media-hero">
      <div class="hero-left">
        {#key selectedApp.id}
          <div class="app-identity">
            
            <h1>{selectedApp.name}</h1>

          </div>
        {/key}

        <button
          class="open-pill ps-focus ps-has-frame"
          style="--focus-radius: 999px"
          use:focusable={{
            id: "media-open-cta",
            scope: "main",
            zone: "media-cta",
            row: 0,
            col: 0,
            upZone: "media-tiles",
            downZone: "media-controls",
            onSelect: () => deck.triggerMediaApp(selectedApp),
          }}
        >
          <span class="ps-focus-frame" aria-hidden="true"></span>
          <span>Open</span>
        </button>
      </div>

      <div class="hero-right">
        {#each themes.widgets("media") as item, index (item.key)}
          <PluginWidget plugin={item.plugin} widget={item.widget} url={item.url} variant="strip"
            focus={{ id: `media-plugin-${index}`, scope: "main", zone: "media-plugins", row: index, col: 0, upZone: "media-tiles", downZone: "media-controls" }} />
        {/each}
        <NowPlayingCard scope="main" zone="media-controls" upZone={themes.widgets("media").length ? "media-plugins" : "media-cta"} />
      </div>
    </section>
  {/if}
</div>

<style>
  .media-view {
    position: relative;
    z-index: 16;
    flex: 1;
    display: flex;
    flex-direction: column;
  }

  .media-ribbon-viewport {
    padding: 0 0 0 var(--focal-x);
    overflow: visible;
  }

  .media-track {
    display: flex;
    align-items: flex-start;
    gap: var(--tile-gap);
    transform: translateX(var(--offset));
    transition: transform 310ms var(--ease-ps-expo);
  }

  .media-slot {
    position: relative;
    flex: 0 0 var(--tile-compact);
    width: var(--tile-compact);
    height: var(--tile-expanded);
    transition: transform 460ms var(--ease-ps-expo);
    will-change: transform;
  }

  .media-tile {
    position: absolute;
    top: 0;
    left: 0;
    width: var(--tile-expanded);
    height: var(--tile-expanded);
    border-radius: 24px;
    transform-origin: 0 0;
    transform: scale3d(.625, .625, 1);
    opacity: 0.92;
    cursor: pointer;
    transition:
      transform 460ms var(--ease-ps-expo),
      opacity 300ms ease;
    will-change: transform, opacity;
  }

  .media-tile.is-expanded,
  .media-tile.is-expanded:global([data-focused="true"]) {
    opacity: 1;
    transform: scale3d(1, 1, 1);
    z-index: 6;
  }

  .cover-wrap {
    display: block;
    width: 100%;
    height: 100%;
    border-radius: 24px;
    overflow: hidden;
    background: #14171f;
    border: 1px solid rgb(var(--fg-rgb) / 0.14);
    box-shadow: 0 20px 44px rgb(var(--shade-rgb) / 0.68);
  }

  .media-icon {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .media-fallback {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 36px;
    font-weight: 600;
  }

  .media-caption {
    position: absolute;
    left: 186px;
    top: 116px;
    white-space: nowrap;
    font-size: calc(30px * var(--text-scale, 1));
    font-weight: 300;
    color: rgb(var(--fg-rgb) / 0.96);
    text-shadow: 0 2px 16px rgb(var(--shade-rgb) / 0.95);
    opacity: 0;
    transform: translate3d(-8px, 4px, 0);
    transition:
      opacity 260ms ease 85ms,
      transform 340ms var(--ease-ps-expo) 85ms;
    pointer-events: none;
  }

  .media-caption.is-visible {
    opacity: 1;
    transform: translate3d(0, 0, 0);
  }

  .media-hero {
    margin-top: auto;
    padding: 0 var(--safe-x) 74px var(--focal-x);
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 48px;
  }

  .hero-left {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 26px;
  }

  .app-identity {
    display: flex;
    flex-direction: column;
    gap: 10px;
    animation: mediaTextFade 320ms var(--ease-ps-expo);
  }


  h1 {
    font-size: 46px;
    font-weight: 300;
    letter-spacing: -0.02em;
    color: var(--fg);
  }


  .open-pill {
    width: 282px;
    height: 54px;
    border-radius: var(--radius-pill);
    background: rgba(32, 35, 42, 0.82);
    border: 1px solid rgb(var(--fg-rgb) / 0.12);
    backdrop-filter: blur(24px);
    color: var(--fg);
    font-size: calc(18.5px * var(--text-scale, 1));
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 14px 34px rgb(var(--shade-rgb) / 0.48);
    cursor: pointer;
  }

  .open-pill:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.24);
  }

  .hero-right {
    flex: 0 1 540px;
  }

  @keyframes mediaTextFade {
    from {
      opacity: 0;
      transform: translate3d(10px, 0, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }
</style>
