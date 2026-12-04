<!-- A plugin's widget: a sandboxed frame (scripts only, no same-origin; network only to the
     hosts the plugin declared). It is told the time and when it's selected, and may only say
     it's ready and play a sound. -->
<script lang="ts">
  import { onMount } from "svelte";
  import type { PluginManifest, PluginWidget } from "../../api";
  import { focusable, type FocusableOptions } from "../../focus.svelte";
  import { playBack, playMove, playSelect } from "../../sound";
  import { deck } from "../../state/deck.svelte";
  import { BRIDGE_API, WIDGET_CALLS, connectFrame, keepKeyboard, sendToFrame, type HostMessage } from "../../themeBridge";

  let {
    plugin,
    widget,
    url,
    focus,
    variant = "card",
  }: {
    plugin: PluginManifest;
    widget: PluginWidget;
    url: string;
    focus: Omit<FocusableOptions, "onSelect">;
    variant?: "card" | "portrait" | "strip";
  } = $props();

  let frame = $state<HTMLIFrameElement>();
  let ready = $state(false);
  let failed = $state(false);
  let loads = 0;

  function send(message: HostMessage) {
    if (!failed) sendToFrame(frame, message);
  }

  function start() {
    // A widget stays on its page: loading another one (or reloading) stops it.
    if (++loads > 1) {
      failed = true;
      return;
    }
    send({ type: "consoleplus:init", api: BRIDGE_API, kind: "widget", slot: widget.slot, clock: deck.clockText });
  }

  onMount(() => {
    if (!frame) return;
    const stopKeyboard = keepKeyboard(frame);
    const stop = connectFrame(frame, WIDGET_CALLS, (call) => {
      if (failed) return;
      if (call.call === "ready") ready = true;
      else if (call.call === "playSound") (call.sound === "move" ? playMove : call.sound === "select" ? playSelect : playBack)();
    });
    const timeout = setTimeout(() => {
      if (!ready) failed = true;
    }, 3000);
    return () => {
      stop();
      stopKeyboard();
      clearTimeout(timeout);
    };
  });

  $effect(() => {
    const clock = deck.clockText;
    if (ready) send({ type: "consoleplus:clock", clock });
  });
</script>

<div class="plugin-widget ps-focus ps-has-frame is-{variant}" style="--focus-radius: 12px" role="group"
  aria-label="{widget.title}, from {plugin.name}"
  use:focusable={{ ...focus, onSelect: () => send({ type: "consoleplus:input", button: "cross" }) }}>
  <span class="ps-focus-frame" aria-hidden="true"></span>
  <iframe bind:this={frame} src={url} title={widget.title} sandbox="allow-scripts" referrerpolicy="no-referrer"
    tabindex="-1" onload={start} class:hidden={failed}></iframe>
  {#if failed}
    <div class="failed"><strong>{widget.title}</strong><span>This widget didn't start.</span></div>
  {/if}
  <span class="label">{widget.title}</span>
</div>

<style>
  /* No overflow: hidden here, or the focus ring (outside the card) would be cut off. */
  .plugin-widget { position: relative; border-radius: 12px; background: rgb(var(--fg-rgb) / 0.06); border: 1px solid rgb(var(--fg-rgb) / 0.1); flex-shrink: 0; }
  .is-card { width: 100%; min-width: 0; height: 236px; }
  .is-portrait { width: 272px; height: 348px; }
  .is-strip { width: 100%; height: 132px; margin-bottom: 14px; }
  iframe { width: 100%; height: 100%; border: 0; border-radius: 12px; background: transparent; display: block; }
  .hidden { visibility: hidden; }
  .failed { position: absolute; inset: 0; display: grid; place-content: center; gap: 6px; text-align: center; color: var(--text-secondary); font-size: calc(15px * var(--text-scale, 1)); }
  .failed strong { color: var(--fg); font-size: calc(18px * var(--text-scale, 1)); }
  .label { position: absolute; left: 12px; bottom: 8px; font-size: calc(12px * var(--text-scale, 1)); color: rgb(var(--fg-rgb) / 0.55); pointer-events: none; }
</style>
