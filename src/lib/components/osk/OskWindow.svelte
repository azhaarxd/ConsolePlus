<!-- The keyboard window over an app in a box. It never has focus (the app does), so it takes
     the controller from Console+'s backend events, and every key goes to the app. -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../../api";
  import { focusManager } from "../../focus.svelte";
  import { initInputSystem } from "../../input.svelte";
  import type { ControllerButton } from "../../types";
  import ActionHints from "../common/ActionHints.svelte";
  import OnScreenKeyboard from "../common/OnScreenKeyboard.svelte";

  let error = $state("");

  function report(task: Promise<void>) {
    task.then(() => { error = ""; }, (reason: unknown) => {
      error = reason instanceof Error ? reason.message : String(reason);
    });
  }

  const send = (text: string) => report(api.osk_type(text));
  const press = (key: api.OskKey) => report(api.osk_key(key));

  function onButton(button: ControllerButton) {
    switch (button) {
      case "up":
      case "down":
      case "left":
      case "right":
        focusManager.move(button);
        break;
      case "cross":
        focusManager.selectCurrent();
        break;
      case "square":
      case "triangle":
      case "l2":
        window.dispatchEvent(new CustomEvent("consoleplus:keyboard-shortcut", { detail: button, cancelable: true }));
        break;
      case "l1":
        press("left");
        break;
      case "r1":
        press("right");
        break;
      case "r2":
        press("enter");
        break;
      case "options":
        press("tab");
        break;
      case "circle":
      case "ps":
        void api.close_osk();
        break;
    }
  }

  onMount(() => {
    focusManager.pushScope("osk", "app-osk-key-1-0");
    let stop: (() => void) | undefined;
    void initInputSystem(onButton).then((unlisten) => { stop = unlisten; });
    // Each time it comes back, start from the letters.
    const unlistenShown = api.listen_event("osk:visible", (visible) => {
      if (visible) focusManager.focus("app-osk-key-1-0", { playSound: false });
    });
    return () => {
      stop?.();
      void unlistenShown.then((unlisten) => unlisten());
    };
  });
</script>

<main class="osk">
  <OnScreenKeyboard id="app-osk" scope="osk" zone="osk" doneLabel="Enter"
    oninput={send} ondelete={() => press("backspace")} ondone={() => press("enter")} />
  <footer>
    <p class="error" role="status">{error}</p>
    <ActionHints hints={[
      { button: "l1", label: "◀" },
      { button: "r1", label: "▶" },
      { button: "l2", label: "Shift" },
      { button: "r2", label: "Enter" },
      { button: "circle", label: "Close" },
    ]} />
  </footer>
</main>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    height: 100%;
    overflow: hidden;
    background: var(--bg-sheet);
  }
  .osk {
    height: 100vh;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 18px 22px 14px;
    border: 1px solid rgb(var(--fg-rgb) / 0.12);
  }
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .error {
    font-size: calc(14px * var(--text-scale, 1));
    color: #ff9a9c;
  }
</style>
