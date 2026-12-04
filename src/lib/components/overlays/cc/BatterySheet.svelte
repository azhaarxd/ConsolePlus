<script lang="ts">
  // Battery charge and time left, and the power profile.
  import { onMount } from "svelte";
  import { battery_state, set_power_profile, type Battery } from "../../../api";
  import { focusable } from "../../../focus.svelte";
  import { deck } from "../../../state/deck.svelte";
  import { playSelect } from "../../../sound";
  import { focusLoadedRow, sheetItem } from "./sheetFocus";

  const PROFILE_NAMES: Record<string, { title: string; detail: string }> = {
    "power-saver": { title: "Power Saver", detail: "Longer battery, lower performance" },
    balanced: { title: "Balanced", detail: "The everyday setting" },
    performance: { title: "Performance", detail: "Fastest, uses more power and runs warmer" },
  };
  let battery = $state<Battery | null | undefined>(undefined);
  let message = $state("");

  function duration(seconds: number): string {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.round((seconds % 3600) / 60);
    return hours > 0 ? `${hours} h ${minutes} min` : `${minutes} min`;
  }

  const stateText = $derived.by(() => {
    if (!battery) return "";
    if (battery.state === "full") return "Fully charged";
    if (battery.state === "charging") {
      return battery.secondsLeft ? `Charging · full in ${duration(battery.secondsLeft)}` : "Charging";
    }
    if (battery.state === "discharging") {
      return battery.secondsLeft ? `${duration(battery.secondsLeft)} left` : "On battery";
    }
    return "Plugged in";
  });

  async function choose(profile: string) {
    playSelect();
    message = "";
    try {
      await set_power_profile(profile);
      await deck.refreshPowerProfiles();
    } catch (error) {
      message = error instanceof Error ? error.message : String(error);
    }
  }

  onMount(() => {
    void battery_state().then((value) => (battery = value)).catch(() => (battery = null));
    void deck.refreshPowerProfiles().then(() => {
      const active = deck.powerProfiles?.active;
      if (active) void focusLoadedRow(`cc-battery-${active}`, ["cc-battery-settings"]);
    });
  });
</script>

{#if battery}
  <div class="battery-head">
    <div class="battery-cell" aria-hidden="true"><span style="width: {battery.percent}%"></span></div>
    <div>
      <strong>{battery.percent}%</strong>
      <span>{stateText}</span>
    </div>
  </div>
{:else if battery === null}
  <p class="sheet-note">No battery: this computer runs on mains power.</p>
{/if}

{#if deck.powerProfiles}
  <div class="sheet-list">
    {#each deck.powerProfiles.available as profile, row (profile)}
      <button class="sheet-row-btn mode-row ps-focus" class:is-current={deck.powerProfiles.active === profile}
        style="--focus-radius: 10px" use:focusable={sheetItem(`cc-battery-${profile}`, row, { onSelect: () => choose(profile) })}>
        <strong>{deck.powerProfiles.active === profile ? "✓ " : ""}{PROFILE_NAMES[profile]?.title ?? profile}</strong>
        <span>{PROFILE_NAMES[profile]?.detail ?? ""}</span>
      </button>
    {/each}
  </div>
{:else}
  <p class="sheet-note">Power profiles need power-profiles-daemon.</p>
{/if}
{#if message}<p class="sheet-note is-error" role="alert">{message}</p>{/if}
<button class="sheet-row-btn ps-focus" style="--focus-radius: 10px" use:focusable={sheetItem("cc-battery-settings", 10, {
  onSelect: () => { playSelect(); deck.openOverlay("settings", { section: "power" }); },
})}>Power Settings</button>

<style>
  .battery-head { display: flex; align-items: center; gap: 16px; }
  .battery-head strong { display: block; font-size: calc(26px * var(--text-scale, 1)); font-weight: 300; color: var(--fg); }
  .battery-head span { font-size: calc(13px * var(--text-scale, 1)); color: var(--text-secondary); font-weight: 300; }
  .battery-cell {
    position: relative; width: 54px; height: 26px; border-radius: 6px;
    border: 2px solid rgb(var(--fg-rgb) / 0.7); padding: 3px;
  }
  .battery-cell::after {
    content: ""; position: absolute; right: -6px; top: 7px; width: 3px; height: 8px;
    border-radius: 0 2px 2px 0; background: rgb(var(--fg-rgb) / 0.7);
  }
  .battery-cell span { display: block; height: 100%; border-radius: 3px; background: var(--ps-online); }
  .sheet-note { margin: 0; font-size: calc(13px * var(--text-scale, 1)); color: var(--text-muted); font-weight: 300; }
  .sheet-note.is-error { color: var(--ps-amber); }
</style>
