<script lang="ts">
  import { sourceLabel } from "../../gameSource";
  import DesktopSettings from "./DesktopSettings.svelte";
  import AchievementSettings from "./AchievementSettings.svelte";
  import LibrarySettings from "./LibrarySettings.svelte";
  import MediaSettings from "./MediaSettings.svelte";
  import ThemesSettings from "./ThemesSettings.svelte";
  import SystemSettings, { type SystemPage } from "./SystemSettings.svelte";
  import DeviceSettings from "./DeviceSettings.svelte";
  import ControllerSettings from "./ControllerSettings.svelte";
  import { onMount } from "svelte";
  import { IS_MOCK } from "../../api";
  import { focusManager, focusable } from "../../focus.svelte";
  import { controllerState } from "../../input.svelte";
  import { FACE_LABELS, prompts, SHOULDER_LABELS } from "../../prompts.svelte";
  import { deck } from "../../state/deck.svelte";
  import { playBack, playMove, playSelect } from "../../sound";
  import type { ControllerButton, Game, WakeTheme } from "../../types";
  import ActionHints from "../common/ActionHints.svelte";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";
  import ChoiceRow from "../common/ChoiceRow.svelte";
  import Slider from "../common/Slider.svelte";
  import Toggle from "../common/Toggle.svelte";
  import ControllerBlueprint from "../common/ControllerBlueprint.svelte";
  import ProfileAvatar from "../common/ProfileAvatar.svelte";

  type Section = NonNullable<typeof deck.settingsInitialSection>;

  let activeSubpage = $state<Section | null>(
    deck.settingsEditGameId ? "games" : deck.settingsInitialSection
  );
  let navDirection = $state<"push" | "pop">("push");

  let editingId = $state<string | null>(deck.settingsEditGameId);
  let isCreatingNew = $state<boolean>(false);

  let formTitle = $state("");
  let formSource = $state<Game["source"]>("custom");
  let formLaunchCmd = $state("");
  let formWorkingDir = $state("");
  let formEnvText = $state("");
  let formUseGamescope = $state(true);
  let formGamescopeArgs = $state("-W 2560 -H 1440 -r 120 -f");
  let formGridArt = $state("");
  let formHeroArt = $state("");
  let formLogoArt = $state("");
  let formMusicArt = $state("");

  let apiKeyInput = $state(deck.settings.steamGridDbKey ?? "");
  let showApiKey = $state(false);

  let titleInputEl = $state<HTMLInputElement | null>(null);
  let cmdInputEl = $state<HTMLInputElement | null>(null);
  let dirInputEl = $state<HTMLInputElement | null>(null);
  let envInputEl = $state<HTMLInputElement | null>(null);
  let gsArgsInputEl = $state<HTMLInputElement | null>(null);
  let gridArtInputEl = $state<HTMLInputElement | null>(null);
  let heroArtInputEl = $state<HTMLInputElement | null>(null);
  let logoArtInputEl = $state<HTMLInputElement | null>(null);
  let musicArtInputEl = $state<HTMLInputElement | null>(null);
  let sgdInputEl = $state<HTMLInputElement | null>(null);
  let avatarInputEl = $state<HTMLInputElement | null>(null);
  let avatarBusy = $state(false);

  const ACCENT_PRESETS = [
    { name: "PlayStation Blue", hex: "#0070d1" },
    { name: "PS Deep Blue", hex: "#00439c" },
    { name: "DualSense Cyan", hex: "#00a8ff" },
    { name: "PS Plus Gold", hex: "#f5b618" },
    { name: "Astro Indigo", hex: "#5865f2" },
    { name: "Crimson Red", hex: "#ef4444" },
    { name: "PSN Online", hex: "#00d66c" },
    { name: "Platinum", hex: "#cfd5df" },
  ];

  const WAKE_THEMES: {
    id: WakeTheme;
    name: string;
    description: string;
    background: string;
    wave: string;
    particle: string;
  }[] = [
    { id: "cobalt", name: "Cobalt", description: "PlayStation blue", background: "#02091d", wave: "#a4c7ff", particle: "#e9f2ff" },
    { id: "aurora", name: "Aurora", description: "Arctic teal", background: "#03151c", wave: "#8effe1", particle: "#d8fff6" },
    { id: "violet", name: "Violet", description: "Nebula purple", background: "#0b0820", wave: "#c7b0ff", particle: "#f0e5ff" },
    { id: "ember", name: "Ember", description: "Warm sunset", background: "#160b0d", wave: "#ffbe85", particle: "#fff0d6" },
  ];

  const SOURCES: Game["source"][] = ["custom", "lutris", "drive"];

  const ALL_TEST_BUTTONS: ControllerButton[] = [
    "up",
    "down",
    "left",
    "right",
    "cross",
    "circle",
    "square",
    "triangle",
    "l1",
    "r1",
    "l2",
    "r2",
    "share",
    "options",
    "ps",
  ];

  // Authentic 1:1 PS5 System Settings Category Order
  const CATEGORIES: { id: Section; title: string }[] = [
    { id: "modes", title: "Modes" },
    { id: "network", title: "Network" },
    { id: "bluetooth", title: "Bluetooth" },
    { id: "displays", title: "Displays and Brightness" },
    { id: "appearance", title: "Sound and Screen" },
    { id: "notifications", title: "Notifications" },
    { id: "apps", title: "Desktop Apps and Windows" },
    { id: "defaults", title: "Default Apps" },
    { id: "controller", title: "Accessories" },
    { id: "accessibility", title: "Accessibility" },
    { id: "input", title: "Keyboard, Mouse and Touchpad" },
    { id: "users", title: "Local Profiles" },
    { id: "themes", title: "Themes and Plugins" },
    { id: "theme", title: "Wake Screen Colours" },
    { id: "power", title: "Power and Battery" },
    { id: "datetime", title: "Date and Time" },
    { id: "storage", title: "Storage" },
    { id: "achievements", title: "Achievements" },
    { id: "library", title: "Game Library Sources" },
    { id: "media", title: "Media and Phone Remote" },
    { id: "games", title: "Saved Data and Game/App Settings" },
    { id: "integrations", title: "Game Artwork" },
    { id: "system", title: "About" },
  ];

  /** The open SystemSettings page, asked first when Circle is pressed. */
  let systemPage = $state<SystemSettings>();
  /** Accessories, while it shows controller setup. */
  let controllerPage = $state<ControllerSettings>();
  let achievementPage = $state<AchievementSettings>();
  let libraryPage = $state<LibrarySettings>();
  let themesPage = $state<ThemesSettings>();

  /** Pages drawn by SystemSettings. */
  const SYSTEM_PAGES: Partial<Record<Section, SystemPage>> = {
    modes: "modes", notifications: "notifications", defaults: "defaults", input: "input",
    power: "power", datetime: "datetime", storage: "storage", accessibility: "accessibility",
  };

  /** Stroke icons for categories that have no drawing of their own below. */
  const CATEGORY_ICONS: Partial<Record<Section, string>> = {
    modes: "M4 7h10M18 7h2M4 17h2M10 17h10M16 4.8v4.4M8 14.8v4.4",
    bluetooth: "M7 7l10 10-5 4V3l5 4L7 17",
    displays: "M3.5 5h17v11h-17zM9 20h6M12 16v4",
    notifications: "M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5h4",
    apps: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    defaults: "M12 3l2.6 5.6 6 .7-4.5 4.1 1.2 6L12 16.4 6.7 19.4l1.2-6L3.4 9.3l6-.7z",
    controller: "M7 9h10a4 4 0 0 1 4 4v1a3 3 0 0 1-5.4 1.8L14.5 14h-5l-1.1 1.8A3 3 0 0 1 3 14v-1a4 4 0 0 1 4-4zM8 11.5v3M6.5 13h3",
    input: "M3 7h18v10H3zM7 11h1M10 11h1M13 11h1M16 11h1M8 14h8",
    power: "M3 8h15v8H3zM18 11h2v2h-2M6 10.5v3M9 10.5v3M12 10.5v3",
    datetime: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM12 7.5V12l3 2",
    storage: "M4 6.5h16v4H4zM4 13.5h16v4H4zM7 8.5h.01M7 15.5h.01",
    library: "M5 4.5h3.5v15H5zM10.5 4.5H14v15h-3.5zM16 5.6l3.3-.9 3.2 14.4-3.3.9z",
    media: "M8 3.5h8a1.5 1.5 0 0 1 1.5 1.5v14a1.5 1.5 0 0 1-1.5 1.5H8A1.5 1.5 0 0 1 6.5 19V5A1.5 1.5 0 0 1 8 3.5zM12 7.5v4M10 9.5h4M11 17h2",
    accessibility: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM12 7.3h.01M7.8 10.2l4.2 1 4.2-1M12 11.2v3l-2.2 3.4M12 14.2l2.2 3.4",
  };

  /** The test grid names buttons where they are on the pad, in the pad's own labels. */
  function testLabel(button: ControllerButton): string {
    const face = ({ cross: "south", circle: "east", square: "west", triangle: "north" } as const)[button as "cross"];
    if (face) return prompts.family === "generic" ? face.toUpperCase() : FACE_LABELS[prompts.family][face];
    if (button === "l1" || button === "r1" || button === "l2" || button === "r2") return SHOULDER_LABELS[prompts.family][button];
    if (button === "ps") return prompts.family === "playstation" ? "PS" : prompts.family === "nintendo" ? "HOME" : "GUIDE";
    return button.toUpperCase();
  }

  function cycleEffects() {
    const modes = ["system", "full", "reduced", "off"] as const;
    const next = (modes.indexOf(deck.settings.effects ?? "system") + 1) % modes.length;
    void deck.updateSettings({ effects: modes[next] });
  }

  function drillInto(sec: Section) {
    playSelect();
    navDirection = "push";
    activeSubpage = sec;
    queueMicrotask(() => {
      focusManager.focusZone("settings-content", undefined, false);
    });
  }

  function stepBackToCategories() {
    if (!activeSubpage) {
      deck.closeOverlay();
      return;
    }
    const prev = activeSubpage;
    playBack();
    navDirection = "pop";
    activeSubpage = null;
    editingId = null;
    isCreatingNew = false;
    queueMicrotask(() => {
      focusManager.focus(`set-cat-${prev}`, { playSound: false });
    });
  }

  function populateEditorFromGame(g: Game) {
    editingId = g.id;
    isCreatingNew = false;
    formTitle = g.title;
    formSource = g.source;
    formLaunchCmd = g.launchCmd;
    formWorkingDir = g.workingDir ?? "";
    formEnvText = g.env
      ? Object.entries(g.env)
          .map(([k, v]) => `${k}=${v}`)
          .join(", ")
      : "";
    formUseGamescope = g.useGamescope;
    formGamescopeArgs = g.gamescopeArgs ?? "-W 2560 -H 1440 -f";
    formGridArt = g.art.grid ?? "";
    formHeroArt = g.art.hero ?? "";
    formLogoArt = g.art.logo ?? "";
    formMusicArt = g.art.music ?? "";
  }

  function startNewGameForm() {
    editingId = null;
    isCreatingNew = true;
    formTitle = "";
    formSource = "custom";
    formLaunchCmd = "";
    formWorkingDir = "";
    formEnvText = "MANGOHUD=1";
    formUseGamescope = true;
    formGamescopeArgs = "-W 2560 -H 1440 -r 120 -f";
    formGridArt = "";
    formHeroArt = "";
    formLogoArt = "";
    formMusicArt = "";
  }

  $effect(() => {
    if (deck.settingsEditGameId) {
      const target = deck.games.find((g) => g.id === deck.settingsEditGameId);
      if (target) {
        activeSubpage = "games";
        populateEditorFromGame(target);
      }
    } else if (
      deck.settingsInitialSection === "controller" ||
      deck.settingsInitialSection === "integrations"
    ) {
      activeSubpage = deck.settingsInitialSection;
    }
  });

  function parseEnvString(raw: string): Record<string, string> | undefined {
    const entries = raw
      .split(/[,;\n]+/)
      .map((s) => s.trim())
      .filter(Boolean);
    if (entries.length === 0) return undefined;
    const out: Record<string, string> = {};
    for (const pair of entries) {
      const eq = pair.indexOf("=");
      if (eq > 0) {
        out[pair.slice(0, eq).trim()] = pair.slice(eq + 1).trim();
      }
    }
    return Object.keys(out).length > 0 ? out : undefined;
  }

  async function changeProfilePhoto(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    if (!file.type.startsWith("image/")) {
      deck.reportCommandError("Could not update profile photo", new Error("Choose an image file."));
      return;
    }
    if (file.size > 12 * 1024 * 1024) {
      deck.reportCommandError("Could not update profile photo", new Error("Choose an image smaller than 12 MiB."));
      return;
    }

    avatarBusy = true;
    try {
      const bitmap = await createImageBitmap(file);
      try {
        const size = 512;
        const crop = Math.min(bitmap.width, bitmap.height);
        const canvas = document.createElement("canvas");
        canvas.width = size;
        canvas.height = size;
        const context = canvas.getContext("2d");
        if (!context) throw new Error("Image processing is unavailable.");
        context.drawImage(
          bitmap,
          (bitmap.width - crop) / 2,
          (bitmap.height - crop) / 2,
          crop,
          crop,
          0,
          0,
          size,
          size,
        );
        deck.updateProfileAvatar(canvas.toDataURL("image/jpeg", 0.86));
        playSelect();
      } finally {
        bitmap.close();
      }
    } catch (error) {
      deck.reportCommandError("Could not update profile photo", error);
    } finally {
      avatarBusy = false;
    }
  }

  async function saveGameForm() {
    if (!formTitle.trim() || !formLaunchCmd.trim()) {
      deck.pushToast({
        title: "Title and Launch Command are required",
        kind: "info",
      });
      return;
    }

    playSelect();
    const payload = {
      title: formTitle.trim(),
      source: formSource,
      launchCmd: formLaunchCmd.trim(),
      workingDir: formWorkingDir.trim() || undefined,
      env: parseEnvString(formEnvText),
      useGamescope: formUseGamescope,
      gamescopeArgs: formUseGamescope ? formGamescopeArgs.trim() || undefined : undefined,
      art: {
        grid: formGridArt.trim() || undefined,
        hero: formHeroArt.trim() || undefined,
        logo: formLogoArt.trim() || undefined,
        music: formMusicArt.trim() || undefined,
      },
    };

    try {
      if (editingId && !isCreatingNew) {
        const existing = deck.games.find((g) => g.id === editingId);
        if (existing) {
          await deck.saveEditedGame({
            ...existing,
            ...payload,
          });
          deck.pushToast({ title: `Saved ${payload.title}`, kind: "info" });
        }
      } else {
        const created = await deck.createGame(payload);
        populateEditorFromGame(created);
        deck.pushToast({ title: `Added ${created.title}`, kind: "info" });
      }
    } catch (error) {
      deck.reportCommandError("Could not save the game", error);
    }
  }

  onMount(() => {
    const onBack = (ev: Event) => {
      if (deck.overlay !== "settings") return;
      if (activeSubpage !== null) {
        ev.preventDefault();
        if (systemPage?.back() || controllerPage?.back() || libraryPage?.back() || achievementPage?.back() || themesPage?.back()) return;
        stepBackToCategories();
      }
    };
    window.addEventListener("consoleplus:back", onBack);
    return () => window.removeEventListener("consoleplus:back", onBack);
  });
