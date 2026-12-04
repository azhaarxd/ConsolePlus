<!-- Sets up the buttons of a pad SDL has no layout for. Console+ listens to the pad's raw
     buttons, hats and axes and asks for one control at a time; the pad being set up can't
     move focus yet, so Skip, Back and Cancel take another pad, the keyboard, mouse or touch. -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../../api";
  import { focusManager, focusable } from "../../focus.svelte";
  import { playSelect } from "../../sound";
  import type { ControllerButton, UnmappedPad } from "../../types";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";

  let { pad, onclose }: { pad: UnmappedPad; onclose: (saved: boolean) => void } = $props();

  type Step = { target: string; ask: string; glyph?: ControllerButton; axis?: boolean; required?: boolean };
  const STEPS: Step[] = [
    { target: "a", ask: "the bottom face button", glyph: "cross", required: true },
    { target: "b", ask: "the right face button", glyph: "circle", required: true },
    { target: "x", ask: "the left face button", glyph: "square" },
    { target: "y", ask: "the top face button", glyph: "triangle" },
    { target: "dpup", ask: "Up on the D-pad", glyph: "up" },
    { target: "dpdown", ask: "Down on the D-pad", glyph: "down" },
    { target: "dpleft", ask: "Left on the D-pad", glyph: "left" },
    { target: "dpright", ask: "Right on the D-pad", glyph: "right" },
    { target: "leftshoulder", ask: "the left shoulder button", glyph: "l1" },
    { target: "rightshoulder", ask: "the right shoulder button", glyph: "r1" },
    { target: "lefttrigger", ask: "the left trigger", glyph: "l2" },
    { target: "righttrigger", ask: "the right trigger", glyph: "r2" },
    { target: "back", ask: "the left middle button (Select, Back, Share or −)", glyph: "share" },
    { target: "start", ask: "the right middle button (Start, Menu, Options or +)", glyph: "options" },
    { target: "guide", ask: "the Guide or Home button", glyph: "ps" },
    { target: "leftx", ask: "the left stick to the right", axis: true },
    { target: "lefty", ask: "the left stick down", axis: true },
    { target: "rightx", ask: "the right stick to the right", axis: true },
    { target: "righty", ask: "the right stick down", axis: true },
    { target: "leftstick", ask: "the left stick in" },
    { target: "rightstick", ask: "the right stick in" },
  ];

  let index = $state(0);
  let bindings = $state<Record<string, string>>({});
  let hint = $state("");
  let error = $state("");
  let saving = $state(false);
  let quietUntil = 0;

  const step = $derived(STEPS[index]);
  const done = $derived(index >= STEPS.length);
  const usable = $derived(Boolean(bindings.a && bindings.b));

  /** A stick wants a whole axis: pushing right or down is its positive end. */
  function axisBinding(input: string): string | null {
    const match = /^([+-]?)a(\d{1,2})(~?)$/.exec(input);
    if (!match) return null;
    const [, half, axis, inverted] = match;
    if (half === "+") return `a${axis}`;
    if (half === "-") return `a${axis}~`;
    return `a${axis}${inverted}`;
  }

  function record(input: string) {
    if (done || saving || performance.now() < quietUntil) return;
    const current = STEPS[index];
    const binding = current.axis ? axisBinding(input) : input;
    if (!binding) {
      hint = "Move the stick, not a button.";
      return;
    }
    const axisOf = (value: string) => /a(\d+)/.exec(value)?.[1];
    const taken = Object.entries(bindings).find(([target, value]) =>
      target !== current.target && (value === binding || (current.axis && axisOf(value) === axisOf(binding) && /a/.test(value))));
    if (taken) {
      hint = "That one is already set. Try another control.";
      return;
    }
    hint = "";
    bindings = { ...bindings, [current.target]: binding };
    playSelect();
    quietUntil = performance.now() + 300;
    advance();
  }

  function advance() {
    index += 1;
    if (index >= STEPS.length) focusManager.focus("pad-setup-save", { playSound: false });
  }

  function skip() {
    if (done || step.required) return;
    const { [step.target]: _dropped, ...rest } = bindings;
    bindings = rest;
    hint = "";
    advance();
  }

  function back() {
    if (index === 0) return;
    index -= 1;
    hint = "";
    focusManager.focus("pad-setup-skip", { playSound: false });
  }

  async function save() {
    if (!usable || saving) return;
    saving = true;
    error = "";
    try {
      const list = STEPS.filter((entry) => bindings[entry.target]).map((entry) => ({ target: entry.target, input: bindings[entry.target] }));
      await api.save_controller_mapping(pad.guid, pad.name, list);
      onclose(true);
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason);
    } finally {
      saving = false;
    }
  }

  function redo() {
    bindings = {};
    index = 0;
    hint = "";
    focusManager.focus("pad-setup-skip", { playSound: false });
  }

  /** Circle: one step back, else leave. */
  export function cancelOrBack(): void {
    if (index > 0 && !done) back();
    else onclose(false);
  }

  onMount(() => {
    focusManager.pushScope("pad-setup", "pad-setup-skip");
    let stopRaw: (() => void) | undefined;
    void api.listen_event("controller:raw", (raw) => {
      if (raw.id === pad.id) record(raw.input);
    }).then((unlisten) => { stopRaw = unlisten; });
    api.controller_capture(true).catch((reason: unknown) => {
      error = reason instanceof Error ? reason.message : String(reason);
    });
    return () => {
      stopRaw?.();
      void api.controller_capture(false).catch(() => undefined);
      focusManager.popScope("pad-setup");
    };
  });

  const place = (id: string, col: number, onSelect: () => void) =>
    ({ id, scope: "pad-setup", zone: "pad-setup", row: 0, col, onSelect });
