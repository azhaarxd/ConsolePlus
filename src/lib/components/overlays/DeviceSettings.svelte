<script lang="ts">
  import { onMount, tick } from "svelte";
  import * as api from "../../api";
  import { focusable, focusManager } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import ChoiceRow from "../common/ChoiceRow.svelte";
  import Toggle from "../common/Toggle.svelte";

  let { kind, startRow = 1, devices = "controllers" }: {
    kind: "network" | "audio" | "bluetooth";
    startRow?: number;
    /** Bluetooth: controllers only (Accessories), or every kind of device. */
    devices?: "controllers" | "all";
  } = $props();
  const KIND_NAMES: Record<api.BluetoothKind, string> = {
    controller: "Controller", audio: "Audio", keyboard: "Keyboard", mouse: "Mouse",
    phone: "Phone", computer: "Computer", other: "Device",
  };
  /** The device whose actions are showing (every-device list only). */
  let openDevice = $state("");
  let network = $state<api.NetworkState>();
  let bluetooth = $state<api.BluetoothDevice[]>([]);
  const shownBluetooth = $derived(devices === "all" ? bluetooth : bluetooth.filter((device) => device.kind === "controller"));
  let pairing = $state("");
  let audio = $state<api.AudioState>();
  let selected = $state<api.AccessPoint>();
  let password = $state("");
  let busy = $state(false);
  let message = $state("");
  let layout = $state(0);
  const keyboards = [
    "abcdefghijklmnopqrstuvwxyz0123456789",
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
    " !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~",
  ];

  function place(id: string, row: number, col = 0) {
    return { id, scope: "settings", zone: "settings-content", row: startRow + row - 1, col };
  }

  function action(id: string, row: number, onSelect: () => void, col = 0) {
    return { ...place(id, row, col), onSelect };
  }

  async function run(task: () => Promise<void>) {
    if (busy) return;
    busy = true;
    message = "";
    try { await task(); }
    catch (error) { message = error instanceof Error ? error.message : String(error); }
    finally { busy = false; }
  }

  async function loadAudio(task = api.audio_state()) {
    audio = await task;
    deck.micMuted = audio.micMuted;
  }

  function edit(ap: api.AccessPoint) {
    selected = ap;
    password = "";
    void tick().then(() => focusManager.focus("wifi-password", { playSound: false }));
  }

  async function join() {
    if (!selected) return;
    const bssid = selected.bssid;
    const secret = password;
    await run(async () => {
      network = await api.connect_network({ kind: "personal", bssid, password: secret });
      selected = undefined;
      message = "Wi-Fi connected";
      await tick();
      focusManager.focus("wifi-scan", { playSound: false });
    });
    password = "";
  }

  onMount(() => {
    let disposed = false;
    const listener = api.listen_event("bluetooth:confirm", (prompt) => {
      if (disposed || kind !== "bluetooth") return;
      pairing = prompt;
      void tick().then(() => focusManager.focus("bluetooth-confirm"));
    });
    void run(async () => {
      if (kind === "network") network = await api.network_state(false);
      else if (kind === "audio") await loadAudio();
      else bluetooth = await api.bluetooth_state(false);
    });
    return () => {
      disposed = true;
      void listener.then((stop) => stop());
      if (kind === "bluetooth" && pairing) void api.confirm_bluetooth(false).catch(() => {});
    };
  });

  async function reply(allow: boolean) {
    try { await api.confirm_bluetooth(allow); pairing = ""; }
    catch (error) { message = String(error); }
  }
</script>

