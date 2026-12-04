<script lang="ts">
  import { fade } from "svelte/transition";
  import { deck } from "../../state/deck.svelte";
  import DriveStage from "../drive/DriveStage.svelte";

  // PS5-style game start: the home UI clears away to the game's art and logo, the
  // scene fades to black, and the screen stays black until the game's window opens.
  // When the game starts, App swaps this for the (also black) RunningSuspend screen.
  // If the launch fails, this fades back out to the home screen.
  const game = $derived(deck.games.find((item) => item.id === deck.launchingGameId));
  const art = $derived(game?.art.hero ?? game?.art.grid);
  // Games on an external drive: a reminder not to unplug it, which stays on the black.
  const drive = $derived(deck.launchDrive?.gameId === deck.launchingGameId ? deck.launchDrive : null);
</script>

<div class="launch-transition" out:fade={{ duration: 400 }} aria-hidden="true">
  {#if game}
    <div class="scene">
      {#if art}
        <img class="art" src={art} alt="" />
      {/if}
      <div class="shade"></div>
      <div class="identity">
        {#if game.art.logo}
          <img class="logo" src={game.art.logo} alt="" />
        {:else}
          <span class="title">{game.title}</span>
        {/if}
      </div>
    </div>
  {/if}
  <div class="blackout"></div>
  {#if drive}
    <div class="drive-notice">
      <div class="drive-scene"><DriveStage mode="running" /></div>
      <div class="drive-copy">
        <strong>Playing from {drive.label}</strong>
        <span>Don't unplug the drive while the game is running.</span>
      </div>
    </div>
  {/if}
</div>

<style>
  .launch-transition {
    position: absolute;
    inset: 0;
    z-index: 89;
    overflow: hidden;
  }

  /* The UI clears away, leaving the game's art behind it. */
  .scene {
    position: absolute;
    inset: 0;
    background: #000000;
    opacity: 0;
    animation: scene-in 380ms ease-out forwards;
  }

  .art {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    animation: push-in 2600ms cubic-bezier(0.2, 0.6, 0.2, 1) forwards;
  }

  .shade {
    position: absolute;
    inset: 0;
    background: radial-gradient(ellipse 70% 62% at 50% 50%, rgb(var(--shade-rgb) / 0.22), rgb(var(--shade-rgb) / 0.68));
  }

  .identity {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    opacity: 0;
    animation: logo-in 700ms cubic-bezier(0.16, 1, 0.3, 1) 180ms forwards;
  }

  .logo {
    max-width: 760px;
    max-height: 300px;
    width: auto;
    height: auto;
    object-fit: contain;
    filter: drop-shadow(0 10px 34px rgb(var(--shade-rgb) / 0.7));
  }

  .title {
    max-width: 1400px;
    padding: 0 80px;
    font-size: 84px;
    font-weight: 300;
    letter-spacing: -0.01em;
    line-height: 1.08;
    text-align: center;
    color: var(--fg);
    text-shadow: 0 6px 30px rgb(var(--shade-rgb) / 0.8);
  }

  /* Then everything fades to black and holds there until the game opens. */
  .blackout {
    position: absolute;
    inset: 0;
    background: #000000;
    opacity: 0;
    animation: to-black 800ms ease-in 1700ms forwards;
  }

  .drive-notice {
    position: absolute;
    left: 50%;
    bottom: 84px;
    translate: -50% 0;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 46px 0 6px;
    border-radius: 26px;
    background: rgba(8, 12, 22, 0.72);
    border: 1px solid rgb(var(--fg-rgb) / 0.09);
    box-shadow: 0 24px 60px rgb(var(--shade-rgb) / 0.45);
    backdrop-filter: blur(22px);
    opacity: 0;
    animation: notice-in 600ms cubic-bezier(0.16, 1, 0.3, 1) 450ms forwards;
  }

  .drive-scene {
    width: 520px;
    height: 208px;
  }

  .drive-copy {
    display: flex;
    flex-direction: column;
    gap: 10px;
    color: var(--fg);
  }

  .drive-copy strong {
    font-size: calc(30px * var(--text-scale, 1));
    font-weight: 400;
  }

  .drive-copy span {
    white-space: nowrap;
    font-size: calc(21px * var(--text-scale, 1));
    font-weight: 300;
    color: rgba(230, 236, 248, 0.72);
  }

  @keyframes notice-in {
    from { opacity: 0; translate: -50% 18px; }
    to { opacity: 1; translate: -50% 0; }
  }

  @keyframes scene-in {
    to { opacity: 1; }
  }

  @keyframes push-in {
    from { transform: scale(1); }
    to { transform: scale(1.06); }
  }

  @keyframes logo-in {
    from { opacity: 0; transform: scale(0.96); }
    to { opacity: 1; transform: scale(1); }
  }

  @keyframes to-black {
    to { opacity: 1; }
  }
</style>
