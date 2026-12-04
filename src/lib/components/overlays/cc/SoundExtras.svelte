<script lang="ts">
  // Below the volume sliders: the output device and the system-wide equaliser.
  import { onMount } from "svelte";
  import {
    audio_state, equalizer_state, select_audio, set_equalizer, set_equalizer_gains, set_equalizer_preset,
    type AudioState, type EqPreset, type EqState,
  } from "../../../api";
  import { focusable } from "../../../focus.svelte";
  import { playMove, playSelect } from "../../../sound";
  import { settle, sheetItem } from "./sheetFocus";

  let { startRow = 2 }: { startRow?: number } = $props();

  const PRESET_ORDER: EqPreset[] = ["flat", "bass", "vocal", "treble"];
  const PRESET_NAMES: Record<EqPreset, string> = { flat: "Flat", bass: "Bass Boost", vocal: "Vocal", treble: "Treble", custom: "Custom" };
  const MAX = 12;

  let audio = $state<AudioState | null>(null);
  let eq = $state<EqState | null>(null);
  let busy = $state(false);
  let message = $state("");
  /** The band being adjusted with up and down, if any. */
  let editing = $state<number | null>(null);

  const output = $derived(audio?.outputs.find((device) => device.selected) ?? null);
  const applyGains = settle((gains: number[]) => set_equalizer_gains(gains).then((value) => {
    if (eq) eq.running = value.running;
  }).catch(report), 160);

  function report(error: unknown) {
    message = error instanceof Error ? error.message : String(error);
  }

  async function run(task: () => Promise<void>) {
    if (busy) return;
    busy = true;
    message = "";
    try {
      await task();
    } catch (error) {
      report(error);
    } finally {
      busy = false;
    }
  }

  function stepOutput(delta: number) {
    if (!audio || audio.outputs.length < 2) return;
    playSelect();
    const index = audio.outputs.findIndex((device) => device.selected);
    const next = audio.outputs[(index + delta + audio.outputs.length) % audio.outputs.length];
    void run(async () => {
      audio = await select_audio(next.id, false);
      eq = await equalizer_state();
    });
  }

  function stepPreset(delta: number) {
    if (!eq) return;
    playSelect();
    const index = PRESET_ORDER.indexOf(eq.preset);
    // From Custom, right goes to the first preset and left to the last.
    const base = index < 0 ? (delta > 0 ? -1 : 0) : index;
    const next = PRESET_ORDER[(base + delta + PRESET_ORDER.length) % PRESET_ORDER.length];
    void run(async () => { eq = await set_equalizer_preset(next); });
  }

  function setGain(band: number, gain: number) {
    if (!eq) return;
    const value = Math.max(-MAX, Math.min(MAX, Math.round(gain * 2) / 2));
    if (value === eq.gains[band]) return;
    eq.gains[band] = value;
    eq.preset = "custom";
    applyGains([...eq.gains]);
  }

  function adjust(band: number, delta: number): boolean {
    if (editing !== band || !eq) return false;
    playMove();
    setGain(band, eq.gains[band] + delta);
    return true;
  }

  /** Mouse and touch: the gain where the bar was pressed, then follows the pointer. */
  function pointerGain(event: PointerEvent, band: number) {
    const track = (event.currentTarget as HTMLElement).querySelector(".eq-track") as HTMLElement | null;
    if (!track) return;
    const update = (e: PointerEvent) => {
      const rect = track.getBoundingClientRect();
      const ratio = 1 - (e.clientY - rect.top) / rect.height;
      setGain(band, ratio * 2 * MAX - MAX);
    };
    update(event);
    const target = event.currentTarget as HTMLElement;
    target.setPointerCapture(event.pointerId);
    const move = (e: PointerEvent) => update(e);
    const up = () => {
      target.removeEventListener("pointermove", move);
      target.removeEventListener("pointerup", up);
      target.removeEventListener("pointercancel", up);
    };
    target.addEventListener("pointermove", move);
    target.addEventListener("pointerup", up);
    target.addEventListener("pointercancel", up);
  }

  function bandLabel(hz: number): string {
    return hz >= 1000 ? `${hz / 1000}k` : `${hz}`;
  }

  /** Circle while adjusting a band ends adjusting instead of closing the sheet. */
  export function back(): boolean {
    if (editing === null) return false;
    editing = null;
    return true;
  }

  onMount(() => {
    void audio_state().then((value) => (audio = value)).catch(() => (audio = null));
    void equalizer_state().then((value) => (eq = value)).catch(report);
  });
</script>

