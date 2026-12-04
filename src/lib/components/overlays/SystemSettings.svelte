<!-- Settings pages for the system itself. Rows start at `startRow`, after the page's own
     back button. Long choices (time zones, keyboard layouts, default apps) open a picker
     list in place of the page. -->
<script module lang="ts">
  export type SystemPage =
    | "about" | "storage" | "power" | "light" | "datetime" | "input" | "defaults" | "notifications" | "modes"
    | "accessibility";
</script>

<script lang="ts">
  import { onMount, tick } from "svelte";
  import * as api from "../../api";
  import { focusManager, focusable } from "../../focus.svelte";
  import { deck, MODES } from "../../state/deck.svelte";
  import type { ConsoleMode } from "../../types";
  import ChoiceRow from "../common/ChoiceRow.svelte";
  import Slider from "../common/Slider.svelte";
  import Toggle from "../common/Toggle.svelte";

  let { kind, startRow = 1 }: { kind: SystemPage; startRow?: number } = $props();

  let about = $state<api.AboutSystem>();
  let storage = $state<api.StorageUsage>();
  let battery = $state<api.Battery | null>(null);
  let light = $state<api.LightState>();
  let dateTime = $state<api.DateTimeState>();
  let zones = $state<string[]>([]);
  let roles = $state<api.DefaultAppRole[]>([]);
  let input = $state<api.InputState>();
  let desktop = $state<api.DesktopModeState>();
  let message = $state("");
  let busy = $state(false);
  let loaded = $state(false);

  type Picker = { title: string; options: { id: string; label: string }[]; current?: string; pick: (id: string) => void };
  /** Open pickers, innermost last, each with the row to focus when it closes. */
  let pickers = $state<(Picker & { returnTo: string })[]>([]);
  const picker = $derived(pickers.at(-1));

  const NIGHT_KEY = "consoleplus.nightLightKelvin";
  let warmth = $state(Number(localStorage.getItem(NIGHT_KEY)) || 4500);
  const nightOn = $derived((light?.nightLight ?? 6500) < 6500);

  const EFFECT_NAMES = { system: "Automatic", full: "Full", reduced: "Reduced", off: "Off" } as const;
  function cycleEffects() {
    if (deck.settings.lightweight) return;
    const order = ["system", "full", "reduced", "off"] as const;
    const current = deck.settings.effects ?? "system";
    void deck.updateSettings({ effects: order[(order.indexOf(current) + 1) % order.length] });
  }

  const POWER_NAMES: Record<string, string> = { "power-saver": "Power Saver", balanced: "Balanced", performance: "Performance" };
  const MODE_ORDER: ConsoleMode[] = ["gaming", "entertainment", "productivity"];

  function place(id: string, row: number, col = 0) {
    return { id, scope: "settings", zone: "settings-content", row: startRow + row, col };
  }

  async function run(task: () => Promise<void>, done?: string) {
    if (busy) return;
    busy = true;
    message = "";
    try {
      await task();
      if (done) message = done;
    } catch (error) {
      message = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  async function load() {
    try {
      if (kind === "about") about = await api.about_system();
      else if (kind === "storage") storage = await api.storage_usage();
      else if (kind === "power") {
        battery = await api.battery_state();
        await deck.refreshPowerProfiles();
      } else if (kind === "light") light = await api.light_state();
      else if (kind === "datetime") dateTime = await api.date_time();
      else if (kind === "defaults") roles = await api.default_apps();
      else if (kind === "input") input = await api.input_settings();
      else if (kind === "modes" && deck.consoleSession) desktop = await api.desktop_mode_state();
    } catch (error) {
      message = error instanceof Error ? error.message : String(error);
    } finally {
      loaded = true;
    }
  }

  onMount(() => { void load(); });

  async function openPicker(next: Picker, from: string) {
    pickers = [...pickers, { ...next, returnTo: from }];
    await tick();
    const current = next.current ? `picker-${next.current}` : undefined;
    if (!current || !focusManager.focus(current, { playSound: false })) focusManager.focus("picker-back", { playSound: false });
  }

  /** Closes the innermost picker, or with `all`, every picker back to the page. */
  async function closePicker(all = false) {
    const target = all ? pickers[0] : pickers.at(-1);
    if (!target) return;
    pickers = all ? [] : pickers.slice(0, -1);
    await tick();
    focusManager.focus(target.returnTo, { playSound: false });
  }

  /** Circle: steps out of an open picker. False when there's none, so the page closes. */
  export function back(): boolean {
    if (pickers.length === 0) return false;
    void closePicker();
    return true;
  }

  function bytes(value: number): string {
    const units = ["B", "KB", "MB", "GB", "TB"];
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) { value /= 1024; unit++; }
    return `${value.toFixed(value >= 100 || unit === 0 ? 0 : 1)} ${units[unit]}`;
  }

  function duration(seconds: number): string {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    return hours ? `${hours} h ${minutes} min` : `${minutes} min`;
  }

  function zoneLabel(zone: string): string {
    return zone.split("/").slice(1).join(" / ").replaceAll("_", " ") || zone;
  }

  async function pickTimezone() {
    if (zones.length === 0) zones = await api.timezones();
    const regions = [...new Set(zones.map((zone) => zone.includes("/") ? zone.split("/")[0] : "Other"))].sort();
    const currentRegion = dateTime?.timezone.split("/")[0];
    void openPicker({
      title: "Region",
      current: currentRegion,
      options: regions.map((region) => ({ id: region, label: region })),
      pick: (region) => {
        const inRegion = zones.filter((zone) => region === "Other" ? !zone.includes("/") : zone.startsWith(`${region}/`));
        void openPicker({
          title: region,
          current: dateTime?.timezone,
          options: inRegion.map((zone) => ({ id: zone, label: region === "Other" ? zone : zoneLabel(zone) })),
          pick: (zone) => void run(async () => {
            await api.set_timezone(zone);
            dateTime = await api.date_time();
            await closePicker(true);
          }, "Time zone changed"),
        }, `picker-${region}`);
      },
    }, "sys-timezone");
  }

  async function saveInput(patch: Partial<api.InputSettings>) {
    if (!input) return;
    const settings = { ...input.settings, ...patch };
    await run(async () => {
      await api.save_input_settings(settings);
      if (input) input = { ...input, settings };
    }, input.live ? undefined : "Saved for the Console+ session");
  }

  async function setNight(on: boolean, kelvin = warmth) {
    await run(async () => {
      await api.set_night_light(on ? kelvin : null);
      light = await api.light_state();
    });
  }

  function clearNotifications() {
    deck.notificationHistory = [];
    deck.desktopNotifications = [];
    message = "Notifications cleared";
  }
</script>

{#snippet fact(label: string, value: string)}
  <div class="fact"><span>{label}</span><strong>{value}</strong></div>
{/snippet}

<section class="system-page" aria-busy={busy}>
  {#if picker}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("picker-back", 0), onSelect: () => void closePicker() }}>‹ {picker.title}</button>
    <div class="picker">
      {#each picker.options as option, index (option.id)}
        <ChoiceRow label={option.label} selected={option.id === picker.current}
          focus={place(`picker-${option.id}`, 1 + index)} onselect={() => picker?.pick(option.id)} />
      {/each}
    </div>
  {:else if !loaded}
    <p class="note">Loading…</p>
  {:else if kind === "about" && about}
    <div class="facts">
      {@render fact("Console+", about.version)}
      {@render fact("Operating system", about.os)}
      {@render fact("Kernel", about.kernel)}
      {#if about.compositor}{@render fact("Compositor", about.compositor)}{/if}
      {@render fact("Device name", about.hostname)}
      {@render fact("Processor", `${about.cpu} (${about.cores} threads)`)}
      {#each about.gpus as gpu, index (gpu)}
        {@render fact(index === 0 ? "Graphics" : "", gpu)}
      {/each}
      {@render fact("Memory", bytes(about.memoryBytes))}
      {@render fact("Up for", duration(about.uptimeSeconds))}
    </div>
  {:else if kind === "storage" && storage}
    {#each storage.volumes as volume (volume.mount)}
      <div class="volume">
        <div class="fact"><span>{volume.mount === "/" ? "System storage" : volume.mount}</span>
          <strong>{bytes(volume.available)} free of {bytes(volume.size)}</strong></div>
        <div class="bar" role="meter" aria-valuemin="0" aria-valuemax={volume.size} aria-valuenow={volume.used}
          aria-label="{volume.mount} used"><div class="bar-fill" style="width: {(volume.used / Math.max(1, volume.size)) * 100}%"></div></div>
      </div>
    {/each}
    <div class="facts">
      {@render fact("Console+ (artwork, library and caches)", bytes(storage.consoleplusBytes))}
    </div>
  {:else if kind === "power"}
    <div class="facts">
      {#if battery}
        {@render fact("Battery", `${battery.percent}%`)}
        {@render fact("Status", battery.state === "charging" ? "Charging" : battery.state === "full" ? "Fully charged" : battery.state === "discharging" ? "On battery" : "Plugged in")}
        {#if battery.secondsLeft}
          {@render fact(battery.state === "charging" ? "Full in" : "Time left", duration(battery.secondsLeft))}
        {/if}
      {:else}
        {@render fact("Power source", "Mains power")}
      {/if}
    </div>
    {#if deck.powerProfiles}
      <h3>Power profile</h3>
      {#each deck.powerProfiles.available as profile, index (profile)}
        <ChoiceRow label={POWER_NAMES[profile] ?? profile} selected={deck.powerProfiles.active === profile}
          focus={place(`sys-power-${profile}`, index)}
          onselect={() => void run(async () => { await api.set_power_profile(profile); await deck.refreshPowerProfiles(); })} />
      {/each}
    {:else}
      <p class="note">Power profiles need power-profiles-daemon.</p>
    {/if}
  {:else if kind === "light" && light}
    {#if light.brightness}
      <Slider label="Brightness" value={light.brightness.percent} min={5} max={100} step={5}
        format={(value) => `${value}%`} focus={place("sys-brightness", 0)}
        onchange={(value) => void run(async () => {
          await api.set_brightness(value);
          if (light?.brightness) light = { ...light, brightness: { ...light.brightness, percent: value } };
        })} />
    {/if}
    {#if light.nightLight !== null}
      <Toggle label="Night Light" checked={nightOn} focus={place("sys-night", 1)} onchange={(on) => void setNight(on)} />
      {#if nightOn}
        <Slider label="Warmth" value={6500 - warmth} min={500} max={3500} step={250}
          format={(value) => `${6500 - value} K`} focus={place("sys-warmth", 2)}
          onchange={(value) => {
            warmth = 6500 - value;
            localStorage.setItem(NIGHT_KEY, String(warmth));
            void setNight(true, warmth);
          }} />
      {/if}
    {/if}
    {#if !light.brightness && light.nightLight === null}
      <p class="note">This display has no brightness control here, and night light needs hyprsunset.</p>
    {/if}
  {:else if kind === "datetime" && dateTime}
    <div class="facts">
      {@render fact("Time", new Date().toLocaleString([], { dateStyle: "full", timeStyle: "short" }))}
    </div>
    <ChoiceRow label="Time Zone" value={dateTime.timezone.replaceAll("_", " ")} focus={place("sys-timezone", 0)}
      onselect={() => void run(pickTimezone)} />
    {#if dateTime.canNtp}
      <Toggle label="Set Time Automatically" checked={dateTime.ntp} focus={place("sys-ntp", 1)}
        onchange={(on) => void run(async () => { await api.set_ntp(on); dateTime = await api.date_time(); })} />
    {/if}
    <p class="note">Changing these asks for your password.</p>
  {:else if kind === "input" && input}
    {@const settings = input.settings}
    {#if !input.live}
      <p class="note">These apply in the Console+ session. Your desktop keeps its own settings.</p>
    {/if}
    <h3>Keyboard</h3>
    <ChoiceRow label="Layout" value={input.layouts.find((layout) => layout.id === settings.kbLayout)?.name ?? settings.kbLayout}
      focus={place("sys-kb-layout", 0)}
      onselect={() => input && void openPicker({
        title: "Keyboard Layout",
        current: settings.kbLayout,
        options: input.layouts.map((layout) => ({ id: layout.id, label: layout.name })),
        pick: (id) => void saveInput({ kbLayout: id, kbVariant: "" }).then(() => closePicker(true)),
      }, "sys-kb-layout")} />
    <Slider label="Key Repeat Delay" value={settings.repeatDelay} min={200} max={1000} step={50}
      format={(value) => `${value} ms`} focus={place("sys-kb-delay", 1)} onchange={(value) => void saveInput({ repeatDelay: value })} />
    <Slider label="Key Repeat Rate" value={settings.repeatRate} min={5} max={60} step={5}
      format={(value) => `${value}/s`} focus={place("sys-kb-rate", 2)} onchange={(value) => void saveInput({ repeatRate: value })} />
    <h3>Mouse</h3>
    <Slider label="Pointer Speed" value={Math.round(settings.sensitivity * 10)} min={-10} max={10} step={1}
      format={(value) => value === 0 ? "Default" : value > 0 ? `+${value}` : `${value}`}
      focus={place("sys-mouse-speed", 3)} onchange={(value) => void saveInput({ sensitivity: value / 10 })} />
    <Toggle label="Natural Scrolling" checked={settings.naturalScroll} focus={place("sys-mouse-natural", 4)}
      onchange={(on) => void saveInput({ naturalScroll: on })} />
    <h3>Touchpad</h3>
    <Toggle label="Tap to Click" checked={settings.tapToClick} focus={place("sys-tp-tap", 5)}
      onchange={(on) => void saveInput({ tapToClick: on })} />
    <Toggle label="Natural Scrolling" checked={settings.touchpadNaturalScroll} focus={place("sys-tp-natural", 6)}
      onchange={(on) => void saveInput({ touchpadNaturalScroll: on })} />
    <Toggle label="Ignore While Typing" checked={settings.disableWhileTyping} focus={place("sys-tp-typing", 7)}
      onchange={(on) => void saveInput({ disableWhileTyping: on })} />
  {:else if kind === "defaults"}
    {#each roles as role, index (role.id)}
      <ChoiceRow label={role.title}
        value={role.options.find((option) => option.id === role.current)?.name ?? (role.options.length ? "Not set" : "No apps")}
        focus={place(`sys-default-${role.id}`, index)}
        onselect={() => {
          if (role.options.length === 0) return;
          void openPicker({
            title: role.title,
            current: role.current ?? undefined,
            options: role.options.map((option) => ({ id: option.id, label: option.name })),
            pick: (app) => void run(async () => {
              await api.set_default_app(role.id, app);
              roles = await api.default_apps();
              await closePicker(true);
            }, `${role.title} changed`),
          }, `sys-default-${role.id}`);
        }} />
    {/each}
  {:else if kind === "notifications"}
    <Toggle label="Do Not Disturb" checked={deck.doNotDisturb} focus={place("sys-dnd", 0)} onchange={() => deck.toggleDoNotDisturb()} />
    <div class="facts">
      {@render fact("In the Control Center", `${deck.notificationHistory.length + deck.desktopNotifications.length}`)}
    </div>
    <button class="ps-btn ps-focus" use:focusable={{ ...place("sys-notif-clear", 1), onSelect: clearNotifications }}>Clear All Notifications</button>
  {:else if kind === "modes"}
    {#each MODE_ORDER as mode, index (mode)}
      <ChoiceRow label={MODES[mode].title} detail={MODES[mode].detail} selected={deck.mode === mode}
        focus={place(`sys-mode-${mode}`, index)} onselect={() => void deck.setMode(mode)} />
    {/each}
    <h3>For older computers</h3>
    <Toggle label="Lightweight Mode" checked={Boolean(deck.settings.lightweight)} focus={place("sys-lightweight", 3)}
      onchange={(lightweight) => {
        void deck.updateSettings({ lightweight }).then((saved) => {
          if (saved) message = "Effects and background blur change now. Drawing without GPU compositing starts the next time Console+ starts.";
        });
      }} />
    <p class="note">Turns off effects and the blur behind panels, loads music only when it plays and checks the system less often.</p>
    {#if desktop}
      <h3>Desktop mode</h3>
      {#if !desktop.available && !desktop.active}
        <p class="note">{desktop.reason}</p>
      {:else}
        <ChoiceRow label={desktop.active ? "Return to Console Mode" : "Start Desktop Mode"}
          detail="Your own Hyprland setup (binds, bar, wallpaper) in this session. Also in Power."
          focus={place("sys-desktop-mode", 4)} onselect={() => void deck.toggleDesktopMode()} />
        {#if desktop.components.length === 0}
          <p class="note">The startup apps in your Hyprland config are listed here after desktop mode first starts. Ones this session already runs, and Console+ itself, start off.</p>
        {:else}
          <p class="note">Startup apps from your Hyprland config. Changes apply the next time desktop mode starts.</p>
          {#each desktop.components as component, index (component.command)}
            <Toggle label={component.command} checked={component.enabled} focus={place(`sys-desktop-app-${index}`, 5 + index)}
              onchange={(enabled) => void run(async () => {
                desktop = { ...desktop!, components: await api.set_desktop_component(component.command, enabled) };
              })} />
          {/each}
        {/if}
      {/if}
    {/if}
  {:else if kind === "accessibility"}
    <Slider label="Text Size" value={deck.settings.textScale ?? 100} min={100} max={150} step={10}
      focus={place("sys-text-size", 0)}
      onchange={(textScale) => void deck.updateSettings({ textScale })}
      onselect={() => void deck.updateSettings({ textScale: (deck.settings.textScale ?? 100) >= 150 ? 100 : (deck.settings.textScale ?? 100) + 10 })} />
    <Toggle label="High Contrast" checked={Boolean(deck.settings.highContrast)} focus={place("sys-contrast", 1)}
      onchange={(highContrast) => void deck.updateSettings({ highContrast })} />
    <ChoiceRow label="Motion and Effects" value={deck.settings.lightweight ? "Off" : EFFECT_NAMES[deck.settings.effects ?? "system"]}
      detail={deck.settings.lightweight ? "Off while Lightweight Mode is on (Settings > Modes)" : deck.settings.effects === "system" || !deck.settings.effects ? `Following the system: ${deck.effectsMode === "full" ? "full" : "reduced"} motion` : undefined}
      focus={place("sys-motion", 2)} onselect={cycleEffects} />
    <p class="note">Button prompts and which face button confirms are in Accessories.</p>
  {/if}

  {#if message}<p class="message" role="status">{message}</p>{/if}
</section>

<style>
  .system-page { display: flex; flex-direction: column; gap: 10px; }
  h3 { margin-top: 14px; font-size: calc(15px * var(--text-scale, 1)); font-weight: 400; color: var(--text-muted); }
  .note { font-size: calc(15px * var(--text-scale, 1)); font-weight: 300; color: var(--text-muted); line-height: 1.45; }
  .message { font-size: calc(15px * var(--text-scale, 1)); color: var(--text-secondary); }

  .facts {
    display: flex;
    flex-direction: column;
    border-radius: var(--radius-md);
    background: rgb(var(--fg-rgb) / 0.05);
    padding: 6px 18px;
  }
  .fact {
    display: flex;
    justify-content: space-between;
    gap: 24px;
    padding: 10px 0;
    font-size: calc(16px * var(--text-scale, 1));
  }
  .facts .fact + .fact { border-top: 1px solid rgb(var(--fg-rgb) / 0.06); }
  .fact span { color: var(--text-secondary); font-weight: 300; }
  .fact strong { font-weight: 400; text-align: right; }

  .volume { display: flex; flex-direction: column; gap: 8px; padding: 4px 0 10px; }
  .bar { height: 10px; border-radius: var(--radius-pill); background: rgb(var(--fg-rgb) / 0.1); overflow: hidden; }
  .bar-fill { height: 100%; border-radius: inherit; background: var(--accent); }

  .picker { display: flex; flex-direction: column; gap: 2px; }
</style>
