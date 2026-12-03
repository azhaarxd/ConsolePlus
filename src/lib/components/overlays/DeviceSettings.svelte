<script lang="ts">
  import { onMount, tick } from "svelte";
  import * as api from "../../api";
  import { focusable, focusManager } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";

  let { kind, startRow = 1 }: { kind: "network" | "audio" | "bluetooth"; startRow?: number } = $props();
  let network = $state<api.NetworkState>();
  let bluetooth = $state<api.BluetoothDevice[]>([]);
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

  function action(id: string, row: number, onSelect: () => void, col = 0) {
    return { id, scope: "settings", zone: "settings-content", row: startRow + row - 1, col, onSelect };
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
        <button class="ps-btn ps-focus" use:focusable={action("wifi-profile-" + profile.id, 2 + index, () => void run(async () => {
          network = await api.connect_network({ kind: "saved", id: profile.id });
          message = "Wi-Fi connected";
        }))}>{profile.name} · Saved profile</button>
      {/each}
      {#each network.accessPoints as ap, index (ap.bssid)}
        {#if ap.active || (/WPA[123]/.test(ap.security) && !ap.security.includes("802.1X"))}
          <button class="ps-btn ps-focus" use:focusable={action("wifi-ap-" + ap.bssid, 2 + network.saved.length + index, () => { if (!ap.active) edit(ap); })}>
            {ap.ssid} · {ap.active ? "Connected" : ap.signal + "% · " + ap.security}
          </button>
        {/if}
      {/each}
    {/if}
  {:else if kind === "bluetooth"}
    <button class="ps-btn ps-focus" use:focusable={action("bluetooth-scan", 1, () => void run(async () => {
      bluetooth = await api.bluetooth_state(true);
      if (bluetooth.length === 0) message = "No Bluetooth input devices found. Put the controller in pairing mode and try again.";
    }))}>Discover Bluetooth controllers</button>
    {#if pairing}
      <p>{pairing}</p>
      <button class="ps-btn ps-focus" use:focusable={action("bluetooth-confirm", 2, () => void reply(true))}>Confirm pairing</button>
      <button class="ps-btn ps-focus" use:focusable={action("bluetooth-reject", 2, () => void reply(false), 1)}>Decline</button>
    {:else}
      {#each bluetooth as device, index (device.path)}
        <button class="ps-btn ps-focus" use:focusable={action("bluetooth-" + index, 2 + index, () => {
          void run(async () => {
            try { bluetooth = await api.connect_bluetooth(device.path); message = "Bluetooth device connected"; }
            finally {
              pairing = "";
              await tick();
              focusManager.focus("bluetooth-" + index);
            }
          });
        })}>{device.name} · {device.connected ? (device.wakeAllowed ? "Connected · Wake allowed" : "Connected · Configure wake") : device.paired ? "Reconnect" : "Pair"}</button>
      {/each}
    {/if}
  {:else}
    <button class="ps-btn ps-focus" use:focusable={action("audio-refresh", 1, () => void run(loadAudio))}>Refresh audio devices</button>
    {#if audio}
      {#each [audio.outputs, audio.inputs] as devices, group}
        <h3>{group === 0 ? "Audio output" : "Microphone"}</h3>
        {#each devices as device, index (device.id)}
          <button class="ps-btn ps-focus" use:focusable={action("audio-" + device.id, 2 + index + (group ? audio.outputs.length : 0),
            () => void run(() => loadAudio(api.select_audio(device.id, group === 1))))}>
            {device.name}{device.selected ? " · Selected" : ""}
          </button>
        {:else}
          <p>No devices available</p>
        {/each}
      {/each}
      {#if audio.micMuted !== null}
        <button class="ps-btn ps-focus" use:focusable={action("audio-mute", 2 + audio.outputs.length + audio.inputs.length,
          () => void run(() => loadAudio(api.mute_microphone(!audio?.micMuted))))}>
          {audio.micMuted ? "Unmute microphone" : "Mute microphone"}
        </button>
      {/if}
    {/if}
  {/if}
  <p role="status">{busy ? "Working…" : message}</p>
</section>

<style>
  section, label { display: grid; gap: .6rem; }
  input, .keyboard button { appearance: none; border: 1px solid #afcee64a; border-radius: .4rem; padding: .5rem; background: #0b1727; color: white; }
  .keyboard { display: grid; grid-template-columns: repeat(9, minmax(0, 1fr)); gap: .35rem; }
  .actions { display: flex; flex-wrap: wrap; gap: .5rem; }
  h3, p { margin: .2rem 0; }
</style>
