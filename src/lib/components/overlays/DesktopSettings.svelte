<script lang="ts">
  import { onMount, tick } from "svelte";
  import * as api from "../../api";
  import { focusManager, focusable } from "../../focus.svelte";
  import ChoiceRow from "../common/ChoiceRow.svelte";

  let { kind, scope = "settings", zone = "settings-content", startRow = 0 }: {
    kind: "apps" | "displays"; scope?: string; zone?: string;
    /** Added to every row, for pages that put other rows above these. */
    startRow?: number;
  } = $props();
  let apps = $state<api.DesktopApp[]>([]);
  let windows = $state<api.DesktopWindow[]>([]);
  let displays = $state<api.Display[]>([]);
  let selected = $state<api.Display>();
  let modeIndex = $state(0);
  let scale = $state(1);
  let x = $state(0);
  let y = $state(0);
  let ticket = $state<number>();
  let remaining = $state(15);
  let message = $state("");
  let busy = $state(false);
  let view = $state<"windows" | "apps">("windows");
  const mode = $derived(selected?.availableModes[modeIndex]);

  function place(id: string, row: number) {
    return { id: "desktop-" + id, scope, zone, row: startRow + row, col: 0 };
  }

  function action(id: string, row: number, onSelect: () => void, adjust?: (direction: number) => void, col = 0) {
    return { id: "desktop-" + id, scope, zone, row: startRow + row, col, onSelect,
      onLeft: adjust ? () => { adjust(-1); return true; } : undefined,
      onRight: adjust ? () => { adjust(1); return true; } : undefined };
  }

  async function run(task: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    message = "";
    try { await task(); }
    catch (error) { message = error instanceof Error ? error.message : String(error); }
    finally { busy = false; }
  }

  async function reload() {
    if (kind === "displays") displays = await api.displays();
    else if (view === "apps") apps = await api.desktop_apps();
    else windows = await api.desktop_windows();
  }

  onMount(() => {
    let disposed = false;
    const listener = api.listen_event("display:expired", (status) => {
      if (disposed || kind !== "displays") return;
      ticket = undefined;
      selected = undefined;
      void run(async () => { await reload(); message = status; });
    });
    void run(reload);
    return () => { disposed = true; void listener.then((stop) => stop()); };
  });

  $effect(() => {
    if (ticket === undefined) return;
    const end = Date.now() + 15000;
    const timer = setInterval(() => { remaining = Math.max(0, Math.ceil((end - Date.now()) / 1000)); }, 200);
    return () => clearInterval(timer);
  });

  function edit(display: api.Display) {
    selected = display;
    const closest = display.availableModes.findIndex((mode) => {
      const [width, height, rate] = mode.replace("Hz", "").split(/x|@/).map(Number);
      return width === display.width && height === display.height && Math.abs(rate - display.refreshRate) < .15;
    });
    modeIndex = Math.max(closest, 0);
    ({ x, y, scale } = display);
    void tick().then(() => focusManager.focus("desktop-mode"));
  }

  function nextMode(direction: number) {
    const count = selected?.availableModes.length ?? 0;
    if (count) modeIndex = (modeIndex + direction + count) % count;
  }

  function preview() {
    if (!selected || !mode) return;
    const change = { name: selected.name, mode, x, y, scale };
    void run(async () => {
      remaining = 15;
      ticket = await api.preview_display(change);
      await tick();
      focusManager.focus("desktop-revert");
    });
  }

  function finish(keep: boolean) {
    const preview = ticket;
    if (preview === undefined) return;
    void run(async () => {
      displays = await api.finish_display(preview, keep);
      ticket = undefined;
      selected = undefined;
      message = keep ? "Display settings applied" : "Previous display settings restored";
      await tick();
      focusManager.focus("desktop-refresh");
    });
  }
</script>

<section>
  {#if kind === "apps"}
    <div class="actions">
      <button class="ps-btn ps-focus" use:focusable={action("view", 1, () => {
        view = view === "windows" ? "apps" : "windows";
        void run(reload);
      })}>{view === "windows" ? "Browse installed apps" : "View open windows"}</button>
      <button class="ps-btn ps-focus" use:focusable={action("refresh", 1, () => void run(reload), undefined, 1)}>Refresh</button>
    </div>
    {#if view === "windows"}
      {#each windows as win, i (win.address)}
        <ChoiceRow label={win.title || win.class} value={win.xwayland ? "XWayland" : "Wayland"}
          focus={place("window-" + win.address, i + 2)}
          onselect={() => void run(() => api.switch_desktop_window(win.address))} />
      {:else}<p>No open windows</p>{/each}
    {:else}
      {#each apps as app, i (app.id)}
        <ChoiceRow label={app.name} focus={place("app-" + app.id, i + 2)}
          onselect={() => void run(() => api.launch_desktop_app(app.id))} />
      {:else}<p>No desktop apps found</p>{/each}
    {/if}
  {:else if ticket !== undefined}
    <p>Keep these display settings? Restoring in {remaining}s.</p>
    <div class="actions">
      <button class="ps-btn ps-focus" use:focusable={action("revert", 1, () => finish(false))}>Revert</button>
      <button class="ps-btn ps-focus" use:focusable={action("keep", 1, () => finish(true), undefined, 1)}>Keep settings</button>
    </div>
  {:else if selected}
    <button class="ps-btn ps-focus" use:focusable={action("mode", 1, () => nextMode(1), nextMode)}>{mode ?? "No advertised modes"}</button>
    <button class="ps-btn ps-focus" use:focusable={action("scale", 2, () => {}, (d) => { scale = Math.min(4, Math.max(0.5, (Math.round(scale * 4) + d) / 4)); })}>Scale · {scale}×</button>
    <button class="ps-btn ps-focus" use:focusable={action("x", 3, () => {}, (d) => { x += d * 10; })}>Horizontal position · {x}</button>
    <button class="ps-btn ps-focus" use:focusable={action("y", 4, () => {}, (d) => { y += d * 10; })}>Vertical position · {y}</button>
    <button class="ps-btn ps-focus" use:focusable={action("preview", 5, preview)}>Preview for 15 seconds</button>
    <button class="ps-btn ps-focus" use:focusable={action("cancel", 6, () => {
      selected = undefined;
      void tick().then(() => focusManager.focus("desktop-refresh"));
    })}>Cancel</button>
  {:else}
    <button class="ps-btn ps-focus" use:focusable={action("refresh", 1, () => void run(reload))}>Refresh displays</button>
    {#each displays as display, i (display.name)}
      <ChoiceRow label={display.description || display.name}
        value={`${display.width}×${display.height} at ${display.refreshRate.toFixed(1)} Hz`}
        focus={place("display-" + display.name, 2 + i)} onselect={() => edit(display)} />
    {:else}<p>No connected displays</p>{/each}
  {/if}
  <p role="status">{busy ? "Working…" : message}</p>
</section>

<style>
  section { display: grid; gap: .5rem; }
  .actions { display: flex; flex-wrap: wrap; gap: .5rem; }
  p { margin: .2rem 0; }
  section > .ps-btn { justify-self: start; }
</style>
