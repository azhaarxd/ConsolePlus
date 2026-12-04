<!-- Accessories: whose button labels prompts use, which face button confirms, and setup
     for pads that have no button layout yet. -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../../api";
  import { focusManager } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import type { ControllerFamily, UnmappedPad } from "../../types";
  import ChoiceRow from "../common/ChoiceRow.svelte";
  import ControllerSetup from "./ControllerSetup.svelte";

  let { startRow = 1 }: { startRow?: number } = $props();

  type PromptChoice = "auto" | ControllerFamily;
  type ConfirmChoice = "auto" | "south" | "east";
  const PROMPTS: PromptChoice[] = ["auto", "playstation", "xbox", "nintendo", "generic"];
  const CONFIRMS: ConfirmChoice[] = ["auto", "south", "east"];
  const FAMILY_NAMES: Record<PromptChoice, string> = {
    auto: "Automatic", playstation: "PlayStation", xbox: "Xbox", nintendo: "Nintendo", generic: "Generic",
  };
  const CONFIRM_NAMES: Record<ConfirmChoice, string> = { auto: "Automatic", south: "Bottom Button", east: "Right Button" };

  let pads = $state<UnmappedPad[]>([]);
  let setup = $state<UnmappedPad | null>(null);
  let setupView = $state<ControllerSetup>();
  let message = $state("");

  const prompts = $derived(deck.settings.buttonPrompts ?? "auto");
  const confirm = $derived(deck.settings.confirmButton ?? "auto");

  const next = <T,>(list: readonly T[], current: T): T => list[(list.indexOf(current) + 1) % list.length];
  const place = (id: string, row: number) => ({ id, scope: "settings", zone: "settings-content", row: startRow + row, col: 0 });

  function openSetup(pad: UnmappedPad) {
    message = "";
    setup = pad;
  }

  function closeSetup(saved: boolean) {
    const name = setup?.name ?? "The pad";
    const id = setup ? `ctrl-setup-${setup.id}` : "ctrl-prompts";
    setup = null;
    message = saved ? `${name} is ready. Its layout is saved for next time too.` : "";
    focusManager.focus(saved ? "ctrl-prompts" : id, { playSound: false });
  }

  /** Circle while setup is open steps back inside it. */
  export function back(): boolean {
    if (!setup) return false;
    setupView?.cancelOrBack();
    return true;
  }

  onMount(() => {
    void api.unmapped_controllers().then((list) => { pads = list; }).catch(() => undefined);
    const stop = api.listen_event("controller:unmapped", (list) => { pads = list; });
    return () => void stop.then((unlisten) => unlisten());
  });
</script>

<ChoiceRow label="Button Prompts" value={FAMILY_NAMES[prompts]}
  detail={prompts === "auto" ? `Following your controller: ${FAMILY_NAMES[deck.promptFamily]}` : "The labels shown for buttons"}
  focus={place("ctrl-prompts", 0)}
  onselect={() => void deck.updateSettings({ buttonPrompts: next(PROMPTS, prompts) })} />
<ChoiceRow label="Confirm Button" value={CONFIRM_NAMES[confirm]}
  detail={confirm === "auto" ? `Now the ${deck.confirmEast ? "right" : "bottom"} button: the right one on Nintendo controllers, the bottom one on others` : "The other face button goes back"}
  focus={place("ctrl-confirm", 1)}
  onselect={() => void deck.updateSettings({ confirmButton: next(CONFIRMS, confirm) })} />

{#each pads as pad, index (pad.id)}
  <ChoiceRow label={pad.name} value="Set Up Buttons" detail="Console+ doesn't know this controller's buttons yet"
    focus={place(`ctrl-setup-${pad.id}`, 2 + index)} onselect={() => openSetup(pad)} />
{/each}
{#if message}<p class="message" role="status">{message}</p>{/if}

{#if setup}
  <ControllerSetup bind:this={setupView} pad={setup} onclose={closeSetup} />
{/if}

<style>
  .message { font-size: calc(15px * var(--text-scale, 1)); color: var(--text-secondary); }
</style>
