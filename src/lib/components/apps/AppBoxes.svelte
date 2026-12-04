<!-- Desktop apps in boxes: the dimmed Home and frame(s) the apps' windows float over, and the
     box menu. Each frame reports its opening to the backend, which places the window there;
     the opening itself only shows through while the app is starting or the menu is up. -->
<script lang="ts">
  import { fade } from "svelte/transition";
  import * as api from "../../api";
  import type { AppBox, BoxLayout } from "../../types";
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import ActionHints from "../common/ActionHints.svelte";

  const motionMs = $derived(deck.effectsMode === "off" ? 0 : 180);
  const byUnit = $derived(new Map(deck.appBoxes.map((box) => [box.unit, box])));
  const shown = $derived(deck.shownBoxes.map((unit) => byUnit.get(unit)).filter((box): box is AppBox => Boolean(box)));
  const active = $derived(shown[0]);
  /** Frames in screen order: left before right. */
  const framed = $derived(
    shown.filter((box) => box.layout !== "full" && box.layout !== "desktop")
      .sort((a, b) => Number(a.layout === "right") - Number(b.layout === "right")),
  );
  /** One box snapped to a side, nothing beside it yet. */
  const emptySide = $derived(
    shown.length === 1 && active && (active.layout === "left" || active.layout === "right")
      ? (active.layout === "left" ? "right" : "left") : null,
  );
  const others = $derived(deck.appBoxes.filter((box) => !deck.shownBoxes.includes(box.unit)));

  /** Reports where the frame's opening is, in window pixels, whenever it moves or resizes. */
  function opening(node: HTMLElement, layout: BoxLayout) {
    let last = "";
    const report = () => {
      const r = node.getBoundingClientRect();
      const frame = { x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) };
      const key = `${layout}:${frame.x},${frame.y},${frame.width},${frame.height}`;
      if (key === last || frame.width < 120 || frame.height < 80) return;
      last = key;
      void api.set_app_box_frame(layout, frame).catch((error) => console.warn("Console+: app frame", error));
    };
    const observer = new ResizeObserver(report);
    observer.observe(node);
    window.addEventListener("resize", report);
    requestAnimationFrame(report);
    return {
      update(next: BoxLayout) { layout = next; last = ""; report(); },
      destroy() { observer.disconnect(); window.removeEventListener("resize", report); },
    };
  }

  // A click on the frame focuses the shell, and the shell covers the app once it has focus:
  // treat that as asking for the menu. Only a change of focus counts, so the shell keeping
  // focus while an app starts doesn't open it.
  $effect(() => {
    const onFocus = () => {
      if (active?.address && !deck.boxMenuOpen) deck.openBoxMenu();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  });

  function initials(name: string): string {
    return name.split(/\s+/).map((word) => word[0]).join("").slice(0, 2).toUpperCase();
  }

  type MenuItem = { id: string; label: string; detail?: string; danger?: boolean; run: () => void };
  const menu = $derived.by((): MenuItem[] => {
    if (!active) return [];
    const unit = active.unit;
    const items: MenuItem[] = [
      { id: "box-menu-return", label: `Return to ${active.name}`, run: () => deck.returnToBox(unit) },
      { id: "box-menu-keyboard", label: "Keyboard", detail: `Type into ${active.name}`, run: () => deck.openAppKeyboard(unit) },
    ];
    if (active.layout !== "full") items.push({ id: "box-menu-full", label: "Full Screen", run: () => deck.setBoxLayout(unit, "full") });
    if (active.layout !== "boxed") items.push({ id: "box-menu-boxed", label: "Show in a Box", run: () => deck.setBoxLayout(unit, "boxed") });
    if (active.layout !== "left") items.push({ id: "box-menu-left", label: "Snap Left", run: () => deck.setBoxLayout(unit, "left") });
    if (active.layout !== "right") items.push({ id: "box-menu-right", label: "Snap Right", run: () => deck.setBoxLayout(unit, "right") });
    if (!deck.consoleSession) {
      items.push({ id: "box-menu-desktop", label: "Open as a Desktop Window", detail: "Leaves Console+", run: () => deck.setBoxLayout(unit, "desktop") });
    }
    items.push({ id: "box-menu-home", label: "Home", detail: "Apps stay open", run: () => deck.boxesHome() });
    items.push({ id: "box-menu-close", label: `Close ${active.name}`, danger: true, run: () => deck.closeBox(unit) });
    return items;
  });
  const switchable = $derived(deck.appBoxes.filter((box) => box.unit !== active?.unit));
</script>

{#snippet appIcon(box: AppBox, size: number)}
  {#if box.icon}
    <img class="icon" src={box.icon} alt="" style="width: {size}px; height: {size}px" />
  {:else}
    <span class="icon fallback" style="width: {size}px; height: {size}px; font-size: {size * 0.38}px">{initials(box.name)}</span>
  {/if}
{/snippet}

<div class="box-layer" transition:fade={{ duration: motionMs }}>
  <div class="dim" aria-hidden="true"></div>

  {#if active?.layout === "full"}
    <div class="full-note">
      {@render appIcon(active, 96)}
      <strong>{active.name}</strong>
      <span>Full screen</span>
    </div>
  {/if}

  <div class="frames" class:is-split={framed.some((box) => box.layout !== "boxed") || emptySide !== null}>
    {#if emptySide === "left"}
      {@render besideSlot()}
    {/if}
    {#each framed as box (box.unit)}
      <section class="frame" class:is-active={box.unit === active?.unit} aria-label={box.name}>
        <header>
          {@render appIcon(box, 34)}
          <strong>{box.name}</strong>
          {#if !box.address}<span class="status">Opening…</span>{/if}
          <button class="frame-btn" title="Options" onclick={() => deck.openBoxMenu()}>•••</button>
          <button class="frame-btn" title="Close" onclick={() => deck.closeBox(box.unit)}>✕</button>
        </header>
        <div class="opening" use:opening={box.layout}>
          <div class="placeholder">
            {@render appIcon(box, 112)}
            {#if !box.address}<span class="spinner" aria-hidden="true"></span>{/if}
          </div>
        </div>
      </section>
    {/each}
    {#if emptySide === "right"}
      {@render besideSlot()}
    {/if}
  </div>

  {#if !deck.boxMenuOpen}
    <footer class="hints">
      <ActionHints hints={[{ button: "ps", label: "App menu" }]} />
    </footer>
  {/if}

  {#if deck.boxMenuOpen && active}
    <div class="menu-scrim" transition:fade={{ duration: motionMs }}>
      <div class="ps-popover" role="menu" aria-label="{active.name} options">
        <div class="menu-title">
          {@render appIcon(active, 40)}
          <strong>{active.name}</strong>
        </div>
        {#each menu as item, row (item.id)}
          <button
            class="menu-row ps-focus"
            class:is-danger={item.danger}
            role="menuitem"
            use:focusable={{ id: item.id, scope: "box", zone: "box-menu", row, col: 0, onSelect: item.run }}
          >
            <span>{item.label}</span>
            {#if item.detail}<small>{item.detail}</small>{/if}
          </button>
        {/each}
        {#if switchable.length > 0}
          <div class="divider"></div>
          <p class="menu-section">Switch to</p>
          {#each switchable as box, index (box.unit)}
            <button
              class="menu-row switch-row ps-focus"
              role="menuitem"
              use:focusable={{ id: `box-menu-switch-${box.unit}`, scope: "box", zone: "box-menu", row: 100 + index, col: 0, onSelect: () => deck.returnToBox(box.unit) }}
            >
              {@render appIcon(box, 26)}
              <span>{box.name}</span>
            </button>
          {/each}
        {/if}
      </div>
      <ActionHints hints={[{ button: "cross", label: "Select" }, { button: "circle", label: "Back" }]} />
    </div>
  {/if}
</div>

{#snippet besideSlot()}
  <section class="beside" aria-label="Other side">
    {#if others.length > 0}
      <h2>Show beside it</h2>
      <div class="beside-list">
        {#each others as box (box.unit)}
          <button class="beside-row" onclick={() => deck.setBoxLayout(box.unit, emptySide ?? "right")}>
            {@render appIcon(box, 40)}
            <span>{box.name}</span>
          </button>
        {/each}
      </div>
    {:else}
      <h2>This side is free</h2>
      <p>Open another app from Apps and choose Snap {emptySide === "left" ? "Left" : "Right"} to show it here.</p>
    {/if}
  </section>
{/snippet}

<style>
  .box-layer {
    position: absolute;
    inset: 0;
    z-index: 50;
  }

  .dim {
    position: absolute;
    inset: 0;
    background: rgb(var(--shade-rgb) / 0.86);
  }

  .frames {
    position: absolute;
    inset: 40px 96px 72px;
    display: flex;
    gap: 24px;
  }
  .frames.is-split { inset: 40px 24px 72px; }

  .frame {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    border-radius: var(--radius-lg);
    background: var(--bg-sheet);
    border: 1px solid rgb(var(--fg-rgb) / 0.12);
    box-shadow: 0 30px 70px rgb(var(--shade-rgb) / 0.6);
    overflow: hidden;
  }
  .frame.is-active { border-color: rgb(var(--fg-rgb) / 0.28); }

  header {
    height: 60px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 10px 0 18px;
  }
  header strong { font-size: calc(19px * var(--text-scale, 1)); font-weight: 400; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .status { font-size: calc(15px * var(--text-scale, 1)); font-weight: 300; color: var(--text-muted); }
  .frame-btn {
    margin-left: auto;
    width: 40px;
    height: 40px;
    border-radius: var(--radius-pill);
    font-size: calc(15px * var(--text-scale, 1));
    color: var(--text-secondary);
    cursor: pointer;
  }
  .frame-btn + .frame-btn { margin-left: 0; }
  .frame-btn:hover { background: rgb(var(--fg-rgb) / 0.12); color: var(--fg); }

  .opening {
    flex: 1;
    margin: 0 6px 6px;
    border-radius: 4px;
    background: rgb(var(--shade-rgb) / 0.6);
    display: grid;
    place-items: center;
  }
  .placeholder { display: grid; justify-items: center; gap: 26px; opacity: 0.8; }
  .spinner {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    border: 3px solid rgb(var(--fg-rgb) / 0.18);
    border-top-color: var(--fg);
    animation: spin 900ms linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }

  .icon { object-fit: contain; flex: none; }
  .fallback {
    display: grid;
    place-items: center;
    border-radius: 22%;
    background: linear-gradient(145deg, rgb(var(--accent-rgb) / 0.9), rgb(var(--accent-rgb) / 0.45));
    font-weight: 500;
    color: var(--fg);
  }

  .full-note {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 12px;
  }
  .full-note strong { font-size: calc(28px * var(--text-scale, 1)); font-weight: 400; }
  .full-note span { font-size: calc(17px * var(--text-scale, 1)); font-weight: 300; color: var(--text-muted); }

  .beside {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 18px;
    padding: 0 64px;
    border-radius: var(--radius-lg);
    border: 2px dashed rgb(var(--fg-rgb) / 0.16);
    background: rgb(var(--shade-rgb) / 0.5);
  }
  .beside h2 { font-size: calc(24px * var(--text-scale, 1)); font-weight: 400; }
  .beside p { font-size: calc(17px * var(--text-scale, 1)); font-weight: 300; line-height: 1.45; color: var(--text-secondary); max-width: 520px; }
  .beside-list { display: flex; flex-direction: column; gap: 6px; }
  .beside-row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 14px;
    border-radius: var(--radius-md);
    font-size: calc(17px * var(--text-scale, 1));
    text-align: left;
    cursor: pointer;
  }
  .beside-row:hover { background: rgb(var(--fg-rgb) / 0.1); }

  .hints {
    position: absolute;
    inset: auto 0 0;
    height: 72px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding: 0 96px;
  }

  .menu-scrim {
    position: absolute;
    inset: 0;
    z-index: 2;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 22px;
    background: rgb(var(--shade-rgb) / 0.45);
  }

  .ps-popover {
    width: 400px;
    max-height: 820px;
    overflow-y: auto;
    scrollbar-width: none;
    padding: 8px;
    border-radius: 12px;
    background: var(--bg-sheet);
    border: 1px solid var(--border-bright);
    box-shadow: 0 26px 58px rgb(var(--shade-rgb) / 0.82);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .menu-title {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 14px 14px;
  }
  .menu-title strong { font-size: calc(19px * var(--text-scale, 1)); font-weight: 400; }

  .menu-row {
    width: 100%;
    text-align: left;
    padding: 12px 15px;
    border-radius: 8px;
    font-size: calc(16px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--fg);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: pointer;
  }
  .menu-row small { font-size: calc(13px * var(--text-scale, 1)); font-weight: 300; color: var(--text-muted); }
  .menu-row:global([data-focused="true"]),
  .menu-row:hover { background: rgb(var(--fg-rgb) / 0.15); }
  .menu-row.is-danger { color: var(--ps-danger); }
  .switch-row { justify-content: flex-start; }

  .divider { height: 1px; margin: 4px 10px; background: rgb(var(--fg-rgb) / 0.1); }
  .menu-section { padding: 8px 15px 4px; font-size: calc(13px * var(--text-scale, 1)); color: var(--text-muted); }
</style>
