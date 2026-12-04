<script lang="ts">
  // Which dock items and cards the Control Center shows, and in what order. Home and Power
  // always stay, at either end of the dock.
  import { focusable } from "../../../focus.svelte";
  import { deck } from "../../../state/deck.svelte";
  import { playMove, playSelect } from "../../../sound";
  import { sheetItem } from "./sheetFocus";
  import { CARD_LABELS, DOCK_LABELS, defaultCards, defaultDock, FIXED_DOCK, type CardId, type DockId } from "./layout";

  const dock = $derived<DockId[]>((deck.settings.ccDock as DockId[] | null | undefined) ?? defaultDock());
  const cards = $derived<CardId[]>((deck.settings.ccCards as CardId[] | null | undefined) ?? defaultCards());
  const movable = $derived(dock.filter((id) => !FIXED_DOCK.includes(id)));
  const hiddenDock = $derived((Object.keys(DOCK_LABELS) as DockId[]).filter((id) => !dock.includes(id)));
  const hiddenCards = $derived((Object.keys(CARD_LABELS) as CardId[]).filter((id) => !cards.includes(id)));

  function saveDock(middle: DockId[]) {
    void deck.updateSettings({ ccDock: ["home", ...middle, "power"] });
  }

  function moveDock(id: DockId, delta: number): boolean {
    const list = [...movable];
    const index = list.indexOf(id);
    const target = index + delta;
    if (index < 0 || target < 0 || target >= list.length) return true;
    [list[index], list[target]] = [list[target], list[index]];
    playMove();
    saveDock(list);
    return true;
  }

  function toggleDock(id: DockId) {
    playSelect();
    saveDock(movable.includes(id) ? movable.filter((item) => item !== id) : [...movable, id]);
  }

  function moveCard(id: CardId, delta: number): boolean {
    const list = [...cards];
    const index = list.indexOf(id);
    const target = index + delta;
    if (index < 0 || target < 0 || target >= list.length) return true;
    [list[index], list[target]] = [list[target], list[index]];
    playMove();
    void deck.updateSettings({ ccCards: list });
    return true;
  }

  function toggleCard(id: CardId) {
    playSelect();
    void deck.updateSettings({ ccCards: cards.includes(id) ? cards.filter((item) => item !== id) : [...cards, id] });
  }

  function reset() {
    playSelect();
    void deck.updateSettings({ ccDock: null, ccCards: null });
  }

  const cardRow = $derived(movable.length + hiddenDock.length + 1);
</script>

<p class="sheet-note">Select shows or hides an item. Left and right move it.</p>
<h4 class="sheet-sub">Controls</h4>
{#each movable as id, index (id)}
  <button class="sheet-row-btn custom-row ps-focus" use:focusable={sheetItem(`cc-custom-dock-${id}`, index, {
    onSelect: () => toggleDock(id),
    onLeft: () => moveDock(id, -1),
    onRight: () => moveDock(id, 1),
  })}>
    <span>{DOCK_LABELS[id]}</span><strong class="is-on">Shown · {index + 1}</strong>
  </button>
{/each}
{#each hiddenDock as id, index (id)}
  <button class="sheet-row-btn custom-row ps-focus" use:focusable={sheetItem(`cc-custom-dock-${id}`, movable.length + index, {
    onSelect: () => toggleDock(id),
  })}>
    <span>{DOCK_LABELS[id]}</span><strong>Hidden</strong>
  </button>
{/each}

<h4 class="sheet-sub">Cards</h4>
{#each cards as id, index (id)}
  <button class="sheet-row-btn custom-row ps-focus" use:focusable={sheetItem(`cc-custom-card-${id}`, cardRow + index, {
    onSelect: () => toggleCard(id),
    onLeft: () => moveCard(id, -1),
    onRight: () => moveCard(id, 1),
  })}>
    <span>{CARD_LABELS[id]}</span><strong class="is-on">Shown · {index + 1}</strong>
  </button>
{/each}
{#each hiddenCards as id, index (id)}
  <button class="sheet-row-btn custom-row ps-focus" use:focusable={sheetItem(`cc-custom-card-${id}`, cardRow + cards.length + index, {
    onSelect: () => toggleCard(id),
  })}>
    <span>{CARD_LABELS[id]}</span><strong>Hidden</strong>
  </button>
{/each}

<button class="sheet-row-btn ps-focus" use:focusable={sheetItem("cc-custom-reset", cardRow + 10, { onSelect: reset })}>
  Reset to Default
</button>

<style>
  .sheet-sub {
    margin: 4px 0 -2px;
    font-size: calc(12px * var(--text-scale, 1));
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .sheet-note { margin: 0; font-size: calc(12.5px * var(--text-scale, 1)); color: var(--text-muted); font-weight: 300; }
  .custom-row { display: flex; justify-content: space-between; align-items: center; }
  .custom-row strong { font-weight: 400; color: var(--text-muted); }
  .custom-row strong.is-on { color: var(--text-secondary); }
</style>
