<script lang="ts">
  // Wi-Fi and Bluetooth at a glance: radios on or off, the connected network and devices.
  import { onMount } from "svelte";
  import {
    bluetooth_state, disconnect_bluetooth, disconnect_wifi, radios, set_bluetooth_power, set_wifi_radio,
    type BluetoothDevice, type Radios,
  } from "../../../api";
  import { focusable } from "../../../focus.svelte";
  import { deck } from "../../../state/deck.svelte";
  import { playSelect } from "../../../sound";
  import { focusLoadedRow, sheetItem } from "./sheetFocus";

  let radio = $state<Radios | null>(null);
  let devices = $state<BluetoothDevice[]>([]);
  let busy = $state(false);
  let message = $state("");

  const connected = $derived(devices.filter((device) => device.connected));

  async function run(task: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    message = "";
    playSelect();
    try {
      await task();
    } catch (error) {
      message = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  async function refreshDevices() {
    devices = radio?.bluetooth ? await bluetooth_state(false).catch(() => []) : [];
  }

  onMount(() => {
    void radios().then(async (value) => {
      radio = value;
      void focusLoadedRow(value.wifi !== null ? "cc-net-wifi" : "cc-net-wifi-settings");
      await refreshDevices();
    }).catch((error) => (message = String(error)));
  });

  // Rows: 0 Wi-Fi, 1 network, 2 Wi-Fi settings, 3 Bluetooth, 4.. devices, then settings.
  const deviceRow = 4;
  const bluetoothSettingsRow = $derived(deviceRow + connected.length);
</script>

{#if radio === null}
  <p class="sheet-note">Checking the radios…</p>
{:else}
  <h4 class="sheet-sub">Wi-Fi</h4>
  {#if radio.wifi === null}
    <p class="sheet-note">No Wi-Fi adapter.</p>
  {:else}
    <button class="sheet-row-btn toggle-row ps-focus" disabled={busy} use:focusable={sheetItem("cc-net-wifi", 0, {
      onSelect: () => run(async () => { radio = await set_wifi_radio(!radio!.wifi); }),
    })}>
      <span>Wi-Fi</span><strong class:is-on={radio.wifi}>{radio.wifi ? "On" : "Off"}</strong>
    </button>
    {#if radio.wifiNetwork}
      <button class="sheet-row-btn toggle-row ps-focus" disabled={busy} use:focusable={sheetItem("cc-net-disconnect", 1, {
        onSelect: () => run(async () => { radio = await disconnect_wifi(); }),
      })}>
        <span>{radio.wifiNetwork}</span><strong>Disconnect</strong>
      </button>
    {/if}
  {/if}
  <button class="sheet-row-btn ps-focus" use:focusable={sheetItem("cc-net-wifi-settings", 2, {
    onSelect: () => { playSelect(); deck.openOverlay("settings", { section: "network" }); },
  })}>Wi-Fi Networks</button>

  <h4 class="sheet-sub">Bluetooth</h4>
  {#if radio.bluetooth === null}
    <p class="sheet-note">No Bluetooth adapter.</p>
  {:else}
    <button class="sheet-row-btn toggle-row ps-focus" disabled={busy} use:focusable={sheetItem("cc-net-bluetooth", 3, {
      onSelect: () => run(async () => { radio = await set_bluetooth_power(!radio!.bluetooth); await refreshDevices(); }),
    })}>
      <span>Bluetooth</span><strong class:is-on={radio.bluetooth}>{radio.bluetooth ? "On" : "Off"}</strong>
    </button>
    {#each connected as device, index (device.path)}
      <button class="sheet-row-btn toggle-row ps-focus" disabled={busy} use:focusable={sheetItem(`cc-net-bt-${index}`, deviceRow + index, {
        onSelect: () => run(async () => { devices = await disconnect_bluetooth(device.path); }),
      })}>
        <span>{device.name}</span><strong>Disconnect</strong>
      </button>
    {/each}
  {/if}
  <button class="sheet-row-btn ps-focus" use:focusable={sheetItem("cc-net-bt-settings", bluetoothSettingsRow, {
    onSelect: () => { playSelect(); deck.openOverlay("settings", { section: "bluetooth" }); },
  })}>Bluetooth Devices</button>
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
  .toggle-row { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .toggle-row span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .toggle-row strong { font-weight: 500; color: var(--text-secondary); flex: none; }
  .toggle-row strong.is-on { color: var(--ps-online); }
</style>
