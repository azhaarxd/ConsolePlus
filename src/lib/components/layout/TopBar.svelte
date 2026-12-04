<script lang="ts">
  import ProfileAvatar from "../common/ProfileAvatar.svelte";
  import { focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { playSelect } from "../../sound";

  const nextDownZone = $derived(
    deck.activeTab === "games" ? "home-tiles" : deck.activeTab === "apps" ? "apps" : "media-tiles"
  );
  const upZone = $derived(deck.actionableToast ? "toast-actions" : undefined);
  const hiddenForIntro = $derived(deck.homeIntroPhase === "pre" || deck.homeIntroPhase === "sweep");
  const hiddenForHubOrLaunch = $derived(
    deck.hubScrolled || deck.overlay === "control-center"
  );
</script>

<header
  class="top-bar"
  class:is-intro-pre={hiddenForIntro}
  class:is-receded={hiddenForHubOrLaunch}
>
  <!-- Left Cluster: Exact 1:1 PS5 Games | Media Tabs aligned to --safe-x -->
  <div class="tabs-cluster">
    <button
      class="tab-btn ps-focus"
      class:is-selected={deck.activeTab === "games"}
      style="--focus-radius: 999px"
      use:focusable={{
        id: "top-tab-games",
        scope: "main",
        zone: "topbar",
        row: 0,
        col: 0,
        downZone: nextDownZone,
        upZone,
        onFocus: () => deck.setHubScrolled(false),
        onSelect: () => deck.setTab("games"),
      }}
    >
      Games
    </button>

    <button
      class="tab-btn ps-focus"
      class:is-selected={deck.activeTab === "media"}
      style="--focus-radius: 999px"
      use:focusable={{
        id: "top-tab-media",
        scope: "main",
        zone: "topbar",
        row: 0,
        col: 1,
        downZone: nextDownZone,
        upZone,
        onFocus: () => deck.setHubScrolled(false),
        onSelect: () => deck.setTab("media"),
      }}
    >
      Media
    </button>

    <button
      class="tab-btn ps-focus"
      class:is-selected={deck.activeTab === "apps"}
      style="--focus-radius: 999px"
      use:focusable={{
        id: "top-tab-apps",
        scope: "main",
        zone: "topbar",
        row: 0,
        col: 2,
        downZone: nextDownZone,
        upZone,
        onFocus: () => deck.setHubScrolled(false),
        onSelect: () => deck.setTab("apps"),
      }}
    >
      Apps
    </button>
  </div>

  <!-- Right Cluster: Exact 1:1 PS5 Order -> Search, Settings, Profile, Clock -->
  <div class="right-cluster">
    <button
      class="bare-icon-btn ps-focus"
      style="--focus-radius: 999px"
      aria-label="Search"
      use:focusable={{
        id: "top-search",
        scope: "main",
        zone: "topbar",
        row: 0,
        col: 2,
        downZone: nextDownZone,
        upZone,
        onFocus: () => deck.setHubScrolled(false),
        onSelect: () => {
          playSelect();
          deck.openOverlay("search");
        },
      }}
    >
      <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.1">
        <circle cx="10.5" cy="10.5" r="6.4" />
        <path d="M15.6 15.6L20.4 20.4" stroke-linecap="round" />
      </svg>
    </button>

    <button
      class="bare-icon-btn ps-focus"
      style="--focus-radius: 999px"
      aria-label="Settings"
      use:focusable={{
        id: "top-settings",
        scope: "main",
        zone: "topbar",
        row: 0,
        col: 3,
        downZone: nextDownZone,
        upZone,
        onFocus: () => deck.setHubScrolled(false),
        onSelect: () => {
          playSelect();
          deck.openOverlay("settings", { editGameId: null });
        },
      }}
    >
      <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor">
        <path
          fill-rule="evenodd"
          clip-rule="evenodd"
          d="M10.6 2.2a1.4 1.4 0 0 1 2.8 0l.28 1.54a7.8 7.8 0 0 1 1.88.78l1.3-.88a1.4 1.4 0 0 1 1.98 1.98l-.88 1.3c.34.6.6 1.23.78 1.88l1.54.28a1.4 1.4 0 0 1 0 2.8l-1.54.28a7.8 7.8 0 0 1-.78 1.88l.88 1.3a1.4 1.4 0 0 1-1.98 1.98l-1.3-.88a7.8 7.8 0 0 1-1.88.78l-.28 1.54a1.4 1.4 0 0 1-2.8 0l-.28-1.54a7.8 7.8 0 0 1-1.88-.78l-1.3.88a1.4 1.4 0 0 1-1.98-1.98l.88-1.3a7.8 7.8 0 0 1-.78-1.88L2.2 13.4a1.4 1.4 0 0 1 0-2.8l1.54-.28c.18-.65.44-1.28.78-1.88l-.88-1.3a1.4 1.4 0 0 1 1.98-1.98l1.3.88c.6-.34 1.23-.6 1.88-.78l.28-1.54ZM12 15.2a3.2 3.2 0 1 0 0-6.4 3.2 3.2 0 0 0 0 6.4Z"
        />
      </svg>
    </button>

    <button
      class="avatar-btn ps-focus"
      style="--focus-radius: 999px"
      aria-label="Profile & Status"
      use:focusable={{
        id: "top-profile",
        scope: "main",
        zone: "topbar",
        row: 0,
        col: 4,
        downZone: nextDownZone,
        upZone,
        onFocus: () => deck.setHubScrolled(false),
        onSelect: () => {
          deck.toggleControlCenter("cc-dock-profile");
        },
      }}
    >
      <span
        class="avatar-circle"
        style="--g1: {deck.activeProfile.gradient[0]}; --g2: {deck.activeProfile.gradient[1]}"
      >
        <ProfileAvatar profile={deck.activeProfile} />
      </span>
      <span
        class="online-indicator"
        class:is-busy={deck.onlineStatus === "busy"}
        class:is-offline={deck.onlineStatus === "offline"}
      ></span>
    </button>

    <time class="clock">{deck.clockText}</time>
  </div>
</header>

<style>
  .top-bar {
    position: relative;
    z-index: 25;
    height: var(--topbar-h);
    min-height: var(--topbar-h);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 82px 0 var(--safe-x);
    opacity: 1;
    transform: translate3d(0, 0, 0);
    transition:
      opacity 540ms var(--ease-ps-expo),
      transform 640ms var(--ease-ps-expo);
    will-change: transform, opacity;
  }

  .top-bar.is-intro-pre {
    opacity: 0;
    transform: translate3d(0, -12px, 0);
    transition: none;
  }

  .top-bar.is-receded {
    opacity: 0;
    transform: translate3d(0, -22px, 0);
    pointer-events: none;
  }

  .tabs-cluster {
    display: flex;
    align-items: center;
    gap: 78px;
  }

  .tab-btn {
    padding: 4px 12px;
    margin: 0 -12px;
    border-radius: var(--radius-pill);
    font-size: 36px;
    font-weight: 300;
    letter-spacing: -0.008em;
    color: rgb(var(--fg-rgb) / 0.54);
    cursor: pointer;
    transition:
      color 220ms ease,
      transform 260ms var(--ease-ps-expo);
  }

  .tab-btn.is-selected {
    color: var(--fg);
    font-weight: 500;
  }

  .right-cluster {
    display: flex;
    align-items: center;
    gap: 62px;
  }

  .bare-icon-btn {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: rgb(var(--fg-rgb) / 0.94);
    cursor: pointer;
  }

  .bare-icon-btn svg { width: 36px; height: 36px; }

  .avatar-btn {
    position: relative;
    width: 42px;
    height: 42px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .avatar-circle {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    background: linear-gradient(140deg, var(--g1), var(--g2));
    border: 1px solid rgb(var(--fg-rgb) / 0.22);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: calc(13px * var(--text-scale, 1));
    font-weight: 500;
    color: var(--fg);
  }

  .online-indicator {
    position: absolute;
    right: -1px;
    bottom: -1px;
    width: 10.5px;
    height: 10.5px;
    border-radius: 50%;
    background: var(--ps-online);
    border: 2px solid var(--bg-deep);
  }

  .online-indicator.is-busy {
    background: var(--ps-amber);
  }

  .online-indicator.is-offline {
    background: rgb(var(--fg-rgb) / 0.38);
  }

  .avatar-circle { background: transparent; border: 0; }
  .clock {
    margin-left: 33px;
    font-size: 36px;
    font-weight: 300;
    letter-spacing: 0.012em;
    color: rgb(var(--fg-rgb) / 0.94);
    font-variant-numeric: tabular-nums;
    line-height: 1;
  }
</style>
