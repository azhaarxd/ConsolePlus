<script lang="ts">
  import { deck } from "../../state/deck.svelte";
  import { focusable } from "../../focus.svelte";
  import { playSelect } from "../../sound";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";
  import { exploreStories, nowLineup, plusLineup, type ExploreStory } from "../../explore";
  type Hub = "ps-plus" | "ps-now";
  const { kind }: { kind: Hub } = $props();
  const hubs = {
    "ps-plus": { title: "PlayStation Plus", tabs: ["Latest", "The PS Plus Collection", "Game Library"] },
    "ps-now": { title: "PlayStation Now", tabs: ["Latest", "Games", "Game Library"] },
  };
  const hub = $derived(hubs[kind]);
  const prefix = $derived(kind);
  let tab = $state("Latest");
  let selected = $state(0);
  type Entry = { title: string; art?: string; hero?: string; action: () => void };
  const collection = $derived<Entry[]>(deck.orderedGames.map(g => ({
    title: g.title, art: g.art.grid, hero: g.art.hero, action: () => deck.focusGameOnHome(g.id),
  })));
  function article(story: ExploreStory): Entry {
    return { title: story.title, art: story.image, hero: story.background,
      action: () => deck.openStory(story) };
  }
  const library: Entry = { title: "Game Library", action: () => deck.openOverlay("game-library") };
  const rows = $derived.by<Entry[]>(() => {
    if (kind === "ps-plus") {
      if (tab === "Latest") return [article(plusLineup), article(exploreStories[3]), library];
      if (tab === "The PS Plus Collection") return [article(exploreStories[3]), article(plusLineup)];
      return [...collection, library];
    }
    if (kind === "ps-now") {
      if (tab === "Latest") return [article(nowLineup), library];
      return tab === "Game Library" ? [library, ...collection] : [...collection, library];
    }
    return tab === "Latest" ? [article(nowLineup), library] : [...collection, library];
  });
  const current = $derived(rows[selected] ?? rows[0]);
  function selectTab(next: string) { if (tab !== next) { tab = next; selected = 0; } }
</script>

<div class="store" role="dialog" aria-modal="true" aria-label={hub.title}>
  {#if current?.hero || current?.art}
    {#key current}<img class="backdrop" src={current.hero || current.art} alt="" />{/key}
  {/if}
  <div class="shade"></div>
  <header><h1>{hub.title}</h1><time>{deck.clockText}</time></header>
  <nav aria-label={hub.title + " sections"}>
    {#each hub.tabs as t, i}
      <button class:current={tab === t} class="ps-focus" use:focusable={{
        id: prefix + "-tab-" + i, scope: kind, zone: "store-tabs", col: i,
        downZone: "store-content", onFocus: () => selectTab(t), onSelect: () => selectTab(t)
      }}>{t}</button>
    {/each}
  </nav>
  {#if current}
    <div class="store-copy" aria-live="polite">
      <p>{tab === "Latest" ? "Featured" : tab}</p>
      <h2>{current.title}</h2>
    </div>
    <div class="shelf" style="--shift: {-Math.max(0, selected - 3) * 296}px">
      {#each rows as item, i (item.title)}
        <button class="store-tile ps-focus" aria-label={item.title} use:focusable={{
          id: prefix + "-item-" + i, scope: kind, zone: "store-content", col: i, upZone: "store-tabs",
          onFocus: () => selected = i, onSelect: () => { playSelect(); item.action(); }
        }}>
          {#if item.art}<img src={item.art} alt="" />{/if}
          <span>{item.title}</span>
        </button>
      {/each}
    </div>
  {:else}
    <div class="empty"><h2>Deals</h2><p>Live offers are unavailable in this local library.</p></div>
  {/if}
  <button class="back" aria-label="Back" onclick={() => deck.closeOverlay()}><ButtonGlyph button="circle" size={20} /> Back</button>
</div>
<style>
  .store { position: absolute; inset: 0; z-index: 64; overflow: hidden; background: var(--system-wall); }
  .backdrop, .shade { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; pointer-events: none; }
  .backdrop { animation: reveal 330ms ease; }
  .shade { background: linear-gradient(180deg,#080a13b8,transparent 31%,#070810e8),linear-gradient(90deg,#08091094,transparent 77%); }
  header { position: relative; display: flex; justify-content: space-between; align-items: center; margin: 52px var(--safe-x) 28px; }
  h1 { font-size: 46px; font-weight: 300; }
  time { font-size: calc(32px * var(--text-scale, 1)); font-weight: 300; }
  nav { position: relative; display: flex; gap: 29px; margin: 0 var(--safe-x); }
  nav button { --focus-radius: 6px; font-size: calc(28px * var(--text-scale, 1)); font-weight: 300; padding: 5px 12px; color: #c2c4ce; cursor: pointer; }
  nav .current { color: var(--fg); font-weight: 500; }
  .store-copy, .empty { position: absolute; left: var(--focal-x); bottom: 360px; }
  .store-copy p, .empty p { font-size: calc(26px * var(--text-scale, 1)); font-weight: 300; color: #d1d3dd; }
  h2 { margin: 9px 0 20px; font-size: 59px; font-weight: 300; }
  .shelf { position: absolute; bottom: 80px; left: var(--focal-x); display: flex; gap: 16px; transform: translateX(var(--shift)); transition: transform 280ms var(--ease-ps-expo); }
  .store-tile { --focus-radius: 7px; width: 280px; height: 245px; border-radius: 7px; background: linear-gradient(150deg,#394a61,#242630); text-align: left; cursor: pointer; }
  .store-tile img { width: 100%; height: 100%; object-fit: cover; border-radius: inherit; }
  .store-tile span { position: absolute; inset: 0; padding: 18px; display: flex; align-items: flex-end; background: linear-gradient(transparent 40%,#080911cf); border-radius: inherit; font-size: calc(24px * var(--text-scale, 1)); }
  .back { position: absolute; bottom: 25px; right: var(--safe-x); font-size: calc(21px * var(--text-scale, 1)); cursor: pointer; }
  .back { display: inline-flex; align-items: center; gap: 8px; }
  @keyframes reveal { from { opacity: .35; } }
</style>
