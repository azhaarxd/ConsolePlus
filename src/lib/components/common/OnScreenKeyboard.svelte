<!-- A controller keyboard: letters with Shift (L2), a symbols layer, Space (Triangle),
     Delete (Square) and Done. It types through callbacks; whoever shows it owns the text. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { focusable } from "../../focus.svelte";
  import { playBack, playSelect } from "../../sound";
  import ButtonGlyph from "./ButtonGlyph.svelte";

  let {
    id,
    scope,
    zone,
    startRow = 0,
    upZone,
    doneLabel = "Done",
    oninput,
    ondelete,
    ondone,
  }: {
    /** Prefix for the keys' focus ids; unique on screen. */
    id: string;
    scope: string;
    zone: string;
    startRow?: number;
    upZone?: string;
    doneLabel?: string;
    oninput: (text: string) => void;
    ondelete: () => void;
    ondone: () => void;
  } = $props();

  const LETTERS = [
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
    ["a", "s", "d", "f", "g", "h", "j", "k", "l", "'"],
    ["z", "x", "c", "v", "b", "n", "m", ",", ".", "-"],
  ];
  const SYMBOLS = [
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    ["!", "@", "#", "$", "%", "^", "&", "*", "(", ")"],
    ["~", "`", "\"", "_", "+", "=", "{", "}", "[", "]"],
    ["\\", "|", ";", ":", "<", ">", "?", "/", ",", "."],
  ];

  let shift = $state(false);
  let symbols = $state(false);
  const rows = $derived(
    symbols ? SYMBOLS : LETTERS.map((row) => row.map((key) => (shift ? key.toUpperCase() : key))),
  );

  function type(text: string) {
    playSelect();
    oninput(text);
  }

  function erase() {
    playBack();
    ondelete();
  }

  onMount(() => {
    // Square and Triangle: claimed while a keyboard is on screen, otherwise left to the page.
    const onShortcut = (event: Event) => {
      const button = (event as CustomEvent<string>).detail;
      if (button === "square") erase();
      else if (button === "triangle") type(" ");
      else if (button === "l2" && !symbols) {
        playSelect();
        shift = !shift;
      } else return;
      event.preventDefault();
    };
    window.addEventListener("consoleplus:keyboard-shortcut", onShortcut);
    return () => window.removeEventListener("consoleplus:keyboard-shortcut", onShortcut);
  });
</script>

<div class="keyboard" role="group" aria-label="On-screen keyboard">
  {#each rows as row, r (r)}
    <div class="row">
      {#each row as key, c (c)}
        <button class="key ps-focus" style="--focus-radius: 8px" use:focusable={{
          id: `${id}-key-${r}-${c}`, scope, zone, row: startRow + r, col: c,
          upZone: r === 0 ? upZone : undefined,
          onSelect: () => type(key),
        }}>{key}</button>
      {/each}
    </div>
  {/each}
  <div class="actions">
    <button class="action ps-focus" class:is-on={shift && !symbols} style="--focus-radius: 8px" aria-pressed={shift}
      disabled={symbols} use:focusable={{
        id: `${id}-shift`, scope, zone, row: startRow + 4, col: 0,
        onSelect: () => { playSelect(); shift = !shift; },
      }}>⇧ Shift</button>
    <button class="action ps-focus" style="--focus-radius: 8px" use:focusable={{
      id: `${id}-layer`, scope, zone, row: startRow + 4, col: 2,
      onSelect: () => { playSelect(); symbols = !symbols; },
    }}>{symbols ? "ABC" : "#+="}</button>
    <button class="action is-space ps-focus" style="--focus-radius: 8px" use:focusable={{
      id: `${id}-space`, scope, zone, row: startRow + 4, col: 4, onSelect: () => type(" "),
    }}><ButtonGlyph button="triangle" size={16} /><span>Space</span></button>
    <button class="action ps-focus" style="--focus-radius: 8px" use:focusable={{
      id: `${id}-delete`, scope, zone, row: startRow + 4, col: 7, onSelect: erase,
    }}><ButtonGlyph button="square" size={16} /><span>Delete</span></button>
    <button class="action is-done ps-focus" style="--focus-radius: 8px" use:focusable={{
      id: `${id}-done`, scope, zone, row: startRow + 4, col: 9, onSelect: () => { playSelect(); ondone(); },
    }}>{doneLabel}</button>
  </div>
</div>

<style>
  .keyboard {
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 16px 18px;
    border-radius: 14px;
    background: rgb(var(--fg-rgb) / 0.04);
    border: 1px solid rgb(var(--fg-rgb) / 0.09);
  }
  .row {
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    gap: 7px;
  }
  .key,
  .action {
    height: 44px;
    border-radius: 8px;
    background: rgb(var(--fg-rgb) / 0.07);
    color: var(--text-primary);
    font-size: calc(17px * var(--text-scale, 1));
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    cursor: pointer;
  }
  .key:global([data-focused="true"]),
  .action:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.2);
  }
  .actions {
    margin-top: 4px;
    display: grid;
    grid-template-columns: 1.2fr 1fr 2.4fr 1.4fr 1.4fr;
    gap: 8px;
  }
  .action {
    font-size: calc(14px * var(--text-scale, 1));
  }
  .action.is-on {
    background: rgb(var(--fg-rgb) / 0.24);
  }
  .action:disabled {
    opacity: 0.4;
  }
  .action.is-done {
    background: var(--accent);
    color: var(--accent-contrast, #fff);
    font-weight: 500;
  }
</style>
