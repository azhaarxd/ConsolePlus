<script lang="ts">
  // Screen brightness, night light, and external monitors over DDC/CI.
  import { onMount } from "svelte";
  import {
    external_displays, light_state, set_brightness, set_external_brightness, set_night_light,
    type ExternalDisplay, type LightState,
  } from "../../../api";
  import { focusable } from "../../../focus.svelte";
  import { deck } from "../../../state/deck.svelte";
  import { playSelect } from "../../../sound";
  import { focusLoadedRow, settle, sheetItem } from "./sheetFocus";

  /** The warmth Settings > Displays remembers, shared so both turn night light on alike. */
  const NIGHT_KEY = "consoleplus.nightLightKelvin";
  const nightDefault = () => Number(localStorage.getItem(NIGHT_KEY)) || 4500;
  let light = $state<LightState | null>(null);
  let monitors = $state<ExternalDisplay[] | null>(null);
  let message = $state("");

  const nightOn = $derived(light?.nightLight != null && light.nightLight < 6500);
  const applyBrightness = settle((percent: number) => set_brightness(percent).catch(report));
  const applyNight = settle((kelvin: number | null) => set_night_light(kelvin).catch(report));
  const applyMonitor = settle(({ bus, percent }: { bus: number; percent: number }) =>
    set_external_brightness(bus, percent).catch(report));

  function report(error: unknown) {
    message = error instanceof Error ? error.message : String(error);
  }

  function stepBrightness(delta: number) {
    if (!light?.brightness) return;
    const percent = Math.max(1, Math.min(100, light.brightness.percent + delta));
    light.brightness.percent = percent;
    applyBrightness(percent);
  }

  function toggleNight() {
    if (light?.nightLight == null) return;
    playSelect();
    const kelvin = nightOn ? 6500 : nightDefault();
    light.nightLight = kelvin;
    applyNight(kelvin >= 6500 ? null : kelvin);
  }

  /** Warmer to the left. */
  function stepWarmth(delta: number) {
    if (!nightOn || light?.nightLight == null) return;
    const kelvin = Math.max(3000, Math.min(6000, light.nightLight + delta));
    light.nightLight = kelvin;
    localStorage.setItem(NIGHT_KEY, String(kelvin));
    applyNight(kelvin);
  }

  function stepMonitor(monitor: ExternalDisplay, delta: number) {
    if (monitor.percent == null) return;
    monitor.percent = Math.max(0, Math.min(100, monitor.percent + delta));
    applyMonitor({ bus: monitor.bus, percent: monitor.percent });
  }

  onMount(() => {
    void light_state().then((value) => {
      light = value;
      const first = value.brightness ? "cc-display-brightness" : value.nightLight != null ? "cc-display-night" : null;
      if (first) void focusLoadedRow(first, ["cc-display-settings"]);
    }).catch(report);
    void external_displays().then((value) => (monitors = value)).catch(() => (monitors = []));
  });

  const monitorRow = $derived(2);
  const settingsRow = $derived(monitorRow + (monitors?.length ?? 0));
</script>

{#if light === null}
  <p class="sheet-note">Reading the display…</p>
{:else}
  {#if light.brightness}
    <button class="sheet-slider ps-focus" style="--focus-radius: 12px" use:focusable={sheetItem("cc-display-brightness", 0, {
      onLeft: () => { stepBrightness(-5); return true; },
      onRight: () => { stepBrightness(5); return true; },
    })}>
      <div class="row-between"><span>Brightness</span><strong>{light.brightness.percent}%</strong></div>
      <div class="bar-track"><div class="bar-fill" style="transform: scaleX({light.brightness.percent / 100})"></div></div>
    </button>
  {/if}
  {#if light.nightLight != null}
    <button class="sheet-slider ps-focus" style="--focus-radius: 12px" use:focusable={sheetItem("cc-display-night", 1, {
      onSelect: toggleNight,
      onLeft: () => { stepWarmth(-250); return nightOn; },
      onRight: () => { stepWarmth(250); return nightOn; },
    })}>
      <div class="row-between">
        <span>Night Light</span>
        <strong>{nightOn ? `${light.nightLight} K` : "Off"}</strong>
      </div>
      {#if nightOn}
        <div class="bar-track warm"><div class="bar-fill" style="transform: scaleX({(6000 - light.nightLight!) / 3000})"></div></div>
      {/if}
    </button>
  {/if}
  {#if !light.brightness && light.nightLight == null}
    <p class="sheet-note">This screen's brightness isn't adjustable here, and night light needs hyprsunset.</p>
  {/if}
{/if}

{#if monitors === null}
  <p class="sheet-note">Looking for external monitors…</p>
{:else}
  {#each monitors as monitor, index (monitor.bus)}
    <button class="sheet-slider ps-focus" style="--focus-radius: 12px" use:focusable={sheetItem(`cc-display-monitor-${monitor.bus}`, monitorRow + index, {
      disabled: monitor.percent == null,
      onLeft: () => { stepMonitor(monitor, -5); return true; },
      onRight: () => { stepMonitor(monitor, 5); return true; },
    })}>
      <div class="row-between">
        <span>{monitor.name}</span>
        <strong>{monitor.percent == null ? "Not answering" : `${monitor.percent}%`}</strong>
      </div>
      {#if monitor.percent != null}
        <div class="bar-track"><div class="bar-fill" style="transform: scaleX({monitor.percent / 100})"></div></div>
      {/if}
    </button>
  {/each}
{/if}

{#if message}<p class="sheet-note is-error" role="alert">{message}</p>{/if}

<button class="sheet-row-btn ps-focus" style="--focus-radius: 10px" use:focusable={sheetItem("cc-display-settings", settingsRow, {
  onSelect: () => { playSelect(); deck.openOverlay("settings", { section: "displays" }); },
})}>Display Settings</button>

<style>
  .sheet-note { margin: 0; font-size: calc(13px * var(--text-scale, 1)); color: var(--text-muted); font-weight: 300; }
  .sheet-note.is-error { color: var(--ps-amber); }
  .warm .bar-fill { background: linear-gradient(90deg, #ffd9a0, #ff9f43); }
</style>
