<script lang="ts">
  import { deck } from "../../state/deck.svelte";
  import { focusable } from "../../focus.svelte";
  import { playSelect } from "../../sound";
  import { exploreStories } from "../../explore";
  const story = $derived(exploreStories[deck.exploreStory]);

  function open(index: number) {
    deck.exploreStory = index;
    playSelect();
    deck.openStory(exploreStories[index]);
  }
</script>

<section class="explore" class:visible={deck.homeIntroPhase === "ready"} aria-label="Explore">
  {#key story}
    <div class="story-copy">
      <p class="byline">Official news from PlayStation{#if deck.exploreStory === 0} <span>|</span> 10/7/2020{/if}</p>
      <h1>{story.title}</h1>
      <p class="summary">{story.summary}</p>
    </div>
  {/key}
  <div class="news-rail" style="--scroll: {-Math.max(0, deck.exploreStory - 2) * 402}px">
    {#each exploreStories as item, i (item.title)}
      <button class="news-card ps-focus" aria-label={item.title} use:focusable={{
        id: "news-" + i, scope: "main", zone: "explore-news", col: i, upZone: "home-tiles",
        onFocus: () => deck.exploreStory = i, onSelect: () => open(i) }}>
        <img src={item.image} alt="" draggable="false" />
        <span class="caption">
          {#if item.action}<span class="story-action" aria-hidden="true">›</span>{/if}
          <span>{item.title}</span>
        </span>
      </button>
    {/each}
  </div>
</section>

<style>
  .explore { position: absolute; inset: 0; pointer-events: none; opacity: 0; transition: opacity 420ms ease; }
  .explore.visible { opacity: 1; }
  .story-copy { position: absolute; left: var(--focal-x); top: 42.45%; width: 777px; animation: copy-in 250ms ease-out; }
  .byline { font-size: calc(24px * var(--text-scale, 1)); font-weight: 300; color: #d6dbe5; }
  .byline span { padding: 0 3px; }
  h1 { font-size: 55px; font-weight: 300; line-height: 1.2; letter-spacing: -.5px; margin: 38px 0 22px; }
  .summary { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; font-size: calc(30px * var(--text-scale, 1)); line-height: 1.4; font-weight: 300; color: #adb9ca; }
  .news-rail { position: absolute; left: var(--focal-x); bottom: 47px; display: flex; gap: 32px; transform: translateX(var(--scroll)); transition: transform 310ms var(--ease-ps-expo); }
  .news-card { --focus-radius: 1px; width: 370px; height: 208px; background: #171a22; text-align: left; cursor: pointer; }
  .visible .news-card { pointer-events: auto; }
  .news-card img { width: 100%; height: 100%; display: block; object-fit: cover; }
  .caption { position: absolute; inset: 0; display: flex; flex-direction: column; justify-content: flex-end; gap: 10px; padding: 15px 16px; font-size: calc(21px * var(--text-scale, 1)); font-weight: 300; color: #f0f0f4; background: linear-gradient(transparent 15%,#080a1044 48%,#03050cef 100%); }
  .story-action { display: grid; place-items: center; width: 35px; height: 35px; border-radius: 50%; color: #525963; background: #c8cbd1; font: 30px/1 sans-serif; }
  @keyframes copy-in { from { transform: translateY(8px); opacity: 0; } }
</style>
