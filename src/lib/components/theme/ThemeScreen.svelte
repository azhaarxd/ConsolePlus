<!-- A theme's own page in place of the Home, Media or Apps screen: a sandboxed frame (scripts
     only, no same-origin, no network) that gets the console's data and, while it has focus, the
     controller's buttons; it asks for things through the bridge (themeBridge.ts). If it doesn't
     say it's ready within 3 seconds, the built-in screen comes back. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { focusable, focusManager } from "../../focus.svelte";
  import { playBack, playMove, playSelect } from "../../sound";
  import { deck } from "../../state/deck.svelte";
  import { themes, type ThemeScreenName } from "../../state/themes.svelte";
  import type { ControllerButton } from "../../types";
  import { BRIDGE_API, connectFrame, keepKeyboard, sendToFrame, type BridgeCall, type HostMessage, type ScreenData } from "../../themeBridge";

  let { screen, zone, url }: { screen: ThemeScreenName; zone: string; url: string } = $props();

  let frame = $state<HTMLIFrameElement>();
  let ready = $state(false);
  /** Set once the frame loads a second page: it gets nothing more. */
  let gone = false;
  let loads = 0;
  const focusId = $derived(`theme-screen-${screen}`);
  const focused = $derived(focusManager.focusedId === focusId);
  const tabFocusId = $derived(screen === "home" ? "top-tab-games" : `top-tab-${screen}`);

  /** What the page is told: plain copies, since frames can't receive the app's live state. */
  const data = $derived.by<ScreenData>(() => ({
    games: deck.orderedGames.map((game) => ({
      id: game.id,
      title: game.title,
      grid: game.art.grid,
      hero: game.art.hero,
      logo: game.art.logo,
      playtimeMinutes: game.playtimeMinutes,
      lastPlayed: game.lastPlayed,
      source: game.source,
    })),
    focusedGameId: deck.focusedGameId,
    apps:
      screen === "apps"
        ? deck.desktopApps.map((app) => ({ id: app.id, name: app.name, icon: app.icon ?? undefined }))
        : deck.mediaApps.map((app) => ({ id: app.id, name: app.name, icon: app.icon })),
    clock: deck.clockText,
    profileName: deck.activeProfile.name,
    nowPlaying: deck.nowPlaying
      ? { title: deck.nowPlaying.title, artist: deck.nowPlaying.artist, art: deck.nowPlaying.art, playing: deck.nowPlaying.playing }
      : null,
  }));

  function handle(call: BridgeCall) {
    switch (call.call) {
      case "ready":
        ready = true;
        return;
      case "launchGame":
        if (deck.games.some((game) => game.id === call.id)) void deck.triggerLaunchGame(call.id);
        return;
      case "launchApp": {
        const media = deck.mediaApps.find((app) => app.id === call.id);
        const desktop = deck.desktopApps.find((app) => app.id === call.id);
        if (media) void deck.triggerMediaApp(media);
        else if (desktop) void deck.openDesktopApp(desktop);
        return;
      }
      case "openOverlay":
        deck.openOverlay(call.overlay);
        return;
      case "playSound":
        if (call.sound === "move") playMove();
        else if (call.sound === "select") playSelect();
        else playBack();
        return;
      case "setFocusedGame":
        if (deck.games.some((game) => game.id === call.id)) {
          deck.focusedGameId = call.id;
          deck.focusedRibbonId = call.id;
        }
        return;
      case "leave":
        focusManager.focus(tabFocusId);
        return;
    }
  }

  function send(message: HostMessage) {
    if (!gone) sendToFrame(frame, message);
  }

  function start() {
    // A screen stays on its page. Loading another one (or reloading) counts as failing, and the
    // new page is told nothing.
    if (++loads > 1) {
      gone = true;
      themes.screenFailed(screen, "tried to leave its page");
      return;
    }
    send({ type: "consoleplus:init", api: BRIDGE_API, kind: "screen", screen, data: $state.snapshot(data) });
    send({ type: "consoleplus:focus", focused });
  }

  onMount(() => {
    if (!frame) return;
    const stop = connectFrame(frame, null, (call) => {
      if (!gone) handle(call);
    });
    const stopKeyboard = keepKeyboard(frame);
    const timeout = setTimeout(() => {
      if (!ready) themes.screenFailed(screen, "didn't start");
    }, 3000);
    // While it has focus, the page gets the controller. PS (Control Center) and L1/R1 (tabs)
    // stay with Console+, so a page can't trap you.
    const sink = (button: ControllerButton) => {
      if (!focused || gone || button === "ps" || button === "l1" || button === "r1") return false;
      send({ type: "consoleplus:input", button });
      return true;
    };
    deck.themeInputSink = sink;
    return () => {
      stop();
      stopKeyboard();
      clearTimeout(timeout);
      // Switching between two theme screens mounts the new one before this one goes.
      if (deck.themeInputSink === sink) deck.themeInputSink = null;
    };
  });

  $effect(() => {
    const snapshot = $state.snapshot(data);
    if (ready) send({ type: "consoleplus:update", data: snapshot });
  });

  $effect(() => {
    send({ type: "consoleplus:focus", focused });
  });
</script>

<div class="theme-screen" class:is-focused={focused}
  use:focusable={{ id: focusId, scope: "main", zone, row: 0, col: 0, upZone: "topbar" }}>
  <iframe bind:this={frame} src={url} title="{themes.active?.name ?? 'Theme'} screen" sandbox="allow-scripts"
    referrerpolicy="no-referrer" tabindex="-1" onload={start}></iframe>
</div>

<style>
  .theme-screen { position: absolute; inset: var(--topbar-h, 112px) 0 0 0; z-index: 16; }
  iframe { width: 100%; height: 100%; border: 0; background: transparent; color-scheme: normal; }
</style>