<section aria-label={kind === "network" ? "Wi-Fi" : kind === "audio" ? "Audio devices" : "Bluetooth controllers"}>
  {#if kind === "network"}
    <button class="ps-btn ps-focus" use:focusable={action("wifi-scan", 1, () => void run(async () => { network = await api.network_state(true); }))}>Scan for Wi-Fi</button>
    {#if selected}
      <label>
        Password for {selected.ssid}
        <input id="wifi-password" type="password" autocomplete="off" bind:value={password}
          use:focusable={action("wifi-password", 2, () => focusManager.focus("wifi-key-0"))}
          onkeydown={(event) => { if (event.key === "Enter") { event.stopPropagation(); void join(); } }} />
      </label>
      <div class="keyboard">
        {#each Array.from(keyboards[layout]) as key, index}
          <button class="ps-focus" use:focusable={action("wifi-key-" + index, 3 + Math.floor(index / 9),
            () => { password += key; }, index % 9)}>{key === " " ? "Space" : key}</button>
        {/each}
      </div>
      <div class="actions">
        <button class="ps-btn ps-focus" use:focusable={action("wifi-layout", 8, () => { layout = (layout + 1) % keyboards.length; })}>{["Uppercase", "Symbols", "Lowercase"][layout]}</button>
        <button class="ps-btn ps-focus" use:focusable={action("wifi-delete", 8, () => { password = Array.from(password).slice(0, -1).join(""); }, 1)}>Delete</button>
        <button class="ps-btn ps-focus" use:focusable={action("wifi-join", 8, join, 2)}>Connect</button>
        <button class="ps-btn ps-focus" use:focusable={action("wifi-cancel", 8, () => {
          selected = undefined;
          password = "";
          void tick().then(() => focusManager.focus("wifi-scan"));
        }, 3)}>Cancel</button>
      </div>
    {:else if network}
      {#each network.saved as profile, index (profile.id)}
        <ChoiceRow label={profile.name} value="Saved profile" focus={place("wifi-profile-" + profile.id, 2 + index)}
          onselect={() => void run(async () => {
            network = await api.connect_network({ kind: "saved", id: profile.id });
            message = "Wi-Fi connected";
          })} />
      {/each}
      {#each network.accessPoints as ap, index (ap.bssid)}
        {#if ap.active || (/WPA[123]/.test(ap.security) && !ap.security.includes("802.1X"))}
          <ChoiceRow label={ap.ssid} selected={ap.active} value={ap.active ? "Connected" : ap.signal + "%"}
            detail={ap.active ? undefined : ap.security}
            focus={place("wifi-ap-" + ap.bssid, 2 + network.saved.length + index)}
            onselect={() => { if (!ap.active) edit(ap); }} />
        {/if}
      {/each}
    {/if}
  {:else if kind === "bluetooth"}
    <button class="ps-btn ps-focus" use:focusable={action("bluetooth-scan", 1, () => void run(async () => {
      bluetooth = await api.bluetooth_state(true);
      if (shownBluetooth.length === 0) {
        message = devices === "all"
          ? "No Bluetooth devices found. Put the device in pairing mode and try again."
          : "No Bluetooth controllers found. Put the controller in pairing mode and try again.";
      }
    }))}>{devices === "all" ? "Discover Bluetooth devices" : "Discover Bluetooth controllers"}</button>
    {#if pairing}
      <p>{pairing}</p>
      <button class="ps-btn ps-focus" use:focusable={action("bluetooth-confirm", 2, () => void reply(true))}>Confirm pairing</button>
      <button class="ps-btn ps-focus" use:focusable={action("bluetooth-reject", 2, () => void reply(false), 1)}>Decline</button>
    {:else}
      {#each shownBluetooth as device, index (device.path)}
        {#if devices === "all"}
          <ChoiceRow label={device.name} selected={device.connected}
            value={device.connected ? "Connected" : device.paired ? "Paired" : "Not paired"}
            detail={KIND_NAMES[device.kind]}
            focus={place("bluetooth-" + index, 2 + index)}
            onselect={() => { openDevice = openDevice === device.path ? "" : device.path; }} />
          {#if openDevice === device.path}
            <div class="device-actions">
              {#if device.connected}
                <button class="ps-btn ps-focus" use:focusable={action("bluetooth-disconnect-" + index, 2 + index, () => void run(async () => {
                  bluetooth = await api.disconnect_bluetooth(device.path);
                  message = `${device.name} disconnected`;
                }), 1)}>Disconnect</button>
              {:else}
                <button class="ps-btn ps-focus" use:focusable={action("bluetooth-connect-" + index, 2 + index, () => void run(async () => {
                  try { bluetooth = await api.connect_bluetooth(device.path); message = `${device.name} connected`; }
                  finally { pairing = ""; }
                }), 1)}>{device.paired ? "Connect" : "Pair"}</button>
              {/if}
              {#if device.paired}
                <button class="ps-btn is-danger ps-focus" use:focusable={action("bluetooth-forget-" + index, 2 + index, () => void run(async () => {
                  bluetooth = await api.forget_bluetooth(device.path);
                  openDevice = "";
                  message = `${device.name} forgotten`;
                  await tick();
                  focusManager.focus("bluetooth-scan");
                }), 2)}>Forget</button>
              {/if}
            </div>
          {/if}
        {:else}
          <ChoiceRow label={device.name} selected={device.connected}
            value={device.connected ? "Connected" : device.paired ? "Reconnect" : "Pair"}
            detail={device.connected ? (device.wakeAllowed ? "Wake allowed" : "Select to configure wake") : undefined}
            focus={place("bluetooth-" + index, 2 + index)}
            onselect={() => void run(async () => {
              try { bluetooth = await api.connect_bluetooth(device.path); message = "Bluetooth device connected"; }
              finally {
                pairing = "";
                await tick();
                focusManager.focus("bluetooth-" + index);
              }
            })} />
        {/if}
      {/each}
    {/if}
  {:else}
    <button class="ps-btn ps-focus" use:focusable={action("audio-refresh", 1, () => void run(loadAudio))}>Refresh audio devices</button>
    {#if audio}
      {#each [audio.outputs, audio.inputs] as devices, group}
        <h3>{group === 0 ? "Audio output" : "Microphone"}</h3>
        {#each devices as device, index (device.id)}
          <ChoiceRow label={device.name} selected={device.selected} value={device.selected ? "Selected" : undefined}
            focus={place("audio-" + device.id, 2 + index + (group ? audio.outputs.length : 0))}
            onselect={() => void run(() => loadAudio(api.select_audio(device.id, group === 1)))} />
        {:else}
          <p>No devices available</p>
        {/each}
      {/each}
      {#if audio.micMuted !== null}
        <Toggle label="Mute Microphone" checked={audio.micMuted}
          focus={place("audio-mute", 2 + audio.outputs.length + audio.inputs.length)}
          onchange={(muted) => void run(() => loadAudio(api.mute_microphone(muted)))} />
      {/if}
    {/if}
  {/if}
  <p role="status">{busy ? "Working…" : message}</p>
</section>

<style>
  section, label { display: grid; gap: .6rem; }
  input, .keyboard button { appearance: none; border: 1px solid #afcee64a; border-radius: .4rem; padding: .5rem; background: #0b1727; color: var(--fg); }
  .keyboard { display: grid; grid-template-columns: repeat(9, minmax(0, 1fr)); gap: .35rem; }
  .actions { display: flex; flex-wrap: wrap; gap: .5rem; }
  h3, p { margin: .2rem 0; }
  h3 { margin-top: .6rem; font-size: 13.5px; font-weight: 300; color: var(--text-secondary); }
  .ps-btn { justify-self: start; }
  .device-actions { display: flex; gap: 10px; padding: 0 0 6px 18px; }
</style>