</script>

<div class="ps-settings-page">

  <!-- PS5 Settings Top Header aligned strictly to --safe-x -->
  <header class="settings-header">
    <div class="title-crumbs">
      {#if activeSubpage}
        <button class="back-crumb" onclick={stepBackToCategories}>‹ Settings</button>
        <h1>{CATEGORIES.find((c) => c.id === activeSubpage)?.title}</h1>
      {:else}
        <div class="ps-settings-title-row">
          <svg viewBox="0 0 24 24" width="28" height="28" fill="currentColor" aria-hidden="true">
            <path
              fill-rule="evenodd"
              clip-rule="evenodd"
              d="M10.6 2.2a1.4 1.4 0 0 1 2.8 0l.28 1.54a7.8 7.8 0 0 1 1.88.78l1.3-.88a1.4 1.4 0 0 1 1.98 1.98l-.88 1.3c.34.6.6 1.23.78 1.88l1.54.28a1.4 1.4 0 0 1 0 2.8l-1.54.28a7.8 7.8 0 0 1-.78 1.88l.88 1.3a1.4 1.4 0 0 1-1.98 1.98l-1.3-.88a7.8 7.8 0 0 1-1.88.78l-.28 1.54a1.4 1.4 0 0 1-2.8 0l-.28-1.54a7.8 7.8 0 0 1-1.88-.78l-1.3.88a1.4 1.4 0 0 1-1.98-1.98l.88-1.3a7.8 7.8 0 0 1-.78-1.88L2.2 13.4a1.4 1.4 0 0 1 0-2.8l1.54-.28c.18-.65.44-1.28.78-1.88l-.88-1.3a1.4 1.4 0 0 1 1.98-1.98l1.3.88c.6-.34 1.23-.6 1.88-.78l.28-1.54ZM12 15.2a3.2 3.2 0 1 0 0-6.4 3.2 3.2 0 0 0 0 6.4Z"
            />
          </svg>
          <h1>Settings</h1>
        </div>
      {/if}
    </div>
    <time class="clock">{deck.clockText}</time>
  </header>

  {#if !activeSubpage}
    <main class="root-categories" data-focus-scroll class:is-pop={navDirection === "pop"}>
      {#each CATEGORIES as cat, idx (cat.id)}
        <button
          class="category-row ps-focus"
          style="--focus-radius: 3px"
          use:focusable={{
            id: `set-cat-${cat.id}`,
            scope: "settings",
            zone: "settings-root",
            row: idx,
            col: 0,
            onSelect: () => drillInto(cat.id),
          }}
        >
          <span class="cat-icon">
            {#if cat.id === "users"}
              <svg viewBox="0 0 24 24" width="21" height="21" fill="currentColor">
                <circle cx="12" cy="8" r="3.8" />
                <path d="M4.5 19.5c0-3.3 3.4-5.5 7.5-5.5s7.5 2.2 7.5 5.5v1h-15v-1Z" />
              </svg>
            {:else if cat.id === "network"}
              <svg viewBox="0 0 24 24" width="20" height="20" fill="currentColor">
                <path d="M12 4.5C7 4.5 2.7 6.6 0 10l12 11.5L24 10c-2.7-3.4-7-5.5-12-5.5Z" />
              </svg>
            {:else if cat.id === "system"}
              <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="1.9">
                <rect x="4" y="4" width="16" height="16" rx="3" />
                <path d="M9 12h6M12 9v6" stroke-linecap="round" />
              </svg>
            {:else if cat.id === "games"}
              <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="1.8">
                <rect x="3" y="3" width="7.5" height="7.5" rx="2" />
                <rect x="13.5" y="3" width="7.5" height="7.5" rx="2" />
                <rect x="3" y="13.5" width="7.5" height="7.5" rx="2" />
                <rect x="13.5" y="13.5" width="7.5" height="7.5" rx="2" />
              </svg>
            {:else if cat.id === "appearance"}
              <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="1.8">
                <rect x="2.5" y="4" width="19" height="13" rx="2" />
                <path d="M8 20h8M12 17v3" stroke-linecap="round" />
              </svg>
            {:else if cat.id === "theme"}
              <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="1.8">
                <path d="M2 15c4-5 7 5 11 0s7 5 11 0" stroke-linecap="round" />
                <path d="M2 19c4-5 7 5 11 0s7 5 11 0" stroke-linecap="round" opacity=".55" />
              </svg>
            {:else if CATEGORY_ICONS[cat.id]}
              <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <path d={CATEGORY_ICONS[cat.id]} />
              </svg>
            {:else if cat.id === "integrations"}
              <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="1.8">
                <rect x="3" y="4" width="18" height="16" rx="3" />
                <circle cx="8.5" cy="9.5" r="1.8" />
                <path d="M21 15l-4.5-4.5L7 20" />
              </svg>
            {:else}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor">
                <path d="M6.8 16.5c-1.4 0-2.3-1-2.3-2.3 0-1.2.4-3.1 1.1-4.5.7-1.2 1.8-1.7 3.1-1.7h6.6c1.3 0 2.4.5 3.1 1.7.7 1.4 1.1 3.3 1.1 4.5 0 1.3-.9 2.3-2.3 2.3-.9 0-1.6-.4-2.1-1.1l-1.1-1.4H10l-1.1 1.4c-.5.7-1.2 1.1-2.1 1.1Z" />
              </svg>
            {/if}
          </span>

          <div class="cat-copy">
            <strong>{cat.title}</strong>
          </div>

          <span class="chevron">›</span>
        </button>
      {/each}
    </main>
  {:else}
    <main class="subpage-stage" data-focus-scroll>
      {#if activeSubpage === "users"}
        <div class="narrow-pane">
          <button
            class="ps-btn ps-focus"
            style="--focus-radius: 999px"
            use:focusable={{
              id: "usr-back",
              scope: "settings",
              zone: "settings-content",
              row: 0,
              col: 0,
              onSelect: stepBackToCategories,
            }}
          >
            ‹ Categories
          </button>

          <div class="info-card">
            <div class="row-between">
              <span>Signed-In User</span>
              <strong>{deck.activeProfile.name} ({deck.activeProfile.handle})</strong>
            </div>
            <div class="row-between">
              <span>Trophy Level</span>
              <strong>Level {deck.trophyCabinet.level}</strong>
            </div>
          </div>

          <div class="profile-photo-setting">
            <span
              class="profile-photo-preview"
              style="--g1: {deck.activeProfile.gradient[0]}; --g2: {deck.activeProfile.gradient[1]}"
            >
              <ProfileAvatar profile={deck.activeProfile} />
            </span>
            <div class="profile-photo-copy">
              <strong>Profile Photo</strong>
              <span>Choose an image from this device. It is saved only for this Console+ profile.</span>
            </div>
            <button
              class="ps-btn ps-focus"
              style="--focus-radius: 999px"
              disabled={avatarBusy}
              use:focusable={{
                id: "usr-photo",
                scope: "settings",
                zone: "settings-content",
                row: 3,
                col: 0,
                onSelect: () => avatarInputEl?.click(),
              }}
            >
              {avatarBusy ? "Preparing…" : "Change Photo"}
            </button>
            {#if deck.activeProfile.avatarUrl}
              <button
                class="ps-btn ps-focus"
                style="--focus-radius: 999px"
                use:focusable={{
                  id: "usr-photo-reset",
                  scope: "settings",
                  zone: "settings-content",
                  row: 4,
                  col: 0,
                  onSelect: () => {
                    try {
                      deck.updateProfileAvatar(null);
                      playSelect();
                    } catch (error) {
                      deck.reportCommandError("Could not reset profile photo", error);
                    }
                  },
                }}
              >
                Reset Photo
              </button>
            {/if}
            <input
              class="visually-hidden"
              bind:this={avatarInputEl}
              type="file"
              accept="image/*"
              aria-label="Choose a profile photo"
              onchange={changeProfilePhoto}
            />
          </div>

          <button
            class="option-row ps-focus"
            style="--focus-radius: 12px"
            use:focusable={{
              id: "usr-presence",
              scope: "settings",
              zone: "settings-content",
              row: 1,
              col: 0,
              onSelect: () => {
                playSelect();
                deck.setOnlineStatus(
                  deck.onlineStatus === "online"
                    ? "busy"
                    : deck.onlineStatus === "busy"
                      ? "offline"
                      : "online"
                );
              },
            }}
          >
            <div class="row-between">
              <span>Online Status</span>
              <strong>{deck.onlineStatus.toUpperCase()}</strong>
            </div>
          </button>

          <button
            class="option-row ps-focus"
            style="--focus-radius: 12px"
            use:focusable={{
              id: "usr-switch",
              scope: "settings",
              zone: "settings-content",
              row: 2,
              col: 0,
              onSelect: () => {
                playSelect();
                deck.switchProfileScreen();
              },
            }}
          >
            <div class="row-between">
              <span>Switch User</span>
              <strong>›</strong>
            </div>
          </button>
        </div>
      {:else if activeSubpage === "apps" || activeSubpage === "displays"}
        <div class="narrow-pane">
          <button class="ps-btn ps-focus" use:focusable={{
            id: "desktop-back", scope: "settings", zone: "settings-content", row: 0, col: 0, onSelect: stepBackToCategories,
          }}>‹ Categories</button>
          {#key activeSubpage}
            {#if activeSubpage === "displays"}<SystemSettings kind="light" startRow={1} />{/if}
            <DesktopSettings kind={activeSubpage} startRow={activeSubpage === "displays" ? 10 : 0} />
          {/key}
        </div>
      {:else if SYSTEM_PAGES[activeSubpage]}
        <div class="narrow-pane">
          <button class="ps-btn ps-focus" style="--focus-radius: 999px" use:focusable={{
            id: "system-page-back", scope: "settings", zone: "settings-content", row: 0, col: 0, onSelect: stepBackToCategories,
          }}>‹ Categories</button>
          {#key activeSubpage}<SystemSettings bind:this={systemPage} kind={SYSTEM_PAGES[activeSubpage]!} startRow={1} />{/key}
        </div>
      {:else if activeSubpage === "achievements"}
        <div class="narrow-pane">
          <button class="ps-btn ps-focus" use:focusable={{ id: "achievement-back", scope: "settings", zone: "settings-content", row: 0, col: 0, onSelect: stepBackToCategories }}>‹ Categories</button>
          <AchievementSettings bind:this={achievementPage} />
        </div>
      {:else if activeSubpage === "library"}
        <div class="narrow-pane">
          <button class="ps-btn ps-focus" style="--focus-radius: 999px" use:focusable={{
            id: "library-back", scope: "settings", zone: "settings-content", row: 0, col: 0, onSelect: stepBackToCategories,
          }}>‹ Categories</button>
          <LibrarySettings bind:this={libraryPage} startRow={1} />
        </div>
      {:else if activeSubpage === "media"}
        <div class="narrow-pane">
          <button class="ps-btn ps-focus" style="--focus-radius: 999px" use:focusable={{
            id: "media-back", scope: "settings", zone: "settings-content", row: 0, col: 0, onSelect: stepBackToCategories,
          }}>‹ Categories</button>
          <MediaSettings startRow={1} />
        </div>
      {:else if activeSubpage === "themes"}
        <div class="narrow-pane">
          <button class="ps-btn ps-focus" style="--focus-radius: 999px" use:focusable={{
            id: "themes-back", scope: "settings", zone: "settings-content", row: 0, col: 0, onSelect: stepBackToCategories,
          }}>‹ Categories</button>
          <ThemesSettings bind:this={themesPage} startRow={1} />
        </div>
      {:else if activeSubpage === "bluetooth"}
        <div class="narrow-pane">
          <button class="ps-btn ps-focus" style="--focus-radius: 999px" use:focusable={{
            id: "bt-back", scope: "settings", zone: "settings-content", row: 0, col: 0, onSelect: stepBackToCategories,
          }}>‹ Categories</button>
          <DeviceSettings kind="bluetooth" devices="all" />
        </div>
      {:else if activeSubpage === "network"}
        <div class="narrow-pane">
          <button
            class="ps-btn ps-focus"
            style="--focus-radius: 999px"
            use:focusable={{
              id: "net-back",
              scope: "settings",
              zone: "settings-content",
              row: 0,
              col: 0,
              onSelect: stepBackToCategories,
            }}
          >
            ‹ Categories
          </button>

          <DeviceSettings kind="network" />
        </div>
      {:else if activeSubpage === "system"}
        <div class="narrow-pane">
          <button
            class="ps-btn ps-focus"
            style="--focus-radius: 999px"
            use:focusable={{
              id: "sys-back",
              scope: "settings",
              zone: "settings-content",
              row: 0,
              col: 0,
              onSelect: stepBackToCategories,
            }}
          >
            ‹ Categories
          </button>

          <SystemSettings kind="about" startRow={1} />
          <div class="info-card">
            <div class="row-between">
              <span>Console Shell</span>
              <strong>Console+ desktop shell</strong>
            </div>
            <div class="row-between">
              <span>Session Environment</span>
              <strong>{deck.consoleSession ? "Dedicated Console Session" : "Hyprland Wayland"}</strong>
            </div>
            <div class="row-between">
              <span>Installed Games</span>
              <strong>{deck.games.length} Titles ({deck.totalPlaytimeHours}h Played)</strong>
            </div>
            <div class="row-between">
              <span>Power Source</span>
              <strong>
                {deck.systemStatus.battery
                  ? `${deck.systemStatus.battery.percent}%${deck.systemStatus.battery.charging ? " (Charging)" : ""}`
                  : "AC Mains"}
              </strong>
            </div>
          </div>
        </div>
      {:else if activeSubpage === "games"}
        <div class="games-split">
          <div class="games-left">
            <div class="btn-strip">
              <button
                class="ps-btn ps-focus"
                style="--focus-radius: 999px"
                use:focusable={{
                  id: "set-back-btn",
                  scope: "settings",
                  zone: "settings-content",
                  row: 0,
                  col: 0,
                  onSelect: stepBackToCategories,
                }}
              >
                ‹ Categories
              </button>

              <button
                class="ps-btn is-primary ps-focus"
                style="--focus-radius: 999px"
                use:focusable={{
                  id: "set-add-game",
                  scope: "settings",
                  zone: "settings-content",
                  row: 0,
                  col: 1,
                  onSelect: () => {
                    playSelect();
                    startNewGameForm();
                  },
                }}
              >
                + Add Game
              </button>

              {#if IS_MOCK}
                <button
                  class="ps-btn ps-focus"
                  style="--focus-radius: 999px"
                  use:focusable={{
                    id: "set-mock-scan",
                    scope: "settings",
                    zone: "settings-content",
                    row: 0,
                    col: 2,
                    onSelect: () => deck.triggerMockDriveDiscovery(),
                  }}
                >
                  Test Toast
                </button>
              {/if}
            </div>

            <div class="game-list" data-focus-scroll>
              {#each deck.games as g, idx (g.id)}
                <button
                  class="game-item ps-focus"
                  class:is-selected={editingId === g.id && !isCreatingNew}
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: `set-game-${g.id}`,
                    scope: "settings",
                    zone: "settings-content",
                    row: idx + 1,
                    col: 0,
                    onSelect: () => {
                      playSelect();
                      populateEditorFromGame(g);
                    },
                  }}
                >
                  {#if g.art.grid}
                    <img src={g.art.grid} alt="" class="thumb" />
                  {/if}
                  <div class="item-meta">
                    <strong>{g.title}</strong>
                    <span>{sourceLabel(g)} • {g.useGamescope ? "Gamescope" : "Wayland"}</span>
                  </div>
                </button>
              {/each}
            </div>
          </div>

          <div class="games-right">
            {#if isCreatingNew || editingId}
              <div class="form-grid">
                <div
                  class="input-row ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-title",
                    scope: "settings",
                    zone: "settings-content",
                    row: 1,
                    col: 3,
                    onSelect: () => titleInputEl?.focus(),
                  }}
                >
                  <label for="f-title">Title (<ButtonGlyph button="cross" size={16} /> to type, Esc when done)</label>
                  <input id="f-title" bind:this={titleInputEl} bind:value={formTitle} placeholder="God of War III Remastered" />
                </div>

                <button
                  class="input-row is-toggle ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-source",
                    scope: "settings",
                    zone: "settings-content",
                    row: 2,
                    col: 3,
                    onSelect: () => {
                      // Steam, emulated and cloud games keep their source: it decides how they launch.
                      if (!SOURCES.includes(formSource)) return;
                      playMove();
                      const nextIdx = (SOURCES.indexOf(formSource) + 1) % SOURCES.length;
                      formSource = SOURCES[nextIdx];
                    },
                  }}
                >
                  <span class="lbl">Source</span>
                  <strong>{formSource.toUpperCase()}</strong>
                </button>

                <div
                  class="input-row ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-cmd",
                    scope: "settings",
                    zone: "settings-content",
                    row: 3,
                    col: 3,
                    onSelect: () => cmdInputEl?.focus(),
                  }}
                >
                  <label for="f-cmd">Launch Command</label>
                  <input id="f-cmd" bind:this={cmdInputEl} bind:value={formLaunchCmd} placeholder="/path/to/launcher" />
                </div>

                <div
                  class="input-row ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-dir",
                    scope: "settings",
                    zone: "settings-content",
                    row: 4,
                    col: 3,
                    onSelect: () => dirInputEl?.focus(),
                  }}
                >
                  <label for="f-dir">Working Directory</label>
                  <input id="f-dir" bind:this={dirInputEl} bind:value={formWorkingDir} placeholder="/home/user/Games/..." />
                </div>

                <div
                  class="input-row ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-env",
                    scope: "settings",
                    zone: "settings-content",
                    row: 5,
                    col: 3,
                    onSelect: () => envInputEl?.focus(),
                  }}
                >
                  <label for="f-env">Environment Variables (KEY=VAL, comma separated)</label>
                  <input id="f-env" bind:this={envInputEl} bind:value={formEnvText} placeholder="MANGOHUD=1, DXVK_ASYNC=1" />
                </div>

                <button
                  class="input-row is-toggle ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-gs-toggle",
                    scope: "settings",
                    zone: "settings-content",
                    row: 6,
                    col: 3,
                    onSelect: () => {
                      playSelect();
                      formUseGamescope = !formUseGamescope;
                    },
                  }}
                >
                  <span class="lbl">Gamescope Wrapper</span>
                  <strong>{formUseGamescope ? "On" : "Off"}</strong>
                </button>

                {#if formUseGamescope}
                  <div
                    class="input-row ps-focus"
                    style="--focus-radius: 10px"
                    use:focusable={{
                      id: "ed-gs-args",
                      scope: "settings",
                      zone: "settings-content",
                      row: 7,
                      col: 3,
                      onSelect: () => gsArgsInputEl?.focus(),
                    }}
                  >
                    <label for="f-gs">Gamescope Arguments</label>
                    <input id="f-gs" bind:this={gsArgsInputEl} bind:value={formGamescopeArgs} placeholder="-W 2560 -H 1440 -r 120 -f" />
                  </div>
                {/if}

                <div
                  class="input-row ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-art-grid",
                    scope: "settings",
                    zone: "settings-content",
                    row: 8,
                    col: 3,
                    onSelect: () => gridArtInputEl?.focus(),
                  }}
                >
                  <label for="f-grid">Custom Grid Cover Path / file:// URL</label>
                  <input id="f-grid" bind:this={gridArtInputEl} bind:value={formGridArt} placeholder="~/Pictures/cover.png" />
                </div>

                <div
                  class="input-row ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-art-hero",
                    scope: "settings",
                    zone: "settings-content",
                    row: 9,
                    col: 3,
                    onSelect: () => heroArtInputEl?.focus(),
                  }}
                >
                  <label for="f-hero">Custom Hero Art Path / file:// URL</label>
                  <input id="f-hero" bind:this={heroArtInputEl} bind:value={formHeroArt} placeholder="~/Pictures/hero.png" />
                </div>

                <div
                  class="input-row ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-art-logo",
                    scope: "settings",
                    zone: "settings-content",
                    row: 10,
                    col: 3,
                    onSelect: () => logoArtInputEl?.focus(),
                  }}
                >
                  <label for="f-logo">Custom Clear Logo Path / file:// URL</label>
                  <input id="f-logo" bind:this={logoArtInputEl} bind:value={formLogoArt} placeholder="~/Pictures/logo.png" />
                </div>

                <div
                  class="input-row ps-focus"
                  style="--focus-radius: 10px"
                  use:focusable={{
                    id: "ed-art-music",
                    scope: "settings",
                    zone: "settings-content",
                    row: 11,
                    col: 3,
                    onSelect: () => musicArtInputEl?.focus(),
                  }}
                >
                  <label for="f-music">Theme Music Path (.mp3 / .ogg / .wav)</label>
                  <input id="f-music" bind:this={musicArtInputEl} bind:value={formMusicArt} placeholder="~/Music/theme.mp3" />
                </div>

              </div>

              <div class="btn-strip">
                <button
                  class="ps-btn is-primary ps-focus"
                  style="--focus-radius: 999px"
                  use:focusable={{
                    id: "ed-save",
                    scope: "settings",
                    zone: "settings-content",
                    row: 12,
                    col: 3,
                    onSelect: saveGameForm,
                  }}
                >
                  Save Changes
                </button>

                {#if editingId && !isCreatingNew}
                  <button
                    class="ps-btn ps-focus"
                    style="--focus-radius: 999px"
                    use:focusable={{
                      id: "ed-fetch-art",
                      scope: "settings",
                      zone: "settings-content",
                      row: 12,
                      col: 4,
                      onSelect: async () => {
                        if (!editingId) return;
                        playSelect();
                        await deck.refreshGameArt(editingId);
                        const refreshed = deck.games.find((g) => g.id === editingId);
                        if (refreshed) populateEditorFromGame(refreshed);
                      },
                    }}
                  >
                    Fetch SteamGridDB Art
                  </button>

                  <button
                    class="ps-btn is-danger ps-focus"
                    style="--focus-radius: 999px"
                    use:focusable={{
                      id: "ed-delete",
                      scope: "settings",
                      zone: "settings-content",
                      row: 12,
                      col: 5,
                      onSelect: async () => {
                        if (!editingId) return;
                        playSelect();
                        if (await deck.deleteGame(editingId)) {
                          editingId = null;
                        }
                      },
                    }}
                  >
                    Remove
                  </button>
                {/if}
              </div>
            {:else}
              <div class="placeholder-pane">
                <p>Select a game from your library to configure its launch command, working directory, environment variables, gamescope flags, or custom artwork.</p>
              </div>
            {/if}
          </div>
        </div>
      {:else if activeSubpage === "appearance"}
        <div class="narrow-pane">
          <button
            class="ps-btn ps-focus"
            style="--focus-radius: 999px"
            use:focusable={{
              id: "app-back",
              scope: "settings",
              zone: "settings-content",
              row: 0,
              col: 0,
              onSelect: stepBackToCategories,
            }}
          >
            ‹ Categories
          </button>
          <!-- Rows follow the layout; the device list's length varies, so the rows after it
               start at 200 (focus moves to the nearest higher row, so gaps are fine). -->
          <ChoiceRow
            label="Visual effects"
            value={deck.settings.effects ?? "system"}
            onselect={cycleEffects}
            focus={{ id: "effects-mode", scope: "settings", zone: "settings-content", row: 1, col: 0 }}
          />
          <DeviceSettings kind="audio" startRow={2} />

          <Slider
            label="System Sound Effects Volume (◀ / ▶)"
            value={deck.settings.soundVolume}
            onchange={(soundVolume) => deck.updateSettings({ soundVolume })}
            onselect={() => deck.updateSettings({ soundVolume: deck.settings.soundVolume === 0 ? 75 : 0 })}
            focus={{ id: "set-sound-vol", scope: "settings", zone: "settings-content", row: 200, col: 0 }}
          />
          <Toggle
            label="Home Screen & Game Hub Music"
            checked={deck.settings.homeMusic}
            onchange={(homeMusic) => deck.updateSettings({ homeMusic })}
            focus={{ id: "set-home-music", scope: "settings", zone: "settings-content", row: 201, col: 0 }}
          />
          <Toggle
            label="Start Console+ in Fullscreen"
            checked={deck.settings.startFullscreen}
            onchange={(startFullscreen) => deck.updateSettings({ startFullscreen })}
            focus={{ id: "set-fullscreen", scope: "settings", zone: "settings-content", row: 202, col: 0 }}
          />
          <Toggle
            label="Show Welcome on Games Home"
            checked={deck.showWelcomeOnHome}
            onchange={(show) => deck.setWelcomeOnHome(show)}
            focus={{ id: "set-welcome", scope: "settings", zone: "settings-content", row: 203, col: 0 }}
          />

          <span class="sub-kicker">System Accent Color</span>
          <div class="swatches-grid">
            {#each ACCENT_PRESETS as swatch, idx (swatch.hex)}
              <button
                class="swatch-pill ps-focus"
                class:is-active={deck.settings.accentColor.toLowerCase() === swatch.hex.toLowerCase()}
                style="--focus-radius: 12px"
                use:focusable={{
                  id: `swatch-${idx}`,
                  scope: "settings",
                  zone: "settings-content",
                  row: 204 + Math.floor(idx / 4),
                  col: idx % 4,
                  onSelect: () => {
                    playSelect();
                    deck.updateSettings({ accentColor: swatch.hex });
                  },
                }}
              >
                <span class="dot" style="background: {swatch.hex}"></span>
                <span>{swatch.name}</span>
              </button>
            {/each}
          </div>
        </div>
      {:else if activeSubpage === "theme"}
        <div class="narrow-pane">
          <button
            class="ps-btn ps-focus"
            style="--focus-radius: 999px"
            use:focusable={{
              id: "theme-back",
              scope: "settings",
              zone: "settings-content",
              row: 0,
              col: 0,
              onSelect: stepBackToCategories,
            }}
          >
            ‹ Categories
          </button>
          <div class="theme-intro">
            <strong>Wake Screen Colours</strong>
            <span>Choose the wave and particle palette shown when Console+ starts.</span>
          </div>
          <div class="theme-grid">
            {#each WAKE_THEMES as theme, idx (theme.id)}
              <button
                class="theme-card ps-focus"
                class:is-active={(deck.settings.wakeTheme ?? "cobalt") === theme.id}
                aria-pressed={(deck.settings.wakeTheme ?? "cobalt") === theme.id}
                style={`--preview-bg: ${theme.background}; --preview-wave: ${theme.wave}; --preview-particle: ${theme.particle}; --focus-radius: 14px`}
                use:focusable={{
                  id: `wake-theme-${theme.id}`,
                  scope: "settings",
                  zone: "settings-content",
                  row: 1 + Math.floor(idx / 2),
                  col: idx % 2,
                  onSelect: () => {
                    playSelect();
                    void deck.updateSettings({ wakeTheme: theme.id });
                  },
                }}
              >
                <span class="theme-preview" aria-hidden="true">
                  <svg viewBox="0 0 240 72" preserveAspectRatio="none">
                    <path d="M-5 47 C48 68 70 60 108 37 S171 20 245 46" />
                    <path d="M-5 53 C48 74 70 66 108 43 S171 26 245 52" />
                  </svg>
                  <i class="theme-particle particle-one"></i>
                  <i class="theme-particle particle-two"></i>
                  <i class="theme-particle particle-three"></i>
                </span>
                <span class="theme-meta">
                  <strong>{theme.name}</strong>
                  <small>{theme.description}</small>
                </span>
                {#if (deck.settings.wakeTheme ?? "cobalt") === theme.id}
                  <span class="theme-check" aria-label="Selected">✓</span>
                {/if}
              </button>
            {/each}
          </div>
        </div>
      {:else if activeSubpage === "integrations"}
        <div class="narrow-pane">
          <button
            class="ps-btn ps-focus"
            style="--focus-radius: 999px"
            use:focusable={{
              id: "sgd-back",
              scope: "settings",
              zone: "settings-content",
              row: 0,
              col: 0,
              onSelect: stepBackToCategories,
            }}
          >
            ‹ Categories
          </button>

          <p class="desc">
            Enter your SteamGridDB API key so Console+ can download and cache high-resolution square grids, hero wallpapers, and clear logos into <code>~/.cache/consoleplus/art/</code>.
          </p>

          <div
            class="input-row ps-focus"
            style="--focus-radius: 12px"
            use:focusable={{
              id: "set-sgd-key",
              scope: "settings",
              zone: "settings-content",
              row: 1,
              col: 0,
              onSelect: () => sgdInputEl?.focus(),
            }}
          >
            <label for="f-sgd">SteamGridDB API Key (<ButtonGlyph button="cross" size={16} /> to focus input)</label>
            <input
              id="f-sgd"
              type={showApiKey ? "text" : "password"}
              bind:this={sgdInputEl}
              bind:value={apiKeyInput}
              placeholder="Paste SteamGridDB v2 API Key…"
            />
          </div>

          <div class="btn-strip">
            <button
              class="ps-btn ps-focus"
              style="--focus-radius: 999px"
              use:focusable={{
                id: "set-sgd-reveal",
                scope: "settings",
                zone: "settings-content",
                row: 2,
                col: 0,
                onSelect: () => {
                  playSelect();
                  showApiKey = !showApiKey;
                },
              }}
            >
              {showApiKey ? "Hide Key" : "Show Key"}
            </button>

            <button
              class="ps-btn is-primary ps-focus"
              style="--focus-radius: 999px"
              use:focusable={{
                id: "set-sgd-save",
                scope: "settings",
                zone: "settings-content",
                row: 2,
                col: 1,
                onSelect: async () => {
                  playSelect();
                  if (
                    await deck.updateSettings({
                      steamGridDbKey: apiKeyInput.trim() || undefined,
                    })
                  ) {
                    deck.pushToast({
                      title: "SteamGridDB API key saved",
                      kind: "info",
                    });
                  }
                },
              }}
            >
              Save Key
            </button>
          </div>
        </div>
      {:else if activeSubpage === "controller"}
        <div class="narrow-pane">
          <div class="row-between">
            <button
              class="ps-btn ps-focus"
              style="--focus-radius: 999px"
              use:focusable={{
                id: "ctrl-back",
                scope: "settings",
                zone: "settings-content",
                row: 0,
                col: 0,
                onSelect: stepBackToCategories,
              }}
            >
              ‹ Categories
            </button>

            <span class="ctrl-badge">
              {deck.systemStatus.controller?.connected
                ? `${deck.systemStatus.controller.name}${deck.systemStatus.controller.battery != null ? ` • ${deck.systemStatus.controller.battery}%` : ""}`
                : (controllerState.gamepadId ?? "No controller detected")}
            </span>
          </div>

          <ControllerSettings bind:this={controllerPage} startRow={1} />
          <!-- After the setup rows, whose number varies: focus moves to the nearest row. -->
          <DeviceSettings kind="bluetooth" startRow={20} />
          <div class="sticks-grid">
            <div class="stick-card">
              <span>LEFT STICK</span>
              <div class="stick-ring">
                <div
                  class="stick-pip"
                  style="transform: translate3d({controllerState.leftStick.x * 26}px, {controllerState.leftStick.y * 26}px, 0)"
                ></div>
              </div>
              <small>
                {controllerState.leftStick.x.toFixed(2)}, {controllerState.leftStick.y.toFixed(2)}
              </small>
            </div>

            <div class="stick-card">
              <span>CONTROLLER</span>
              <div style="width: 126px; margin: 4px 0;">
                <ControllerBlueprint monochrome={false} />
              </div>
              <small>
                {controllerState.lastButton
                  ? `Last: ${controllerState.lastButton.toUpperCase()}`
                  : "Press any button"}
              </small>
            </div>

            <div class="stick-card">
              <span>RIGHT STICK</span>
              <div class="stick-ring">
                <div
                  class="stick-pip"
                  style="transform: translate3d({controllerState.rightStick.x * 26}px, {controllerState.rightStick.y * 26}px, 0)"
                ></div>
              </div>
              <small>
                {controllerState.rightStick.x.toFixed(2)}, {controllerState.rightStick.y.toFixed(2)}
              </small>
            </div>
          </div>

          <div class="buttons-matrix">
            {#each ALL_TEST_BUTTONS as btn (btn)}
              <div
                class="btn-cell"
                class:is-pressed={controllerState.pressedButtons[btn]}
              >
                <ButtonGlyph
                  button={btn}
                  size={20}
                  physical
                  active={controllerState.pressedButtons[btn]}
                />
                <span>{testLabel(btn)}</span>
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </main>
  {/if}

  <div class="settings-footer-hints">
    <ActionHints
      hints={[
        { button: "cross", label: "Enter" },
        { button: "circle", label: "Back" },
      ]}
    />
  </div>
</div>

<style>
  .narrow-pane {
    padding: 18px;
    border: 1px solid rgba(160, 205, 235, 0.16);
    border-radius: 20px;
    background: rgba(12, 24, 40, 0.78);
    backdrop-filter: blur(12px);
  }
  :global(.is-ingame-overlay) .narrow-pane { backdrop-filter: none; background: #101b2b; }

  .ps-settings-page {
    position: fixed;
    inset: 0;
    z-index: 64;
    background: var(--system-wall);
    display: flex;
    flex-direction: column;
    padding: 73px var(--safe-x) 74px;
    overflow: hidden;
    animation: settingsFade 220ms ease;
  }

  .ps-settings-title-row {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .settings-footer-hints {
    position: fixed;
    right: var(--safe-x);
    bottom: 30px;
    z-index: 5;
  }


  .settings-header {
    position: relative;
    z-index: 3;
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    padding-bottom: 26px;
    border-bottom: 0;
  }

  .title-crumbs {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .back-crumb {
    align-self: flex-start;
    font-size: calc(14px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--text-secondary);
    cursor: pointer;
  }

  h1 {
    font-size: 46px;
    font-weight: 300;
    letter-spacing: -0.01em;
    color: var(--fg);
  }

  .clock {
    font-size: calc(22px * var(--text-scale, 1));
    font-weight: 300;
    color: rgb(var(--fg-rgb) / 0.92);
    font-variant-numeric: tabular-nums;
  }

  .root-categories {
    position: relative;
    z-index: 3;
    width: 1120px;
    align-self: center;
    margin-top: 51px;
    overflow-y: auto;
    padding: 4px 8px 32px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    animation: slidePushIn 420ms var(--ease-ps-expo);
  }

  .root-categories.is-pop {
    animation: slidePopBack 420ms var(--ease-ps-expo);
  }

  .category-row {
    width: 100%;
    text-align: left;
    min-height: 97px;
    padding: 14px 22px;
    border-radius: 3px;
    display: flex;
    align-items: center;
    gap: 18px;
    border-bottom: 1px solid rgb(var(--fg-rgb) / 0.05);
    cursor: pointer;
  }

  .category-row:global([data-focused="true"]) {
    background: rgb(var(--fg-rgb) / 0.09);
  }

  .cat-icon {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    background: transparent;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .cat-copy {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .cat-copy strong {
    font-size: calc(29px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--fg);
  }



  .chevron {
    font-size: calc(22px * var(--text-scale, 1));
    font-weight: 300;
    color: rgb(var(--fg-rgb) / 0.45);
  }

  .subpage-stage {
    position: relative;
    z-index: 3;
    flex: 1;
    min-height: 0;
    padding-top: 20px;
    overflow-y: auto;
    animation: slidePushIn 420ms var(--ease-ps-expo);
  }

  .games-split {
    display: grid;
    grid-template-columns: 340px 1fr;
    gap: 38px;
    height: 100%;
    min-height: 0;
  }

  .games-left,
  .games-right {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
  }

  .games-right {
    overflow-y: auto;
    overflow-x: hidden;
    padding: 6px 10px 40px;
  }

  .game-list {
    overflow-y: auto;
    overflow-x: hidden;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 6px 10px 32px;
  }

  .game-item {
    width: 100%;
    text-align: left;
    padding: 10px 12px;
    border-radius: 10px;
    background: rgb(var(--fg-rgb) / 0.04);
    display: flex;
    align-items: center;
    gap: 12px;
    cursor: pointer;
  }

  .game-item.is-selected {
    background: rgb(var(--fg-rgb) / 0.14);
  }

  .thumb {
    width: 42px;
    height: 42px;
    border-radius: 8px;
    object-fit: cover;
  }

  .item-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .item-meta strong {
    font-size: calc(14.5px * var(--text-scale, 1));
    font-weight: 400;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .item-meta span {
    font-size: calc(12px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  .form-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 10px;
  }

  .input-row {
    padding: 11px 14px;
    border-radius: 10px;
    background: rgb(var(--fg-rgb) / 0.05);
    border: 1px solid rgb(var(--fg-rgb) / 0.08);
    display: flex;
    flex-direction: column;
    gap: 5px;
    text-align: left;
  }

  .input-row.is-toggle {
    cursor: pointer;
  }

  .input-row label,
  .input-row .lbl {
    font-size: calc(11.5px * var(--text-scale, 1));
    font-weight: 400;
    color: var(--text-muted);
  }

  .input-row input {
    font-size: calc(14px * var(--text-scale, 1));
    color: var(--fg);
    width: 100%;
  }

  .btn-strip {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .placeholder-pane {
    height: 100%;
    display: flex;
    align-items: center;
    color: var(--text-secondary);
    font-weight: 300;
    line-height: 1.6;
    max-width: 520px;
  }

  .narrow-pane {
    max-width: 780px;
    padding: 4px 8px 40px 4px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .profile-photo-setting {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    padding: 14px;
    border-radius: 12px;
    background: rgb(var(--fg-rgb) / .05);
  }

  .profile-photo-preview {
    width: 68px;
    height: 68px;
    flex: 0 0 68px;
    overflow: hidden;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: linear-gradient(145deg, var(--g1), var(--g2));
  }

  .profile-photo-preview :global(svg),
  .profile-photo-preview :global(img) {
    width: 100%;
    height: 100%;
    border-radius: inherit;
    object-fit: cover;
  }

  .profile-photo-copy {
    flex: 1 1 240px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .profile-photo-copy strong {
    font-weight: 500;
    font-size: calc(14px * var(--text-scale, 1));
  }

  .profile-photo-copy span {
    color: var(--text-secondary);
    font-size: calc(12px * var(--text-scale, 1));
    line-height: 1.45;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    clip-path: inset(50%);
  }

  .info-card {
    padding: 18px 22px;
    border-radius: 14px;
    background: rgb(var(--fg-rgb) / 0.05);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .option-row {
    width: 100%;
    text-align: left;
    padding: 16px 20px;
    border-radius: 12px;
    background: rgb(var(--fg-rgb) / 0.05);
    display: flex;
    flex-direction: column;
    gap: 12px;
    cursor: pointer;
  }

  .row-between {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: calc(15.5px * var(--text-scale, 1));
    font-weight: 300;
  }

  .sub-kicker {
    margin-top: 4px;
    font-size: calc(13.5px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
  }

  .swatches-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
  }

  .swatch-pill {
    padding: 12px 14px;
    border-radius: 12px;
    background: rgb(var(--fg-rgb) / 0.05);
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: calc(13px * var(--text-scale, 1));
    cursor: pointer;
  }

  .swatch-pill.is-active {
    background: rgb(var(--fg-rgb) / 0.18);
  }

  .dot {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .theme-intro {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .theme-intro strong {
    font-size: calc(15px * var(--text-scale, 1));
    font-weight: 500;
  }

  .theme-intro span {
    font-size: calc(13px * var(--text-scale, 1));
    color: var(--text-secondary);
  }

  .theme-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .theme-card {
    position: relative;
    min-width: 0;
    padding: 8px;
    border: 1px solid rgb(var(--fg-rgb) / .09);
    border-radius: 14px;
    background: rgb(var(--fg-rgb) / .045);
    display: flex;
    flex-direction: column;
    gap: 10px;
    text-align: left;
    cursor: pointer;
  }

  .theme-card.is-active {
    border-color: rgb(var(--fg-rgb) / .72);
    background: rgb(var(--fg-rgb) / .12);
  }

  .theme-preview {
    position: relative;
    display: block;
    height: 92px;
    overflow: hidden;
    border-radius: 9px;
    background:
      radial-gradient(ellipse 75% 65% at 58% 72%, color-mix(in srgb, var(--preview-wave) 30%, transparent), transparent 78%),
      var(--preview-bg);
  }

  .theme-preview svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .theme-preview path {
    fill: none;
    stroke: var(--preview-wave);
    stroke-width: 1.2;
    opacity: .7;
  }

  .theme-preview path + path {
    opacity: .35;
  }

  .theme-particle {
    position: absolute;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--preview-particle);
    box-shadow: 0 0 10px var(--preview-particle);
  }

  .particle-one { left: 36%; top: 57%; }
  .particle-two { left: 67%; top: 37%; width: 4px; height: 4px; }
  .particle-three { left: 81%; top: 69%; width: 3px; height: 3px; }

  .theme-meta {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 0 4px 2px;
  }

  .theme-meta strong {
    font-size: calc(13px * var(--text-scale, 1));
    font-weight: 500;
  }

  .theme-meta small {
    color: var(--text-secondary);
    font-size: calc(11.5px * var(--text-scale, 1));
  }

  .theme-check {
    position: absolute;
    top: 15px;
    right: 15px;
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: rgb(var(--fg-rgb) / .92);
    color: #141820;
    font-size: calc(13px * var(--text-scale, 1));
  }

  .desc {
    font-size: calc(14.5px * var(--text-scale, 1));
    font-weight: 300;
    color: var(--text-secondary);
    line-height: 1.6;
  }

  .ctrl-badge {
    padding: 6px 14px;
    border-radius: var(--radius-pill);
    background: rgb(var(--fg-rgb) / 0.08);
    font-size: calc(13px * var(--text-scale, 1));
    color: var(--fg);
  }

  .sticks-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 14px;
  }

  .stick-card {
    padding: 16px;
    border-radius: 14px;
    background: rgb(var(--fg-rgb) / 0.04);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .stick-card span {
    font-size: calc(11px * var(--text-scale, 1));
    letter-spacing: 0.14em;
    color: var(--text-muted);
  }

  .stick-ring {
    width: 78px;
    height: 78px;
    border-radius: 50%;
    border: 1.5px solid rgb(var(--fg-rgb) / 0.22);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .stick-pip {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--fg);
    will-change: transform;
  }

  .buttons-matrix {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 8px;
  }

  .btn-cell {
    padding: 11px 12px;
    border-radius: 10px;
    background: rgb(var(--fg-rgb) / 0.04);
    display: flex;
    align-items: center;
    gap: 9px;
    font-size: calc(12px * var(--text-scale, 1));
    color: var(--text-secondary);
    transition: transform 110ms ease, background-color 110ms ease;
  }

  .btn-cell.is-pressed {
    background: rgb(var(--fg-rgb) / 0.22);
    color: var(--fg);
    transform: scale3d(1.04, 1.04, 1);
  }

  @keyframes settingsFade {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @keyframes slidePushIn {
    from {
      opacity: 0;
      transform: translate3d(48px, 0, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }

  @keyframes slidePopBack {
    from {
      opacity: 0;
      transform: translate3d(-40px, 0, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }
</style>
