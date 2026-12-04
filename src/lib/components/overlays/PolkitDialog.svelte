<!-- polkit's password prompt, inside the console UI. Shows the oldest waiting request; the
     answer goes to polkit's helper, never anywhere else. -->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { focusManager, focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import OnScreenKeyboard from "../common/OnScreenKeyboard.svelte";

  const view = $derived(deck.polkitRequests[0]);
  let answer = $state("");
  let field = $state<HTMLInputElement>();

  // A new request or a new question starts with an empty field.
  let asked = "";
  $effect(() => {
    const key = view ? `${view.request.cookie}:${view.promptCount}` : "";
    if (key !== asked) {
      asked = key;
      answer = "";
    }
  });

  // The field takes typing from a physical keyboard while the controller is on it, and lets
  // go when the controller moves to the on-screen keys.
  $effect(() => {
    const onField = focusManager.focusedId === "polkit-answer";
    if (onField) field?.focus();
    else if (field && document.activeElement === field) field.blur();
  });

  function submit() {
    if (!view || !view.prompt || view.busy) return;
    const text = answer;
    answer = "";
    deck.respondPolkit(view.request.cookie, text);
  }

  onMount(() => {
    focusManager.pushScope("polkit", "polkit-answer");
  });
  onDestroy(() => {
    answer = "";
    focusManager.popScope("polkit");
  });
</script>

{#if view}
  <div class="scrim" role="presentation">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="polkit-title" aria-describedby="polkit-message">
      <div class="head">
        <svg class="lock" viewBox="0 0 24 24" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
          <rect x="4.5" y="10.5" width="15" height="10" rx="2.5" />
          <path d="M8 10.5V7.5a4 4 0 0 1 8 0v3" stroke-linecap="round" />
        </svg>
        <div>
          <h2 id="polkit-title">Authentication Required</h2>
          <p id="polkit-message">{view.request.message}</p>
        </div>
      </div>

      <label class="answer">
        <span>
          {view.prompt?.text.replace(/:\s*$/, "") || "Password"} for
          <strong>{view.request.userName}</strong>{#if view.request.userName !== view.request.user}{` (${view.request.user})`}{/if}
        </span>
        <input bind:this={field} bind:value={answer}
          type={view.prompt?.echo ? "text" : "password"} autocomplete="off" spellcheck="false"
          readonly={!view.prompt || view.busy}
          use:focusable={{ id: "polkit-answer", scope: "polkit", zone: "polkit", row: 0, col: 0,
            onSelect: () => focusManager.focus("polkit-osk-key-1-0") }}
          onkeydown={(event) => { if (event.key === "Enter") { event.stopPropagation(); submit(); } }} />
      </label>

      <p class="status" class:is-error={view.message?.error} role="status">
        {#if view.busy}Checking…{:else if view.message}{view.message.text}{:else if !view.prompt}Waiting for the system…{/if}
      </p>

      <OnScreenKeyboard id="polkit-osk" scope="polkit" zone="polkit" startRow={1} doneLabel="OK"
        oninput={(text) => { if (view?.prompt && !view.busy) answer += text; }}
        ondelete={() => { answer = Array.from(answer).slice(0, -1).join(""); }}
        ondone={submit} />

      <div class="buttons">
        <button class="ps-btn ps-focus" use:focusable={{ id: "polkit-cancel", scope: "polkit", zone: "polkit", row: 6, col: 0,
          onSelect: () => deck.cancelPolkit() }}>Cancel</button>
        <button class="ps-btn is-primary ps-focus" disabled={!view.prompt || view.busy || !answer}
          use:focusable={{ id: "polkit-ok", scope: "polkit", zone: "polkit", row: 6, col: 9, onSelect: submit }}>Authenticate</button>
      </div>
      {#if deck.polkitRequests.length > 1}
        <p class="more">{deck.polkitRequests.length - 1} more waiting</p>
      {/if}
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 120;
    display: grid;
    place-items: center;
    background: rgb(var(--shade-rgb) / 0.72);
    animation: fade 180ms ease-out;
  }
  .dialog {
    width: 720px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 30px 32px 26px;
    border-radius: var(--radius-lg);
    background: var(--bg-sheet);
    border: 1px solid rgb(var(--fg-rgb) / 0.1);
    box-shadow: 0 30px 80px rgb(var(--shade-rgb) / 0.7);
  }
  .head {
    display: flex;
    gap: 18px;
    align-items: flex-start;
  }
  .lock {
    flex: none;
    margin-top: 2px;
    color: var(--accent);
  }
  h2 {
    font-size: calc(24px * var(--text-scale, 1));
    font-weight: 400;
  }
  .head p {
    margin-top: 6px;
    font-size: calc(16px * var(--text-scale, 1));
    font-weight: 300;
    line-height: 1.45;
    color: var(--text-secondary);
  }
  .answer {
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: calc(15px * var(--text-scale, 1));
    color: var(--text-secondary);
  }
  .answer strong {
    font-weight: 500;
    color: var(--text-primary);
  }
  input {
    height: 48px;
    padding: 0 16px;
    border-radius: 10px;
    border: 1px solid rgb(var(--fg-rgb) / 0.16);
    background: rgb(var(--shade-rgb) / 0.35);
    color: var(--text-primary);
    font-size: calc(20px * var(--text-scale, 1));
    letter-spacing: 0.08em;
  }
  input:read-only {
    opacity: 0.6;
  }
  .status {
    min-height: 20px;
    font-size: calc(15px * var(--text-scale, 1));
    color: var(--text-secondary);
  }
  .status.is-error {
    color: #ff9a9c;
  }
  .buttons {
    display: flex;
    justify-content: space-between;
  }
  .ps-btn:disabled {
    opacity: 0.45;
  }
  .more {
    font-size: calc(13px * var(--text-scale, 1));
    color: var(--text-muted);
    text-align: right;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
</style>
