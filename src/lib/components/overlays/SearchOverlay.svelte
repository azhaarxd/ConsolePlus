<script lang="ts">
  import { sourceLabel } from "../../gameSource";
  import { onMount } from "svelte";
  import { focusManager, focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { playBack, playSelect } from "../../sound";
  import ActionHints from "../common/ActionHints.svelte";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";

  let query = $state("");

  const KEY_ROWS: string[][] = [
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
    ["a", "s", "d", "f", "g", "h", "j", "k", "l", "-"],
    ["z", "x", "c", "v", "b", "n", "m", ".", "/", "_"],
  ];

  const matchedResults = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const gItems = deck.games
      .filter((g) => !q || g.title.toLowerCase().includes(q) || sourceLabel(g).toLowerCase().includes(q))
      .map((g) => ({
        id: g.id,
        title: g.title,
        sub: sourceLabel(g),
        img: g.art.grid,
        kind: "game" as const,
      }));
    const mItems = deck.mediaApps
      .filter((m) => !q || m.name.toLowerCase().includes(q))
      .map((m) => ({
        id: m.id,
        title: m.name,
        sub: "Media",
        img: m.icon,
        kind: "media" as const,
      }));
    // Apps only once something is typed: there are too many to browse here.
    const aItems = !q ? [] : deck.desktopApps
      .filter((a) => a.name.toLowerCase().includes(q) || a.description?.toLowerCase().includes(q)
        || a.keywords.some((k) => k.toLowerCase().includes(q)))
      .map((a) => ({ id: a.id, title: a.name, sub: "App", img: a.icon ?? undefined, kind: "app" as const }));
    const all = [...gItems, ...mItems, ...aItems];
    // Names that start with the query first; otherwise games, media, then apps.
    return q ? all.sort((a, b) => Number(!a.title.toLowerCase().startsWith(q)) - Number(!b.title.toLowerCase().startsWith(q))) : all;
  });

  function appendChar(ch: string) {
    playSelect();
    query += ch;
  }

  function backspace() {
    playBack();
    query = query.slice(0, -1);
  }

  function addSpace() {
    playSelect();
    query += " ";
  }

  function clearQuery() {
    playBack();
    query = "";
  }

  onMount(() => {
    if (!deck.desktopAppsLoaded) void deck.loadDesktopApps();
    const onOskShortcut = (ev: Event) => {
      const btn = (ev as CustomEvent<string>).detail;
      if (btn === "square") backspace();
      else if (btn === "triangle") addSpace();
    };
    const onKey = (ev: KeyboardEvent) => {
      if (deck.overlay !== "search" || ev.isComposing || ev.ctrlKey || ev.metaKey || ev.altKey || ev.target instanceof HTMLInputElement) return;
      if (ev.key.length === 1 || (ev.key === "Backspace" && query)) {
        ev.stopImmediatePropagation();
        ev.preventDefault();
        query = ev.key === "Backspace" ? query.slice(0, -1) : query + ev.key;
      }
    };
    window.addEventListener("consoleplus:osk-shortcut", onOskShortcut);
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("consoleplus:osk-shortcut", onOskShortcut);
      window.removeEventListener("keydown", onKey, true);
    };
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="search-scrim" onclick={() => deck.closeOverlay()}>
  <div class="search-stage" onclick={(e) => e.stopPropagation()}>
    <!-- Top PS5 Search Input Bar -->
    <div class="ps-search-input">
      <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2">
        <circle cx="11" cy="11" r="7" />
        <path d="M20 20L16.2 16.2" stroke-linecap="round" />
      </svg>
      <input type="search" aria-label="Search games, media and apps" placeholder="Search Games, Media and Apps" bind:value={query}
        onkeydown={(event) => { if (event.key === "Enter") { event.preventDefault(); event.stopPropagation(); event.currentTarget.blur(); focusManager.focusZone("search-results"); } }} />
    </div>

    <!-- Middle Square Result Tiles -->
    <section class="results-strip" aria-label="Search results">
      {#each matchedResults.slice(0, 7) as item, idx (item.kind + item.id)}
        <button
          class="result-square ps-focus ps-has-frame"
          style="--focus-radius: 20px"
          use:focusable={{
            id: `sr-${item.kind}-${item.id}`,
            scope: "search",
            zone: "search-results",
            row: 0,
            col: idx,
            downZone: "osk-grid",
            onSelect: () => {
              playSelect();
              if (item.kind === "game") {
                deck.focusGameOnHome(item.id);
              } else if (item.kind === "app") {
                const app = deck.desktopApps.find((a) => a.id === item.id);
                deck.closeAllOverlays();
                if (app) void deck.openDesktopApp(app);
              } else {
                const app = deck.mediaApps.find((m) => m.id === item.id);
                deck.closeAllOverlays();
                if (app) deck.triggerMediaApp(app);
              }
            },
          }}
        >
          <span class="ps-focus-frame" aria-hidden="true"></span>
          <div class="sq-art">
            {#if item.img}
              <img src={item.img} alt="" />
            {:else}
              <span>{item.title.slice(0, 2).toUpperCase()}</span>
            {/if}
          </div>
          <span class="sq-title">{item.title}</span>
          <span class="sq-sub">{item.sub}</span>
        </button>
      {/each}

      {#if matchedResults.length === 0}
        <p class="empty-res">No results found for "{query}"</p>
      {/if}
    </section>

    <!-- Bottom Centered PS5 Translucent On-Screen Keyboard -->
    <section class="ps-osk" aria-label="On-Screen Keyboard">
      {#each KEY_ROWS as rowKeys, rIdx}
        <div class="osk-row">
          {#each rowKeys as keyChar, cIdx}
            <button
              class="osk-key ps-focus"
              style="--focus-radius: 8px"
              use:focusable={{
                id: `osk-${rIdx}-${cIdx}`,
                scope: "search",
                zone: "osk-grid",
                row: rIdx,
                col: cIdx,
                upZone: rIdx === 0 ? "search-results" : undefined,
                onSelect: () => appendChar(keyChar),
              }}
            >
              {keyChar}
            </button>
          {/each}
        </div>
      {/each}

      <div class="osk-action-row">
        <button
          class="osk-action-key ps-focus"
          style="--focus-radius: 8px"
          use:focusable={{
            id: "osk-backspace",
            scope: "search",
            zone: "osk-grid",
            row: 4,
            col: 2,
            onSelect: backspace,
          }}
        >
          <ButtonGlyph button="square" size={16} />
          <span>Delete</span>
        </button>

        <button
          class="osk-action-key is-space ps-focus"
          style="--focus-radius: 8px"
          use:focusable={{
            id: "osk-space",
            scope: "search",
            zone: "osk-grid",
            row: 4,
            col: 5,
            onSelect: addSpace,
          }}
        >
          <ButtonGlyph button="triangle" size={16} />
          <span>Space</span>
        </button>

        <button
          class="osk-action-key ps-focus"
          style="--focus-radius: 8px"
          use:focusable={{
            id: "osk-clear",
            scope: "search",
            zone: "osk-grid",
            row: 4,
            col: 7,
            onSelect: clearQuery,
          }}
        >
          <span>Clear</span>
        </button>

        <button
          class="osk-action-key is-done ps-focus"
          style="--focus-radius: 8px"
          use:focusable={{
            id: "osk-done",
            scope: "search",
            zone: "osk-grid",
            row: 4,
            col: 9,
            onSelect: () => focusManager.focusZone("search-results", undefined, true),
          }}
        >
          <span>Done</span>
        </button>
      </div>
    </section>
  </div>

  <div class="search-hints">
    <ActionHints
      hints={[
        { button: "cross", label: "Select" },
        { button: "circle", label: "Back" },
      ]}
    />
  </div>
</div>

<style>
  .search-scrim {
    position: fixed;
    inset: 0;
    z-index: 62;
    background: var(--system-wall);
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 46px var(--header-x) 36px;
    animation: fadeIn 200ms ease;
  }

  .search-stage {
    width: 100%;
    max-width: 1530px;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
  }

  .ps-search-input {
    width: 1040px;
    height: 76px;
    padding: 0 24px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.09);
    border: 1px solid rgb(var(--fg-rgb) / 0.16);
    display: flex;
    align-items: center;
    gap: 14px;
    font-size: calc(30px * var(--text-scale, 1));
    font-weight: 300;
  }

  .ps-search-input input { flex: 1; min-width: 0; font-size: calc(30px * var(--text-scale, 1)); font-weight: 300; }
  .ps-search-input input::placeholder { color: #babcc5; }

  .results-strip {
    display: flex;
    align-items: flex-start;
    justify-content: center;
    gap: 22px;
    min-height: 190px;
  }

  .result-square {
    width: 178px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    cursor: pointer;
    text-align: left;
  }

  .sq-art {
    width: 178px;
    height: 178px;
    border-radius: 20px;
    overflow: hidden;
    background: #121724;
    border: 1px solid rgb(var(--fg-rgb) / 0.12);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: calc(28px * var(--text-scale, 1));
    font-weight: 600;
  }

  .sq-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .sq-title {
    max-width: 178px;
    font-size: calc(20px * var(--text-scale, 1));
    font-weight: 400;
    color: rgba(248, 250, 252, 0.94);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sq-sub {
    font-size: calc(11.5px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-muted);
    margin-top: -4px;
  }

  .empty-res {
    font-size: calc(17px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
    align-self: center;
  }

  .ps-osk {
    width: 728px;
    padding: 18px 22px;
    border-radius: 14px;
    background: rgba(25, 28, 36, 0.95);
    border: 1px solid rgb(var(--fg-rgb) / 0.11);
    box-shadow: 0 26px 58px rgb(var(--shade-rgb) / 0.72);
    display: flex;
    flex-direction: column;
    gap: 8px;
    animation: oskRise 280ms var(--ease-ps-expo);
  }

  .osk-row {
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    gap: 7px;
  }

  .osk-key {
    height: 46px;
    border-radius: 8px;
    background: rgb(var(--fg-rgb) / 0.06);
    font-size: calc(17px * var(--text-scale, 1));
    font-weight: 400;
    color: #f8fafc;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .osk-key:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.18);
  }

  .osk-action-row {
    margin-top: 4px;
    display: grid;
    grid-template-columns: 1.3fr 2.2fr 1fr 1.2fr;
    gap: 8px;
  }

  .osk-action-key {
    height: 44px;
    border-radius: 8px;
    background: rgb(var(--fg-rgb) / 0.08);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    font-size: calc(14px * var(--text-scale, 1));
    font-weight: 400;
    cursor: pointer;
  }

  .osk-action-key.is-done {
    background: rgb(var(--fg-rgb) / 0.22);
    font-weight: 500;
  }

  .search-hints {
    position: fixed;
    right: var(--header-x);
    bottom: 36px;
  }

  @keyframes caretBlink {
    50% {
      opacity: 0;
    }
  }

  @keyframes fadeIn {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes oskRise {
    from {
      opacity: 0;
      transform: translate3d(0, 26px, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }
</style>
