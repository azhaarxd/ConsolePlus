<script lang="ts">
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { prompts } from "../../prompts.svelte";
  import { playSelect } from "../../sound";

  const story = $derived(deck.articleStory);
  function openAction() {
    playSelect();
    if (story.action === "controller") deck.openOverlay("settings", { section: "controller" });
    if (story.action === "control-center") deck.toggleControlCenter();
  }
</script>

<div class="article" role="dialog" aria-modal="true" aria-label={story.title}>
  <img class="article-art" src={story.background} alt="" />
  <div class="article-copy">
    <p>Official news from PlayStation</p>
    <h1>{story.title}</h1>
    <p class="body">{story.body.replace("{guide}", prompts.guideName).replace("{back}", prompts.buttonWord("circle"))}</p>
    <div class="actions">
      {#if story.action}
        <button use:focusable={{ id: "story-open", scope: "explore-story", zone: "article", col: 0, onSelect: openAction }}>
          {story.action === "controller" ? "Explore the Controller" : "Open Control Center"}
        </button>
      {/if}
      <button use:focusable={{ id: "story-back", scope: "explore-story", zone: "article", col: 1, onSelect: () => deck.closeOverlay() }}>Back</button>
    </div>
  </div>
</div>

<style>
  .article { position: absolute; inset: 0; z-index: 65; background: #080a10; animation: enter 260ms ease; }
  .article-art { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .article-copy { position: absolute; inset: 0; padding: 470px var(--focal-x) 60px; background: linear-gradient(90deg,#070a14e6,transparent 95%),linear-gradient(0deg,#03050cd9,transparent 70%); }
  .article-copy p { max-width: 960px; font-size: calc(26px * var(--text-scale, 1)); font-weight: 300; color: #cccdd4; }
  h1 { margin: 20px 0; font-size: 65px; font-weight: 300; }
  .body { line-height: 1.55; }
  .actions { display: flex; gap: 16px; margin-top: 35px; }
  button { border-radius: 40px; background: #33353ee6; color: var(--fg); padding: 12px 36px; font-size: calc(24px * var(--text-scale, 1)); cursor: pointer; }
  button:global([data-focused="true"]) { background: #eeeef1; color: #15151b; outline: 2px solid #bbb; outline-offset: 3px; }
  @keyframes enter { from { opacity: 0; } }
</style>
