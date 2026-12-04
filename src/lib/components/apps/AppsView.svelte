<!-- The Apps tab: every installed desktop app, with open windows, recently used apps and
     pins first. Select opens an app; Options pins or unpins it. -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import * as api from "../../api";
  import type { AppGroup, DesktopApp, DesktopWindow } from "../../api";
  import type { AppBox } from "../../types";
  import { focusManager, focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { playSelect } from "../../sound";
  import ActionHints from "../common/ActionHints.svelte";

  const GROUPS: { id: AppGroup; title: string }[] = [
    { id: "internet", title: "Internet" },
    { id: "media", title: "Media" },
    { id: "games", title: "Games" },
    { id: "productivity", title: "Productivity" },
    { id: "creative", title: "Creative" },
    { id: "utilities", title: "Utilities" },
  ];
  const COLUMNS = 8;

  let filter = $state<AppGroup | "all">("all");
  let windows = $state<DesktopWindow[]>([]);

  const groups = $derived(GROUPS.filter((group) => deck.desktopApps.some((app) => app.group === group.id)));
  const byId = $derived(new Map(deck.desktopApps.map((app) => [app.id, app])));
  const recent = $derived(
    deck.appRecent.map((id) => byId.get(id)).filter((app): app is DesktopApp => Boolean(app)).slice(0, COLUMNS),
  );
  const shown = $derived.by(() => {
    const list = filter === "all" ? deck.desktopApps : deck.desktopApps.filter((app) => app.group === filter);
    const pinned = list.filter((app) => deck.appPins.includes(app.id));
    pinned.sort((a, b) => deck.appPins.indexOf(a.id) - deck.appPins.indexOf(b.id));
    return [...pinned, ...list.filter((app) => !deck.appPins.includes(app.id))];
  });
  const focused = $derived(byId.get(deck.focusedAppId));
  /** Open Now: apps in boxes first, then other windows (outside the Console+ session). */
  const openNow = $derived.by(() => {
    const boxed = new Set(deck.appBoxes.map((box) => box.address).filter(Boolean));
    const loose = windows.filter((win) => !boxed.has(win.address) && win.class !== "consoleplus");
    return [
      ...deck.appBoxes.map((box) => ({ kind: "box" as const, key: box.unit, box })),
      ...loose.map((win) => ({ kind: "window" as const, key: win.address, win })),
    ].slice(0, 4);
  });

  function openBox(box: AppBox) {
    deck.returnToBox(box.unit);
  }

  onMount(() => {
    if (!deck.desktopAppsLoaded) void deck.loadDesktopApps();
  });

  // Open windows change while Console+ is away: list them again whenever it comes back on
  // screen or a box opens or closes.
  $effect(() => {
    if (!deck.windowRevealed) return;
    void deck.appBoxes.length;
    api.desktop_windows().then((list) => { windows = list; }).catch(() => {});
  });

  const LAYOUT_NAMES = { boxed: "In a box", full: "Full screen", left: "Snapped left", right: "Snapped right", desktop: "Desktop window" } as const;

  let view: HTMLDivElement;

  // Keep the focused tile on screen as focus moves through the grid.
  $effect(() => {
    const id = focusManager.focusedId;
    if (!id || !view) return;
    const node = view.querySelector<HTMLElement>(`[data-focus-id="${CSS.escape(id)}"]`);
    node?.scrollIntoView({ block: "nearest", behavior: deck.effectsMode === "full" ? "smooth" : "auto" });
  });

  async function setFilter(next: AppGroup | "all") {
    if (filter === next) return;
    playSelect();
    filter = next;
    await tick();
  }

  function initials(name: string): string {
    return name.split(/\s+/).map((word) => word[0]).join("").slice(0, 2).toUpperCase();
  }

  function hue(name: string): number {
    let value = 0;
    for (const char of name) value = (value * 31 + char.charCodeAt(0)) % 360;
    return value;
  }
</script>

{#snippet appIcon(app: DesktopApp)}
  {#if app.icon}
    <img class="icon" src={app.icon} alt="" loading="lazy" decoding="async" />
  {:else}
    <span class="icon fallback" style="--hue: {hue(app.name)}">{initials(app.name)}</span>
  {/if}
{/snippet}

<div class="apps-view" bind:this={view}>
  <nav class="filters" aria-label="App sections">
    {#each [{ id: "all" as const, title: "All" }, ...groups] as group, col (group.id)}
      <button
        class="chip ps-focus"
        class:is-active={filter === group.id}
        style="--focus-radius: 999px"
        use:focusable={{ id: `apps-filter-${group.id}`, scope: "main", zone: "apps", row: 0, col, upZone: "topbar", onSelect: () => void setFilter(group.id) }}
      >{group.title}</button>
    {/each}
  </nav>

  <div class="scroll">
    {#if filter === "all" && openNow.length > 0}
      <section aria-label="Open now">
        <h2>Open Now</h2>
        <div class="strip">
          {#each openNow as item, col (item.key)}
            {#if item.kind === "box"}
              <button
                class="window ps-focus"
                use:focusable={{ id: `app-box-${item.box.unit}`, scope: "main", zone: "apps", row: 1, col, onSelect: () => openBox(item.box) }}
              >
                <strong>{item.box.name}</strong>
                <span>{LAYOUT_NAMES[item.box.layout]}</span>
              </button>
            {:else}
              <button
                class="window ps-focus"
                use:focusable={{
                  id: `app-window-${item.win.address}`, scope: "main", zone: "apps", row: 1, col,
                  onSelect: () => { playSelect(); void api.switch_desktop_window(item.win.address); },
                }}
              >
                <strong>{item.win.title || item.win.class}</strong>
                <span>{item.win.class}</span>
              </button>
            {/if}
          {/each}
        </div>
      </section>
    {/if}

    {#if filter === "all" && recent.length > 0}
      <section aria-label="Recently used">
        <h2>Recently Used</h2>
        <div class="grid">
          {#each recent as app, col (app.id)}
            <button
              class="tile ps-focus"
              use:focusable={{
                id: `app-recent-${app.id}`, scope: "main", zone: "apps", row: 2, col,
                onFocus: () => { deck.focusedAppId = app.id; }, onSelect: () => { playSelect(); void deck.openDesktopApp(app); },
              }}
            >
              {@render appIcon(app)}
              <span class="name">{app.name}</span>
            </button>
          {/each}
        </div>
      </section>
    {/if}

    <section aria-label="All apps">
      <h2>{filter === "all" ? "All Apps" : groups.find((group) => group.id === filter)?.title} <small>{shown.length}</small></h2>
      {#if !deck.desktopAppsLoaded}
        <p class="note">Finding apps…</p>
      {:else if shown.length === 0}
        <p class="note">No apps found.</p>
      {/if}
      <div class="grid">
        {#each shown as app, index (app.id)}
          {@const isFocused = deck.focusedAppId === app.id}
          <button
            class="tile ps-focus"
            class:is-pinned={deck.appPins.includes(app.id)}
            use:focusable={{
              id: `app-tile-${app.id}`, scope: "main", zone: "apps",
              row: 10 + Math.floor(index / COLUMNS), col: index % COLUMNS,
              onFocus: () => { deck.focusedAppId = app.id; },
              onSelect: () => { playSelect(); void deck.openDesktopApp(app); },
            }}
            aria-describedby={isFocused ? "apps-focused-description" : undefined}
          >
            {@render appIcon(app)}
            <span class="name">{app.name}</span>
            {#if deck.appPins.includes(app.id)}<span class="pin" aria-label="Pinned">●</span>{/if}
          </button>
        {/each}
      </div>
    </section>
  </div>

  <footer class="details">
    <div class="focused-app">
      {#if focused}
        <strong>{focused.name}</strong>
        <span id="apps-focused-description">{focused.description ?? ""}</span>
      {/if}
    </div>
    {#if deck.shownBoxes.length === 0}
      <ActionHints hints={[
        { button: "cross", label: "Open" },
        { button: "options", label: deck.appPins.includes(deck.focusedAppId) ? "Unpin" : "Pin" },
        { button: "l1", label: "Media" },
      ]} />
    {/if}
  </footer>
</div>

<style>
  .apps-view {
    position: relative;
    z-index: 16;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 0 var(--safe-x);
  }

  .filters { display: flex; gap: 12px; padding: 8px 0 18px; }
  .chip {
    padding: 10px 22px;
    border-radius: var(--radius-pill);
    background: var(--bg-pill-rest);
    font-size: calc(17px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .chip.is-active { background: var(--bg-pill-focus); color: var(--fg); }

  .scroll {
    flex: 1;
    overflow-y: auto;
    scrollbar-width: none;
    padding: 6px 6px 40px;
    margin: 0 -6px;
    mask-image: linear-gradient(to bottom, transparent 0, black 10px, black calc(100% - 40px), transparent 100%);
  }
  .scroll::-webkit-scrollbar { display: none; }

  section + section { margin-top: 30px; }
  h2 { margin-bottom: 14px; font-size: calc(20px * var(--text-scale, 1)); font-weight: 400; color: var(--text-secondary); }
  h2 small { margin-left: 8px; font-size: calc(15px * var(--text-scale, 1)); color: var(--text-muted); }
  .note { color: var(--text-muted); font-size: calc(17px * var(--text-scale, 1)); font-weight: 300; }

  .grid { display: grid; grid-template-columns: repeat(8, 1fr); gap: 18px; }
  .strip { display: grid; grid-template-columns: repeat(4, 1fr); gap: 18px; }

  .tile {
    --focus-radius: var(--radius-lg);
    position: relative;
    aspect-ratio: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 16px 10px 12px;
    border-radius: var(--radius-lg);
    background: var(--bg-card);
    cursor: pointer;
  }
  .icon { width: 72px; height: 72px; object-fit: contain; }
  .fallback {
    display: grid;
    place-items: center;
    border-radius: 20px;
    background: linear-gradient(145deg, hsl(var(--hue) 55% 42%), hsl(calc(var(--hue) + 40) 50% 26%));
    font-size: calc(26px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
  }
  .name {
    max-width: 100%;
    font-size: calc(15px * var(--text-scale, 1));
    font-weight: 300;
    text-align: center;
    line-height: 1.25;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .pin { position: absolute; top: 10px; right: 12px; font-size: calc(10px * var(--text-scale, 1)); color: var(--accent); }

  .window {
    --focus-radius: var(--radius-md);
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 18px 20px;
    border-radius: var(--radius-md);
    background: var(--bg-card);
    text-align: left;
    cursor: pointer;
  }
  .window strong { font-size: calc(17px * var(--text-scale, 1)); font-weight: 400; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .window span { font-size: calc(14px * var(--text-scale, 1)); font-weight: 300; color: var(--text-muted); }

  .details {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 40px;
    min-height: 86px;
    padding-bottom: 18px;
  }
  .focused-app { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .focused-app strong { font-size: calc(22px * var(--text-scale, 1)); font-weight: 400; }
  .focused-app span { font-size: calc(16px * var(--text-scale, 1)); font-weight: 300; color: var(--text-secondary); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
