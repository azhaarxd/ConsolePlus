<script lang="ts">
  import { onMount, tick } from "svelte";
  import { focusManager, focusable } from "../../focus.svelte";
  import { PROFILES, deck, type UserProfile } from "../../state/deck.svelte";
  import { playBack, playSelect } from "../../sound";
  import ProfileAvatar from "../common/ProfileAvatar.svelte";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";
  import type { PowerAction } from "../../types";

  const users = PROFILES.filter(p => p.id !== "guest");
  const slots = [null, ...users];
  const powerActions: { label: string; action: PowerAction }[] = [
    { label: "Enter Rest Mode", action: "sleep" },
    { label: "Shut Down", action: "shutdown" },
    { label: "Restart", action: "restart" },
  ];
  let slot = $state(Math.max(1, slots.findIndex(p => p?.id === deck.activeProfile.id)));
  let menu = $state<"power" | "options" | "guest" | null>(null);
  let committed = $state<string | null>(null);
  let powerFocused = $state(false);
  const selected = $derived(slots[slot]);

  function choose(p: UserProfile) {
    if (committed || deck.profileDissolving) return;
    if (menu) closeMenu();
    committed = p.id;
    deck.selectProfile(p);
  }

  function openMenu(kind: NonNullable<typeof menu>) {
    if (committed || menu) return;
    playSelect();
    menu = kind;
    focusManager.pushScope("login-menu", "login-option-0");
  }

  function closeMenu() {
    if (!menu) return;
    menu = null;
    focusManager.popScope("login-menu");
  }

  function back(event: Event) {
    if (menu) {
      event.preventDefault();
      playBack();
      closeMenu();
    }
  }

  onMount(() => {
    // Keep the signed-in profile centred when returning from Switch User.
    tick().then(() => {
      if (deck.stage === "profile") focusManager.focus("profile-" + (selected?.id ?? "add-user"));
    });
    const options = () => { if (selected && !powerFocused) openMenu("options"); };
    window.addEventListener("consoleplus:back", back);
    window.addEventListener("consoleplus:profile-options", options);
    return () => {
      window.removeEventListener("consoleplus:back", back);
      window.removeEventListener("consoleplus:profile-options", options);
    };
  });
</script>

