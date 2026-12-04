<script lang="ts">
  import { sourceBadge, sourceLabel } from "../../gameSource";
  import { focusable } from "../../focus.svelte";
  import type { HomeIntroPhase, HomeRibbonItem } from "../../state/deck.svelte";
  import PlayStationLogo from "../common/PlayStationLogo.svelte";
  let { item, index, selectedIndex, introPhase, onFocusTile, onSelectTile }: {
    item: HomeRibbonItem; index: number; selectedIndex: number; introPhase: HomeIntroPhase;
    onFocusTile: () => void; onSelectTile: () => void;
  } = $props();
  const expanded = $derived(index === selectedIndex && (introPhase === "expand" || introPhase === "ready"));
  const push = $derived(introPhase === "pre" || introPhase === "sweep" ? 0 : index > selectedIndex ? 72 : index < selectedIndex ? -6 : 0);
  const downZone = $derived(item.kind === "explore" ? "explore-news" : item.kind === "welcome" ? "welcome-widgets" : "home-actions");
</script>

<div class="tile-slot" style="--push: {push}px; --arrival-delay: {Math.min(index, 12) * 26}ms">
  <div class="arrival" class:parked={introPhase === "pre"} class:arriving={introPhase === "sweep"}>
    <button class="game-tile ps-focus ps-has-frame" class:expanded aria-label={item.title}
      use:focusable={{ id: "ribbon-tile-" + item.id, scope: "main", zone: "home-tiles", col: index,
        upZone: "topbar", downZone, onFocus: onFocusTile, onSelect: onSelectTile }}>
      <span class="ps-focus-frame" aria-hidden="true"></span>
      <span class="cover" class:system={item.kind !== "game"}>
        {#if item.kind === "game"}
          {#if item.game.art.grid}
            <img src={item.game.art.grid} alt="" draggable="false" loading={Math.abs(index - selectedIndex) < 10 ? "eager" : "lazy"} />
          {:else}<span class="initial">{item.title.slice(0, 2).toUpperCase()}</span>{/if}
          {#if item.game.source === "cloud"}
            <span class="hdd-badge" title={sourceLabel(item.game)} aria-label={sourceLabel(item.game)}>
              <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <path d="M7 19a4.5 4.5 0 0 1-.6-9A6.5 6.5 0 0 1 18.6 8.6 5.2 5.2 0 0 1 18 19Z" />
              </svg>
            </span>
          {:else if sourceBadge(item.game)}
            <span class="platform-badge" title={sourceLabel(item.game)}>{sourceBadge(item.game)}</span>
          {/if}
          {#if item.game.source === "drive"}
            <span class="hdd-badge" title="External HDD" aria-label="External HDD">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="3" y="4" width="18" height="16" rx="2.5" />
                <path d="M3 14h18" />
                <circle cx="7" cy="17" r="1" fill="currentColor" stroke="none" />
                <path d="M14 17h4" />
              </svg>
            </span>
          {/if}
        {:else if item.kind === "explore"}
          <svg class="explore-icon" viewBox="0 0 64 64" fill="none" aria-hidden="true">
            <path d="M8 40a26 26 0 1 1 15 16" stroke="currentColor" stroke-width="3.1" stroke-linecap="round"/>
            <path fill="currentColor" fill-rule="evenodd" d="m15.4 30.4 31.7-12.7c1.2-.5 1.8.2 1.4 1.4L36.8 50.6l-5.3-12.3-3.6-3.2-12.5-4.7Zm23.5-5.2a3.9 3.9 0 1 0 0 7.8 3.9 3.9 0 0 0 0-7.8Z"/>
            <path d="m9 55 10-11m-3 14 8-10" stroke="currentColor" stroke-width="3.2" stroke-linecap="round"/>
          </svg>
        {:else if item.kind === "store"}
          <svg class="store-icon" viewBox="0 0 64 64" fill="none" aria-hidden="true">
            <path d="M22 23v-6c0-16 16-17 17-1v8m-12-1v-9c0-11 16-13 16 5v7" stroke="#d2a28c" stroke-width="2.1"/>
            <path d="m10 23 41-1 3 35-10 3-36-6Z" fill="#289bc5"/><path d="m10 23 34 2v35L8 54Z" fill="#5fbcdf"/>
            <g transform="translate(15 31)" color="white"><PlayStationLogo size={26} /></g>
          </svg>
        {:else if item.kind === "service"}
          {#if item.id === "ps-plus"}
            <svg class="service-mark" viewBox="0 0 64 64" aria-hidden="true">
              <defs><linearGradient id="member-gold" x2=".92" y2="1" gradientUnits="objectBoundingBox"><stop stop-color="#fff071"/><stop offset=".6" stop-color="#ffce22"/><stop offset="1" stop-color="#d49403"/></linearGradient></defs>
              <g transform="rotate(-9 32 32)">
                <path d="M24 3h16q3 0 3 3v13h14q3 0 3 3v16q0 3-3 3H43v17q0 3-3 3H24q-3 0-3-3V41H7q-3 0-3-3V22q0-3 3-3h14V6q0-3 3-3Z" fill="url(#member-gold)" stroke="#dfad19" stroke-width="1.8"/>
                <g fill="none" stroke="#a77711" stroke-width="1.6"><path d="m32 8 5 8H27Z"/><circle cx="51" cy="30" r="4.4"/><rect x="9" y="26" width="8" height="8"/><path d="m28 46 8 8m0-8-8 8"/></g>
              </g>
            </svg>
          {:else}
            <svg class="service-mark" viewBox="0 0 64 64" aria-hidden="true">
              <defs><linearGradient id="cloud-blue" x2=".85" y2="1"><stop stop-color="#5fd3f5"/><stop offset="1" stop-color="#2b6fd6"/></linearGradient></defs>
              <path d="M18 50a12 12 0 0 1-1.5-23.9A17 17 0 0 1 49 23a13.5 13.5 0 0 1-1 27Z" fill="url(#cloud-blue)"/>
              <path d="m28 29 12 7.5L28 44Z" fill="white"/>
            </svg>
          {/if}
        {:else if item.kind === "library"}
          <svg class="library-icon" viewBox="0 0 64 64" fill="currentColor" aria-hidden="true">
            <path d="M8 12h11v11H8zm15 0h11v11H23zm15 0h11v11H38zM8 27h11v11H8zm15 0h10v10H23z"/>
            <path d="M39 38c3-3 6 0 8 0s5-2 8 0 5 10 5 14c0 4-3 6-6 3l-5-5h-7l-5 5c-3 3-7 2-6-3s4-13 8-14Z"/>
          </svg>
        {:else}
          <svg class="welcome-icon" viewBox="0 0 64 64" fill="currentColor" aria-hidden="true">
            <rect x="8" y="9" width="20" height="20" rx="4"/><rect x="34" y="9" width="20" height="20" rx="4" opacity=".5"/>
            <rect x="8" y="35" width="20" height="20" rx="4" opacity=".5"/><path d="m44 32 4 9 10 4-10 4-4 10-4-10-9-4 9-4Z"/>
          </svg>
        {/if}
      </span>
    </button>
    <div class="tile-caption" class:shown={expanded}>{item.title}{#if item.kind === "game" && item.pinned}<span aria-label="Kept in Home">★</span>{/if}</div>
  </div>
</div>

<style>
  .tile-slot { position: relative; flex: 0 0 var(--tile-compact); height: var(--tile-expanded); transform: translateX(var(--push)); transition: transform 310ms cubic-bezier(.18,.76,.22,1); }
  .arrival { position: relative; width: var(--tile-compact); height: var(--tile-compact); transform-origin: center; }
  .parked { opacity: 0; transform: scale(.04); }
  .arriving { animation: materialise 530ms var(--arrival-delay) cubic-bezier(.2,.72,.24,1) both; }
  .game-tile { --focus-radius: 16px; display: block; width: var(--tile-compact); height: var(--tile-compact); border-radius: var(--focus-radius); cursor: pointer; transition: width 310ms cubic-bezier(.18,.76,.22,1), height 310ms cubic-bezier(.18,.76,.22,1); }
  .game-tile.expanded { width: var(--tile-expanded); height: var(--tile-expanded); --focus-radius: 23px; }
  .game-tile:not(.expanded) > :global(.ps-focus-frame) { opacity: 0; }
  .cover { position: absolute; inset: 0; overflow: hidden; display: grid; place-items: center; border-radius: inherit; background: #1d2430; }
  .cover.system { background: linear-gradient(126deg,#151922db,#090c13e8); }
  .cover img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .hdd-badge { position: absolute; right: 8px; bottom: 8px; width: 26px; height: 26px; padding: 4px; border-radius: 7px; background: rgba(10, 14, 22, 0.78); border: 1px solid rgb(var(--fg-rgb) / 0.22); color: #eef2ff; display: grid; place-items: center; backdrop-filter: blur(6px); pointer-events: none; box-shadow: 0 2px 8px rgb(var(--shade-rgb) / 0.45); }
  .hdd-badge svg { width: 100%; height: 100%; }
  .platform-badge { position: absolute; right: 8px; bottom: 8px; padding: 3px 7px; border-radius: 7px; background: rgba(10, 14, 22, 0.78); border: 1px solid rgb(var(--fg-rgb) / 0.22); color: #eef2ff; font-size: 13px; font-weight: 600; letter-spacing: .02em; backdrop-filter: blur(6px); pointer-events: none; }
  .initial { font-size: 42px; font-weight: 300; }
  .explore-icon { width: 53%; height: 53%; }
  .service-mark { width: 50%; height: 50%; }
  .store-icon, .welcome-icon { width: 50%; height: 50%; }
  .library-icon { width: 58%; height: 58%; }
  .tile-caption { position: absolute; top: calc(var(--tile-expanded) + 10px); left: calc((var(--tile-expanded) - 260px) / 2); width: 260px; color: #e4e6ee; font-weight: 300; font-size: calc(24px * var(--text-scale, 1)); line-height: 1.15; text-align: center; white-space: normal; pointer-events: none; opacity: 0; transition: opacity 130ms; }
  .tile-caption.shown { opacity: 1; transition-delay: 135ms; }
  .tile-caption span { margin-left: 10px; font-size: calc(20px * var(--text-scale, 1)); }
  @keyframes materialise { from { opacity: 0; transform: scale(.02); } 24% { opacity: .95; } to { opacity: 1; transform: scale(1); } }
</style>
