<script lang="ts">
  import { IS_MOCK } from "../../api";
  import { deck } from "../../state/deck.svelte";
  import { prompts } from "../../prompts.svelte";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";

  const game = $derived(deck.runningGame);
</script>

<!-- Zero-animation, zero-timer pitch-black OLED screen rendered while a game is running ("game:started").
     Matches LaunchTransition's final #000000 frame seamlessly while Console+ is hidden behind the game. -->
<main class="suspend-screen">
  {#if IS_MOCK}
    <div class="suspend-card">
      {#if game}
        <div class="game-row">
          {#if game.art.grid}
            <img src={game.art.grid} alt={game.title} class="cover" />
          {/if}
          <div class="meta">
            <h1>{game.title}</h1>
            <p class="cmd">Running • Press the {prompts.guideName} for Control Center</p>
          </div>
        </div>
      {/if}

      <div class="actions">
        <button class="static-btn" onclick={() => deck.toggleControlCenter()}>
          <ButtonGlyph button="ps" size={20} />
          <span>Control Center</span>
        </button>

        <button class="static-btn" onclick={() => deck.endMockSessionIfApplicable()}>
          <ButtonGlyph button="circle" size={20} />
          <span>Close Mock Session</span>
        </button>
      </div>
    </div>
  {:else}
    <!-- Minimal unobtrusive PS button touch target if user ever focuses hidden window manually -->
    <button class="minimal-resume" onclick={() => deck.toggleControlCenter()}>
      <ButtonGlyph button="ps" size={22} />
      <span>{game ? `${game.title} • Control Center` : "Control Center"}</span>
    </button>
  {/if}
</main>

<style>
  .suspend-screen {
    position: fixed;
    inset: 0;
    background: #000000;
    display: flex;
    align-items: flex-end;
    justify-content: flex-end;
    padding: 40px var(--header-x);
  }

  .minimal-resume {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 10px 18px;
    border-radius: var(--radius-pill);
    background: rgba(24, 27, 35, 0.55);
    border: 1px solid rgb(var(--fg-rgb) / 0.08);
    font-size: calc(13.5px * var(--text-scale, 1));
    font-weight: 400;
    color: rgba(248, 250, 252, 0.72);
    cursor: pointer;
  }

  .suspend-card {
    margin: auto;
    max-width: 580px;
    width: 100%;
    padding: 32px 36px;
    border-radius: 18px;
    background: #0c0f17;
    border: 1px solid rgb(var(--fg-rgb) / 0.1);
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  .game-row {
    display: flex;
    align-items: center;
    gap: 20px;
  }

  .cover {
    width: 84px;
    height: 84px;
    border-radius: 16px;
    object-fit: cover;
  }

  .meta {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  h1 {
    font-size: calc(24px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--fg);
  }

  .cmd {
    font-size: calc(13.5px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }

  .actions {
    display: flex;
    gap: 12px;
  }

  .static-btn {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    padding: 10px 18px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.1);
    font-size: calc(13.5px * var(--text-scale, 1));
    font-weight: 500;
    cursor: pointer;
  }
</style>
