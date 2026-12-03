<script lang="ts">
  import { deck, type HomeRibbonItem } from "../../state/deck.svelte";
  import { focusManager } from "../../focus.svelte";
  import { playSelect } from "../../sound";
  import GameTile from "./GameTile.svelte";
  const selectedIndex = $derived(Math.max(0, deck.ribbonItems.findIndex(r => r.id === deck.activeRibbonItem.id)));

  function focus(item: HomeRibbonItem) {
    deck.setHubScrolled(false);
    deck.focusedRibbonId = item.id;
    if (item.kind === "game") deck.focusedGameId = item.id;
  }
  function select(item: HomeRibbonItem) {
    focus(item);
    if (item.kind === "game") { deck.triggerLaunchGame(item.id); return; }
    playSelect();
    if (item.kind === "store") deck.openOverlay("ps-store");
    if (item.kind === "service") deck.openOverlay(item.id);
    if (item.kind === "library") deck.openOverlay("game-library");
    if (item.kind === "welcome") focusManager.focusZone("welcome-widgets");
    if (item.kind === "explore") focusManager.focusZone("explore-news", "news-" + deck.exploreStory);
  }
</script>

<section class="ribbon" class:hidden={deck.hubScrolled} aria-label="Games ribbon">
  <div class="sweep" class:pre={deck.homeIntroPhase === "pre"} class:incoming={deck.homeIntroPhase === "sweep"}>
    <div class="track" style="--index: {selectedIndex}">
      {#each deck.ribbonItems as item, index (item.id)}
        <GameTile {item} {index} {selectedIndex} introPhase={deck.homeIntroPhase}
          onFocusTile={() => focus(item)} onSelectTile={() => select(item)} />
      {/each}
    </div>
  </div>
</section>
<style>
  .ribbon { position: relative; z-index: 20; padding-left: var(--focal-x); opacity: 1; transition: opacity 220ms, transform 370ms var(--ease-ps-expo); }
  .ribbon.hidden { opacity: 0; transform: translateY(-36px); pointer-events: none; }
  .track { display: flex; align-items: flex-start; gap: var(--tile-gap); transform: translateX(calc(-1 * var(--index) * var(--tile-stride))); transition: transform 175ms cubic-bezier(.15,.8,.2,1); }
  .sweep.pre { opacity: 0; transform: translate(1760px, 32px); }
  .sweep.incoming { animation: ribbon-arrive 890ms linear both; }
  @keyframes ribbon-arrive {
    0% { transform: translate(1760px,32px); }
    12% { transform: translate(1060px,32px); }
    24% { transform: translate(570px,32px); }
    36% { transform: translate(280px,32px); }
    48% { transform: translate(145px,32px); }
    62% { transform: translate(68px,32px); }
    80% { transform: translate(35px,30px); }
    100% { transform: translate(0,0); }
  }
</style>