</script>

<div class="scrim" role="dialog" aria-modal="true" aria-label="Set up {pad.name}">
  <section class="sheet">
    <header>
      <h2>Set Up {pad.name}</h2>
      <p class="count">{done ? "All set" : `${index + 1} of ${STEPS.length}`}</p>
    </header>

    {#if !done}
      <div class="ask">
        {#if step.glyph}
          <ButtonGlyph button={step.glyph} family="generic" physical size={64} />
        {:else}
          <span class="stick" aria-hidden="true"></span>
        {/if}
        <p>{step.axis ? "Move" : "Press"} <strong>{step.ask}</strong> on {pad.name}.</p>
        <p class="hint" role="status">{hint || (step.required ? "Needed to use the pad." : "Skip it if the pad doesn't have one.")}</p>
      </div>
    {:else}
      <p class="summary">{Object.keys(bindings).length} controls set. Save the layout to start using {pad.name}.</p>
    {/if}

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <div class="actions">
      {#if !done}
        <button class="ps-btn ps-focus" disabled={step.required} use:focusable={place("pad-setup-skip", 0, skip)}>Skip</button>
        <button class="ps-btn ps-focus" disabled={index === 0} use:focusable={place("pad-setup-back", 1, back)}>Back</button>
      {:else}
        <button class="ps-btn ps-focus" disabled={!usable || saving} use:focusable={place("pad-setup-save", 0, () => void save())}>
          {saving ? "Saving…" : "Save Layout"}
        </button>
        <button class="ps-btn ps-focus" use:focusable={place("pad-setup-redo", 1, redo)}>Start Over</button>
      {/if}
      <button class="ps-btn ps-focus" use:focusable={place("pad-setup-cancel", 2, () => onclose(false))}>Cancel</button>
    </div>
  </section>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 90;
    display: grid;
    place-items: center;
    background: rgb(var(--shade-rgb) / 0.6);
  }
  .sheet {
    width: min(760px, 86vw);
    display: flex;
    flex-direction: column;
    gap: 22px;
    padding: 34px 38px;
    border-radius: var(--radius-lg);
    background: var(--bg-sheet);
    border: 1px solid var(--border-subtle);
  }
  header { display: flex; align-items: baseline; justify-content: space-between; gap: 20px; }
  h2 { font-size: calc(28px * var(--text-scale, 1)); font-weight: 400; }
  .count { font-size: calc(15px * var(--text-scale, 1)); color: var(--text-muted); white-space: nowrap; }
  .ask { display: flex; flex-direction: column; align-items: center; gap: 16px; padding: 18px 0 6px; text-align: center; }
  .ask p { font-size: calc(21px * var(--text-scale, 1)); font-weight: 300; line-height: 1.4; }
  .ask strong { font-weight: 500; }
  .ask .hint { font-size: calc(15px * var(--text-scale, 1)); color: var(--text-muted); }
  .stick {
    width: 64px;
    height: 64px;
    border-radius: 50%;
    border: 3px solid rgb(var(--fg-rgb) / 0.85);
    box-shadow: inset 0 0 0 12px rgb(var(--fg-rgb) / 0.12);
  }
  .summary { font-size: calc(19px * var(--text-scale, 1)); font-weight: 300; line-height: 1.45; }
  .error { font-size: calc(15px * var(--text-scale, 1)); color: #ff9a9c; }
  .actions { display: flex; gap: 12px; justify-content: flex-end; }
</style>