{#if audio && audio.outputs.length > 1}
  <button class="sheet-slider ps-focus" style="--focus-radius: 12px" disabled={busy} use:focusable={sheetItem("cc-sound-output", startRow, {
    onSelect: () => stepOutput(1),
    onLeft: () => { stepOutput(-1); return true; },
    onRight: () => { stepOutput(1); return true; },
  })}>
    <div class="row-between"><span>Output</span><strong class="clip">‹ {output?.name ?? "None"} ›</strong></div>
  </button>
{/if}

{#if eq?.available}
  <button class="sheet-row-btn toggle-row ps-focus" disabled={busy} use:focusable={sheetItem("cc-eq-toggle", startRow + 1, {
    onSelect: () => { playSelect(); void run(async () => { eq = await set_equalizer(!eq!.enabled); }); },
  })}>
    <span>Equalizer</span><strong class:is-on={eq.enabled}>{busy ? "…" : eq.enabled ? "On" : "Off"}</strong>
  </button>
  {#if eq.easyEffects}
    <p class="sheet-note">EasyEffects is also running. Both apply when both are on; turn one off if sound is processed twice.</p>
  {/if}
  {#if eq.enabled}
    <button class="sheet-slider ps-focus" style="--focus-radius: 12px" disabled={busy} use:focusable={sheetItem("cc-eq-preset", startRow + 2, {
      onSelect: () => stepPreset(1),
      onLeft: () => { stepPreset(-1); return true; },
      onRight: () => { stepPreset(1); return true; },
    })}>
      <div class="row-between"><span>Preset</span><strong>‹ {PRESET_NAMES[eq.preset]} ›</strong></div>
    </button>
    <div class="eq-bands" role="group" aria-label="Equalizer bands">
      {#each eq.bands as hz, band (hz)}
        <button class="eq-band ps-focus" class:is-editing={editing === band} style="--focus-radius: 10px"
          aria-label="{bandLabel(hz)} hertz, {eq.gains[band]} decibels"
          onpointerdown={(event) => pointerGain(event, band)}
          use:focusable={sheetItem(`cc-eq-band-${band}`, startRow + 3, {
            col: band,
            onSelect: () => { playSelect(); editing = editing === band ? null : band; },
            onUp: () => adjust(band, 1),
            onDown: () => adjust(band, -1),
            onLeft: () => editing !== null,
            onRight: () => editing !== null,
          })}>
          <span class="eq-gain">{eq.gains[band] > 0 ? "+" : ""}{eq.gains[band]}</span>
          <span class="eq-track">
            <span class="eq-zero"></span>
            <span class="eq-fill" style="--gain: {eq.gains[band] / MAX}"></span>
          </span>
          <span class="eq-hz">{bandLabel(hz)}</span>
        </button>
      {/each}
    </div>
    <p class="sheet-note">{editing === null ? "Select a band, then raise or lower it." : "Up and down change the level. Select or Back to finish."}</p>
  {/if}
{/if}
{#if message}<p class="sheet-note is-error" role="alert">{message}</p>{/if}

<style>
  .sheet-note { margin: 0; font-size: calc(12.5px * var(--text-scale, 1)); color: var(--text-muted); font-weight: 300; }
  .sheet-note.is-error { color: var(--ps-amber); }
  .toggle-row { display: flex; justify-content: space-between; align-items: center; }
  .toggle-row strong { font-weight: 500; color: var(--text-secondary); }
  .toggle-row strong.is-on { color: var(--ps-online); }
  .clip { max-width: 70%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .eq-bands { display: grid; grid-template-columns: repeat(10, 1fr); gap: 4px; }
  .eq-band {
    display: flex; flex-direction: column; align-items: center; gap: 6px;
    padding: 8px 0; border-radius: 10px; background: rgb(var(--fg-rgb) / 0.05);
    cursor: pointer; touch-action: none;
  }
  .eq-band:global([data-focused="true"]) { background: rgb(var(--fg-rgb) / 0.14); }
  .eq-band.is-editing { background: color-mix(in srgb, var(--accent) 30%, transparent); }
  .eq-gain, .eq-hz { font-size: calc(11px * var(--text-scale, 1)); color: var(--text-secondary); font-variant-numeric: tabular-nums; }
  .eq-track { position: relative; width: 6px; height: 120px; border-radius: 3px; background: rgb(var(--fg-rgb) / 0.12); }
  .eq-zero { position: absolute; left: -4px; right: -4px; top: 50%; height: 1px; background: rgb(var(--fg-rgb) / 0.35); }
  .eq-fill {
    position: absolute; left: 0; right: 0; border-radius: 3px; background: var(--fg);
    top: calc(50% - max(var(--gain), 0) * 50%);
    bottom: calc(50% + min(var(--gain), 0) * 50%);
  }
</style>