<section class="login" class:committing={Boolean(committed)} aria-label="Select a local profile">
  <header><h1>Choose a Console+ profile</h1><p>Profiles are local to Console+.</p></header>
  <time>{deck.clockText}</time>

  <div class="track" style="--offset: {-slot * 352}px">
    {#each slots as p, i (p?.id ?? "add-user")}
      {@const active = i === slot}
      <button class="user" class:active class:chosen={p?.id === committed && Boolean(committed)}
        class:distant={Math.abs(i - slot) > 1}
        aria-label={p?.name ?? "Add User"}
        use:focusable={{ id: "profile-" + (p?.id ?? "add-user"), scope: "profile", zone: "profiles",
          row: 0, col: i, downZone: "login-power",
          onFocus: () => { if (!committed) { slot = i; powerFocused = false; } },
          onSelect: () => p ? choose(p) : openMenu("guest") }}>
        <span class="user-image" class:add={!p}>
          {#if p}<ProfileAvatar profile={p} />{:else}<span class="plus">+</span>{/if}
        </span>
        <span class="player-indicator" class:visible={active && !powerFocused}>
          <span>1</span><svg viewBox="0 0 32 20" aria-hidden="true"><path fill="currentColor" d="M6 2c2-1 4-1 6 1h8c2-2 4-2 6-1 3 2 4 7 5 14 0 3-3 4-5 2l-4-5H10l-4 5c-2 2-5 1-5-2C2 9 3 4 6 2Z"/></svg>
        </span>
        <span class="name">{p?.name ?? "Add User"}{#if p?.psPlus}<b aria-label="PlayStation Plus">✚</b>{/if}</span>
      </button>
    {/each}
  </div>
  {#if selected && !powerFocused && !committed}
    <button class="options" onclick={() => openMenu("options")}><i>≡</i> Options</button>
  {/if}
  <button class="login-power" aria-label="Power" use:focusable={{
    id: "login-power", scope: "profile", zone: "login-power", upZone: "profiles",
    onFocus: () => powerFocused = true, onSelect: () => openMenu("power") }}>
    <svg viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true">
      <path d="M14 2v12m-5.6-8a10.3 10.3 0 1 0 11.2 0"/>
    </svg>
  </button>
  <div class="select-hint"><ButtonGlyph button="cross" size={29} /> Select</div>
</section>

{#if menu}
  <div class="menu-scrim">
    <div class="login-menu" role="dialog" aria-modal="true" aria-label={menu === "power" ? "Power" : menu === "guest" ? "Add User" : "Options"}>
      <h2>{menu === "power" ? "Power" : menu === "guest" ? "Add User" : selected?.name}</h2>
      {#if menu === "power"}
        {#each powerActions as item, i}
          <button use:focusable={{ id: "login-option-" + i, scope: "login-menu", zone: "choices", row: i,
            onSelect: () => { closeMenu(); deck.executePowerAction(item.action); } }}>{item.label}</button>
        {/each}
      {:else if menu === "guest"}
        <button use:focusable={{ id: "login-option-0", scope: "login-menu", zone: "choices", row: 0,
            onSelect: () => choose(PROFILES.find(p => p.id === "guest")!) }}>Quick Play as a Guest</button>
      {:else}
        {#each ["online", "busy", "offline"] as status, i}
          <button use:focusable={{ id: "login-option-" + i, scope: "login-menu", zone: "choices", row: i,
            onSelect: () => { deck.setOnlineStatus(status as typeof deck.onlineStatus); playSelect(); closeMenu(); } }}>
            {["Online", "Busy", "Appear Offline"][i]}{#if deck.onlineStatus === status}<span>✓</span>{/if}
          </button>
        {/each}
      {/if}
      <button use:focusable={{ id: "login-cancel", scope: "login-menu", zone: "choices", row: 4,
        onSelect: () => { playBack(); closeMenu(); } }}>Back</button>
    </div>
  </div>
{/if}

<style>
  .login { --profile-center-y: 50.55%; position: absolute; inset: 0; z-index: 40; font-weight: 300; text-align: center; color: #f1f1f4; }
  header { position: absolute; top: 14.35%; width: 100%; }
  h1 { font-size: 55px; line-height: 1.23; font-weight: 300; animation: appear 420ms 55ms ease both; }
  header p { margin-top: 20px; font-size: calc(30px * var(--text-scale, 1)); color: #c1bfc6; animation: appear 430ms 680ms ease both; }
  time { position: absolute; right: 80px; top: 51px; font-size: calc(30px * var(--text-scale, 1)); animation: appear 400ms 620ms ease both; }
  .track { position: absolute; left: 50%; top: var(--profile-center-y); display: flex; transform: translateX(calc(-176px + var(--offset))); transition: transform 330ms cubic-bezier(.2,.72,.24,1); }
  .user { position: relative; width: 352px; height: 212px; margin-top: -106px; cursor: pointer; color: #f0eff4; transition: opacity 260ms; }
  .user.distant { opacity: .38; }
  .user-image { position: absolute; left: 50%; top: 50%; margin: -106px; width: 212px; height: 212px; border-radius: 50%; background: rgba(244,241,248,.07); display: grid; place-items: center; transition: transform 310ms cubic-bezier(.22,.79,.24,1), background-color 240ms; }
  .user-image::before { animation: ring-arrival 180ms 905ms ease both; content: ""; pointer-events: none; position: absolute; inset: -4px; border-radius: 50%; border: 2.5px solid #aaaab3; opacity: 0; transition: opacity 220ms; }
  .active .user-image { --entry-scale: .752; transform: scale(1.33); background: rgba(236,239,249,.20); }
  .user:global([data-focused="true"]) .user-image::before { opacity: .9; }
  .user-image :global(svg), .user-image :global(img), .plus { animation: avatar-in 285ms 330ms cubic-bezier(.18,.76,.24,1) both; }
  .user-image {
    --entry-scale: 1;
    animation: appear 320ms 295ms ease both, focus-arrival 1060ms linear both;
  }
  .plus { font: 500 86px/1 "SST", sans-serif; color: #dddce1; margin-top: -8px; }
  .name { position: absolute; top: 286px; left: 0; right: 0; font-size: calc(30px * var(--text-scale, 1)); display: flex; align-items: center; justify-content: center; gap: 6px; animation: appear 360ms 680ms ease both; }
  .name b { font-size: calc(28px * var(--text-scale, 1)); color: #edb83c; }
  .player-indicator { position: absolute; bottom: 271px; left: 50%; width: 42px; transform: translateX(-50%); display: grid; place-items: center; opacity: 0; color: #c9c8ce; line-height: 1; font-size: calc(17px * var(--text-scale, 1)); transition: opacity 140ms; }
  .player-indicator.visible { opacity: 1; }
  .player-indicator > * { animation: appear 340ms 650ms ease both; }
  .player-indicator svg { width: 42px; height: 30px; }
  .options { position: absolute; top: calc(var(--profile-center-y) + 232px); left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 9px; font-size: calc(23px * var(--text-scale, 1)); font-weight: 500; cursor: pointer; animation: appear 360ms 760ms ease both; }
  .options i { font: 700 30px/23px sans-serif; color: #3d3a40; background: #bcbac0; border-radius: 5px; width: 32px; height: 25px; }
  .login-power { position: absolute; bottom: 29px; left: 50%; margin-left: -36px; width: 72px; height: 72px; display: grid; place-items: center; border-radius: 50%; background: rgb(var(--fg-rgb) / 0.0706); cursor: pointer; animation: appear 400ms 690ms ease both; }
  .login-power:global([data-focused="true"]) { outline: 3px solid #cac9d1; outline-offset: 4px; }
  .login-power svg { width: 46px; height: 46px; }
  .select-hint { position: absolute; right: 44px; bottom: 36px; display: flex; align-items: center; gap: 8px; font-size: calc(23px * var(--text-scale, 1)); font-weight: 500; animation: appear 350ms 780ms ease both; }
  .committing { pointer-events: none; }
  .committing header, .committing time, .committing .login-power, .committing .select-hint, .committing .name,
  .committing .player-indicator, .committing .user:not(.chosen) { animation: vanish 225ms ease both; }
  .committing .chosen .user-image { animation: commit 226ms linear both; }
  .menu-scrim { position: absolute; inset: 0; z-index: 41; display: grid; place-content: center; background: #0008; }
  .login-menu { width: 460px; padding: 30px 28px; text-align: left; background: #26272d; box-shadow: 0 18px 60px #0007; }
  .login-menu h2 { font-size: 33px; font-weight: 300; margin-bottom: 18px; }
  .login-menu button { display: flex; justify-content: space-between; width: 100%; padding: 14px; font-size: calc(24px * var(--text-scale, 1)); border: 2px solid transparent; cursor: pointer; }
  .login-menu button:global([data-focused="true"]) { border-color: #c5c5cb; background: #fff1; }
  @keyframes appear { from { opacity: 0; } to { opacity: 1; } }
  @keyframes avatar-in { from { transform: scale(.38); } to { transform: scale(1); } }
  @keyframes focus-arrival {
    0%, 77% { scale: var(--entry-scale); animation-timing-function: cubic-bezier(.18,.76,.24,1); }
    100% { scale: 1; }
  }
  @keyframes ring-arrival { from { filter: opacity(0); } to { filter: opacity(1); } }
  @keyframes vanish { to { opacity: 0; } }
  @keyframes commit {
    0% { opacity: 1; transform: scale(1.33); animation-timing-function: cubic-bezier(.14,.72,.29,1); }
    68% { opacity: 1; transform: scale(1.65); }
    100% { opacity: 0; transform: scale(1.67); }
  }
</style>
