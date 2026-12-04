<script lang="ts">
  // Live figures, and the performance overlay over games (MangoHud).
  import { onMount } from "svelte";
  import { perf_overlay_state, perf_snapshot, set_perf_overlay_live, type PerfSnapshot } from "../../../api";
  import { focusable } from "../../../focus.svelte";
  import { deck } from "../../../state/deck.svelte";
  import type { OverlayPreset } from "../../../types";
  import { playSelect } from "../../../sound";
  import { sheetItem } from "./sheetFocus";
  import { gibText, gpuLine, percentText, poll, PRESET_NAMES, PRESETS, tempText } from "./perfText";

  let snapshot = $state<PerfSnapshot | null>(null);
  let overlay = $state<{ installed: boolean; live: boolean } | null>(null);
  let message = $state("");

  const game = $derived(deck.runningGame ?? deck.focusedGame);
  const globalPreset = $derived<OverlayPreset>(deck.settings.perfOverlay ?? "off");
  /** null: follows the global choice. */
  const gamePreset = $derived<OverlayPreset | null>(game ? deck.settings.perfOverlayGames?.[game.id] ?? null : null);
  const effective = $derived(gamePreset ?? globalPreset);

  function cycle<T>(list: T[], current: T, delta: number): T {
    return list[(list.indexOf(current) + delta + list.length) % list.length];
  }

  async function applyLive(preset: OverlayPreset) {
    if (!deck.runningGame || !overlay?.live) return;
    await set_perf_overlay_live(preset).catch((error) => (message = String(error)));
  }

  function stepGlobal(delta: number) {
    playSelect();
    const next = cycle(PRESETS, globalPreset, delta);
    void deck.updateSettings({ perfOverlay: next });
    if (gamePreset === null) void applyLive(next);
  }

  function stepGame(delta: number) {
    if (!game) return;
    playSelect();
    const options: (OverlayPreset | null)[] = [null, ...PRESETS];
    const next = cycle(options, gamePreset, delta);
    const games = { ...(deck.settings.perfOverlayGames ?? {}) };
    if (next === null) delete games[game.id];
    else games[game.id] = next;
    void deck.updateSettings({ perfOverlayGames: games });
    if (deck.runningGame?.id === game.id) void applyLive(next ?? globalPreset);
  }

  onMount(() => {
    void perf_overlay_state().then((value) => (overlay = value)).catch(() => (overlay = { installed: false, live: false }));
    return poll(perf_snapshot, (value) => (snapshot = value));
  });
</script>

<div class="sheet-kv-list" aria-live="off">
  {#if snapshot}
    <div class="tel-row"><span>Processor</span><strong>{percentText(snapshot.cpuPercent)}{snapshot.cpuTemp != null ? ` · ${tempText(snapshot.cpuTemp)}` : ""}</strong></div>
    <div class="tel-row"><span>Memory</span><strong>{gibText(snapshot.memoryUsed)} of {gibText(snapshot.memoryTotal)}</strong></div>
    {#each snapshot.gpus as gpu, index (index)}
      <div class="tel-row">
        <span>{gpu.name}</span>
        <strong>{gpuLine(gpu)}{gpu.memoryUsed != null && gpu.memoryTotal ? ` · ${gibText(gpu.memoryUsed)}` : ""}</strong>
      </div>
    {/each}
    {#if snapshot.game && deck.runningGame}
      <div class="tel-row"><span>{deck.runningGame.title}</span><strong>{percentText(snapshot.game.cpuPercent)} CPU · {gibText(snapshot.game.memoryBytes)}</strong></div>
    {/if}
  {:else}
    <p class="sheet-note">Reading…</p>
  {/if}
</div>

<h4 class="sheet-sub">Performance overlay</h4>
{#if overlay && !overlay.installed}
  <p class="sheet-note">The overlay over games needs MangoHud, which isn't installed.</p>
{/if}
<button class="sheet-slider ps-focus" style="--focus-radius: 12px" disabled={overlay ? !overlay.installed : false}
  use:focusable={sheetItem("cc-perf-global", 0, {
    disabled: overlay ? !overlay.installed : false,
    onSelect: () => stepGlobal(1),
    onLeft: () => { stepGlobal(-1); return true; },
    onRight: () => { stepGlobal(1); return true; },
  })}>
  <div class="row-between"><span>All games</span><strong>‹ {PRESET_NAMES[globalPreset]} ›</strong></div>
</button>
{#if game}
  <button class="sheet-slider ps-focus" style="--focus-radius: 12px" disabled={overlay ? !overlay.installed : false}
    use:focusable={sheetItem("cc-perf-game", 1, {
      disabled: overlay ? !overlay.installed : false,
      onSelect: () => stepGame(1),
      onLeft: () => { stepGame(-1); return true; },
      onRight: () => { stepGame(1); return true; },
    })}>
    <div class="row-between">
      <span>{game.title}</span>
      <strong>‹ {gamePreset ? PRESET_NAMES[gamePreset] : `Same (${PRESET_NAMES[globalPreset]})`} ›</strong>
    </div>
  </button>
{/if}
{#if deck.runningGame && overlay?.installed}
  <p class="sheet-note">
    {#if overlay.live}
      Changes show in the game now{effective === "off" ? "; Off hides the overlay" : ""}.
    {:else}
      {deck.runningGame.title} started without the overlay; changes apply from its next start.
    {/if}
  </p>
{/if}
{#if message}<p class="sheet-note is-error" role="alert">{message}</p>{/if}

<style>
  .sheet-sub {
    margin: 4px 0 -2px;
    font-size: calc(12px * var(--text-scale, 1));
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .sheet-note { margin: 0; font-size: calc(13px * var(--text-scale, 1)); color: var(--text-muted); font-weight: 300; }
  .sheet-note.is-error { color: var(--ps-amber); }
  .tel-row span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 52%; }
</style>
