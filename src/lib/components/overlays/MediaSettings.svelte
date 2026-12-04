<!-- Settings > Media and Phone Remote: the controller as a TV remote in media apps, and a
     phone as a remote over the local network (paired by QR code and PIN, each phone removable).
     Rows start at `startRow`. -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../../api";
  import { deck } from "../../state/deck.svelte";
  import ChoiceRow from "../common/ChoiceRow.svelte";
  import Toggle from "../common/Toggle.svelte";

  let { startRow = 1 }: { startRow?: number } = $props();

  let remote = $state<api.RemoteState>();
  let message = $state("");
  let busy = $state(false);
  /** Counts the PIN down between refreshes. */
  let pinLeft = $state(0);

  function place(id: string, row: number, col = 0) {
    return { id, scope: "settings", zone: "settings-content", row: startRow + row, col };
  }

  async function run(task: () => Promise<api.RemoteState | void>) {
    if (busy) return;
    busy = true;
    message = "";
    try {
      const next = await task();
      if (next) show(next);
    } catch (error) {
      message = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  function show(next: api.RemoteState) {
    remote = next;
    pinLeft = next.pinSeconds ?? 0;
  }

  async function refresh() {
    try {
      show(await api.remote_state());
    } catch (error) {
      message = error instanceof Error ? error.message : String(error);
    }
  }

  onMount(() => {
    void refresh();
    const stop = api.listen_event("remote:changed", () => void refresh());
    const timer = setInterval(() => {
      if (pinLeft <= 0) return;
      pinLeft -= 1;
      if (pinLeft === 0) void refresh();
    }, 1000);
    return () => {
      clearInterval(timer);
      void stop.then((unlisten) => unlisten());
    };
  });

  const when = (iso?: string | null) => (iso ? new Date(iso).toLocaleDateString(undefined, { day: "numeric", month: "short" }) : "");
  const devices = $derived(remote?.devices ?? []);
  /** Rows after the phone remote toggle: pairing, then each phone. */
  const phoneRow = 3;
</script>

<section class="system-page" aria-busy={busy}>
  <Toggle label="Remote Mode" checked={deck.settings.remoteMode ?? true} focus={place("media-remote-mode", 0)}
    onchange={(remoteMode) => void deck.updateSettings({ remoteMode })} />
  <p class="note">
    While YouTube, Netflix, Spotify or a video is in front, the controller works like a TV remote: the D-pad and left
    stick move, Cross selects, Circle goes back, Square plays and pauses, Triangle is full screen, and L1 and R1 skip.
    The PS button brings Console+ back.
  </p>

  <h3>Phone Remote</h3>
  <Toggle label="Use a Phone as a Remote" checked={remote?.enabled ?? false} focus={place("media-phone", 1)}
    onchange={(enabled) => void run(() => api.set_phone_remote(enabled))} />
  <p class="note">
    Your phone opens a remote page from this computer, over your home network: buttons, typing, media keys and volume.
    Only phones on the same network can reach it, and only after you pair them here.
  </p>

  {#if remote?.enabled}
    {#if remote.running && remote.url}
      <div class="pairing">
        {#if remote.qrSvg}
          <!-- The QR code is drawn by Console+ from the address below. -->
          <div class="qr" aria-label="QR code for {remote.url}">{@html remote.qrSvg}</div>
        {/if}
        <div class="steps">
          <p>1. On your phone, scan the code or open <strong>{remote.url}</strong></p>
          <p>2. Choose Pair a Phone here, then enter the PIN on your phone.</p>
          {#if remote.pin && pinLeft > 0}
            <p class="pin" aria-live="polite">{remote.pin.slice(0, 3)} {remote.pin.slice(3)}</p>
            <p class="small">Valid for {Math.floor(pinLeft / 60)}:{String(pinLeft % 60).padStart(2, "0")}, and five tries.</p>
          {/if}
        </div>
      </div>
      <ChoiceRow label={remote.pin && pinLeft > 0 ? "New PIN" : "Pair a Phone"} focus={place("media-pair", 2)}
        onselect={() => void run(() => api.start_remote_pairing())} />
    {:else}
      <p class="note warn">{remote.error || "The phone remote isn't running. Check this computer is connected to a network."}</p>
    {/if}
  {/if}

  {#if devices.length}
    <h3>Paired phones</h3>
    {#each devices as device, index (device.id)}
      <ChoiceRow label={device.name} value="Remove"
        detail={`Paired ${when(device.added)}${device.lastSeen ? `, last used ${when(device.lastSeen)}` : ""}`}
        focus={place(`media-device-${index}`, phoneRow + index)}
        onselect={() => void run(() => api.remove_remote_device(device.id))} />
    {/each}
  {/if}

  {#if message}<p class="message" role="status">{message}</p>{/if}
</section>

<style>
  .system-page { display: grid; gap: 10px; }
  h3 { margin: 18px 0 2px; font-size: calc(19px * var(--text-scale, 1)); font-weight: 500; color: #b9bcc8; }
  .note { font-size: calc(17px * var(--text-scale, 1)); line-height: 1.45; color: #aeb2bf; }
  .note.warn { color: #ffd08a; }
  .message { font-size: calc(18px * var(--text-scale, 1)); color: var(--fg); }
  .pairing { display: flex; gap: 24px; align-items: center; padding: 16px; border-radius: 12px; background: #ffffff0d; }
  .qr { flex: 0 0 180px; width: 180px; height: 180px; padding: 10px; border-radius: 10px; background: #fff; }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  .steps { display: grid; gap: 8px; font-size: calc(18px * var(--text-scale, 1)); color: #d4d7e1; }
  .steps strong { color: var(--fg); word-break: break-all; }
  .pin { font-size: calc(44px * var(--text-scale, 1)); font-weight: 300; letter-spacing: 0.12em; color: var(--fg); font-variant-numeric: tabular-nums; }
  .small { font-size: calc(15px * var(--text-scale, 1)); color: #9fa3b0; }
</style>
