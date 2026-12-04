<!-- Settings > Themes and Plugins: choose a theme, turn plugins on, browse catalogs, install a
     package from a file, and manage catalogs. Anything that runs its own pages says so, with
     what it may reach, before it's used. Rows start at `startRow`. -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import * as api from "../../api";
  import { focusManager, focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { themes } from "../../state/themes.svelte";
  import ChoiceRow from "../common/ChoiceRow.svelte";
  import OnScreenKeyboard from "../common/OnScreenKeyboard.svelte";

  let { startRow = 1 }: { startRow?: number } = $props();

  type View =
    | { kind: "theme"; theme: api.ThemeManifest }
    | { kind: "plugin"; plugin: api.PluginManifest }
    | { kind: "browse" }
    | { kind: "entry"; entry: api.MarketEntry }
    | { kind: "file" }
    | { kind: "catalogs" }
    | { kind: "add-catalog" };
  let view = $state<View | null>(null);
  /** Where Back goes from each view. */
  let trail: { view: View | null; focus: string }[] = [];
  let message = $state("");
  let busy = $state(false);
  let market = $state<api.Marketplace>();
  let marketLoading = $state(false);
  let text = $state("");
  let textInput = $state<HTMLInputElement>();

  const SCREEN_NAMES: Record<string, string> = { home: "Home", media: "Media", apps: "Apps" };
  const SLOT_NAMES: Record<string, string> = { home: "Home", "control-center": "Control Center", media: "Media" };
  const catalogs = $derived(deck.settings.marketplaceCatalogs ?? []);
  const enabled = $derived(new Set(deck.settings.plugins ?? []));

  function place(id: string, row: number, col = 0) {
    return { id, scope: "settings", zone: "settings-content", row: startRow + row, col };
  }

  async function run(task: () => Promise<void>, done?: string) {
    if (busy) return;
    busy = true;
    message = "";
    try {
      await task();
      if (done) message = done;
    } catch (error) {
      message = error instanceof Error ? error.message : String(error);
    } finally {
      busy = false;
    }
  }

  async function show(next: View, focusId: string) {
    trail.push({ view, focus: focusManager.focusedId ?? "" });
    view = next;
    text = "";
    message = "";
    await tick();
    focusManager.focus(focusId, { playSound: false });
  }

  /** Circle: back one view. False when on the page itself. */
  export function back(): boolean {
    if (!view) return false;
    if (document.activeElement === textInput) textInput?.blur();
    const previous = trail.pop();
    view = previous?.view ?? null;
    message = "";
    void tick().then(() => focusManager.focus(previous?.focus || "themes-builtin", { playSound: false }));
    return true;
  }

  async function home(done: string) {
    trail = [];
    view = null;
    message = done;
    await tick();
    focusManager.focus("themes-builtin", { playSound: false });
  }

  async function loadMarket() {
    marketLoading = true;
    try {
      market = await api.marketplace();
    } catch (error) {
      market = { entries: [], problems: [error instanceof Error ? error.message : String(error)] };
    } finally {
      marketLoading = false;
    }
  }

  function describeTheme(theme: api.ThemeManifest): string {
    const parts = [theme.author, `version ${theme.version}`];
    const screens = Object.keys(theme.screens ?? {});
    if (screens.length) parts.push(`its own ${screens.map((screen) => SCREEN_NAMES[screen]).join(" and ")} screen${screens.length > 1 ? "s" : ""}`);
    return parts.filter(Boolean).join(" · ");
  }

  function reach(network: string[]): string {
    return network.length ? `It can connect to ${network.join(", ")}.` : "It has no network access.";
  }

  async function install(entry: api.MarketEntry) {
    await run(async () => {
      const installed = await api.install_from_catalog(entry.catalog, entry.kind, entry.id);
      await themes.load();
      await loadMarket();
      await home(`${installed.name} ${entry.installed ? "updated" : "installed"}. ${installed.kind === "theme" ? "Choose it under Theme to use it." : "Turn it on under Plugins."}`);
    });
  }

  function installFile() {
    const path = text.trim();
    void run(async () => {
      const installed = await api.install_package_file(path);
      await themes.load();
      await home(`${installed.name} installed. ${installed.kind === "theme" ? "Choose it under Theme to use it." : "Turn it on under Plugins."}`);
    });
  }

  function addCatalog() {
    const url = text.trim();
    if (!/^https:\/\/\S+$/.test(url)) {
      message = "Enter the catalog's full https:// address (its index.json).";
      return;
    }
    void run(async () => {
      if (!(await deck.updateSettings({ marketplaceCatalogs: [...catalogs, url] }))) throw new Error("Could not save the catalog.");
      market = undefined;
      back();
    }, "Catalog added");
  }

  onMount(() => {
    void themes.load();
  });
</script>

<section class="system-page" aria-busy={busy}>
  {#if view?.kind === "theme"}
    {@const theme = view.theme}
    {@const inUse = deck.settings.theme === theme.id}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("themes-view-back", 0), onSelect: () => back() }}>‹ {theme.name}</button>
    <p class="note">{theme.description || "No description."}</p>
    <p class="note small">{describeTheme(theme)}</p>
    {#if Object.keys(theme.screens ?? {}).length}
      <p class="note warn">
        Its screens are web pages made by {theme.author || "its author"}. They run sandboxed: no network, no access to your
        files, and they can only show your library and ask Console+ to open games, apps and menus. If one doesn't start,
        the built-in screen is shown. Hold PS and Options for 3 seconds to go back to the built-in theme.
      </p>
    {/if}
    <ChoiceRow label={inUse ? "Stop Using It" : "Use This Theme"} focus={place("themes-use", 1)}
      onselect={() => {
        // inUse follows the setting, so read it before changing it.
        const stopping = inUse;
        void run(async () => {
          await themes.useTheme(stopping ? null : theme.id);
          await home(stopping ? "Back to the built-in theme" : `Using ${theme.name}`);
        });
      }} />
    <ChoiceRow label="Remove" detail="Deletes its files. You can install it again." focus={place("themes-remove", 2)}
      onselect={() => void run(async () => {
        const wasInUse = inUse;
        await api.remove_package("theme", theme.id);
        if (wasInUse) await themes.useTheme(null);
        await themes.load();
        await home(`${theme.name} removed`);
      })} />
  {:else if view?.kind === "plugin"}
    {@const plugin = view.plugin}
    {@const on = enabled.has(plugin.id)}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("themes-view-back", 0), onSelect: () => back() }}>‹ {plugin.name}</button>
    <p class="note">{plugin.description || "No description."}</p>
    <p class="note small">{[plugin.author, `version ${plugin.version}`].filter(Boolean).join(" · ")} · Shows on {plugin.widgets.map((widget) => SLOT_NAMES[widget.slot]).join(", ")}</p>
    <p class="note warn">
      Its widgets are web pages made by {plugin.author || "its author"}, running sandboxed with no access to your files or
      to Console+. {reach(plugin.permissions.network)}
    </p>
    <ChoiceRow label={on ? "Turn Off" : "Turn On"} focus={place("themes-plugin-toggle", 1)}
      onselect={() => {
        const turningOn = !on;
        void run(async () => {
          await themes.setPlugin(plugin.id, turningOn);
          await home(`${plugin.name} ${turningOn ? "turned on" : "turned off"}`);
        });
      }} />
    <ChoiceRow label="Remove" detail="Deletes its files. You can install it again." focus={place("themes-remove", 2)}
      onselect={() => void run(async () => {
        await api.remove_package("plugin", plugin.id);
        await themes.setPlugin(plugin.id, false);
        await themes.load();
        await home(`${plugin.name} removed`);
      })} />
  {:else if view?.kind === "browse"}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("themes-view-back", 0), onSelect: () => back() }}>‹ Marketplace</button>
    {#if marketLoading && !market}
      <p class="note">Reading {catalogs.length === 1 ? "the catalog" : `${catalogs.length} catalogs`}…</p>
    {:else if market}
      {#each market.entries as entry, index (entry.kind + entry.id + entry.catalog)}
        <ChoiceRow label={entry.name}
          value={entry.update ? "Update" : entry.installed ? "Installed" : "Get"}
          detail={`${entry.kind === "theme" ? "Theme" : "Plugin"}${entry.author ? ` by ${entry.author}` : ""} · ${entry.version}${entry.description ? ` · ${entry.description}` : ""}`}
          focus={place(`themes-entry-${index}`, 1 + index)}
          onselect={() => void show({ kind: "entry", entry }, "themes-install")} />
      {:else}
        <p class="note">{catalogs.length ? "The catalogs list nothing for this version of Console+." : "There are no catalogs. Add one under Catalogs."}</p>
      {/each}
      {#each market.problems as problem}<p class="note small warn">{problem}</p>{/each}
    {/if}
  {:else if view?.kind === "entry"}
    {@const entry = view.entry}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("themes-view-back", 0), onSelect: () => back() }}>‹ {entry.name}</button>
    <p class="note">{entry.description || "No description."}</p>
    <p class="note small">{entry.kind === "theme" ? "Theme" : "Plugin"}{entry.author ? ` by ${entry.author}` : ""} · version {entry.version}{entry.installed ? ` (you have ${entry.installed})` : ""}{entry.size ? ` · ${Math.max(1, Math.round(entry.size / 1024))} KB` : ""}</p>
    {#if entry.screenshots.length}
      <div class="shots">{#each entry.screenshots as shot}<img src={shot} alt="" referrerpolicy="no-referrer" />{/each}</div>
    {/if}
    {#if entry.runsCode}
      <p class="note warn">It includes web pages that run sandboxed, with no access to your files. {reach(entry.permissions.network)}</p>
    {/if}
    <p class="note small">From {entry.catalog}. The download is checked against the catalog's SHA-256 before it's installed.</p>
    <ChoiceRow label={entry.update ? "Update" : entry.installed ? "Install Again" : "Install"} focus={place("themes-install", 1)}
      onselect={() => void install(entry)} />
  {:else if view?.kind === "file"}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("themes-view-back", 0), onSelect: () => back() }}>‹ Install from a File</button>
    <p class="note">Enter the full path of a theme or plugin package (.zip, 20 MB or less). Only install packages from people you trust.</p>
    <input bind:this={textInput} bind:value={text} class="path ps-focus" placeholder="/home/you/Downloads/theme.zip"
      autocomplete="off" spellcheck="false"
      onkeydown={(event) => { if (event.key === "Enter") { event.stopPropagation(); installFile(); } }}
      use:focusable={{ ...place("themes-path", 1), onSelect: () => focusManager.focus("themes-osk-key-1-0") }} />
    <OnScreenKeyboard id="themes-osk" scope="settings" zone="settings-content" startRow={startRow + 2} doneLabel="Install"
      oninput={(typed) => { text += typed; }}
      ondelete={() => { text = Array.from(text).slice(0, -1).join(""); }}
      ondone={installFile} />
  {:else if view?.kind === "catalogs"}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("themes-view-back", 0), onSelect: () => back() }}>‹ Catalogs</button>
    <p class="note">The marketplace lists what these catalogs offer. A catalog is an index.json on a website; anyone can publish one (see marketplace/ in the Console+ repository).</p>
    {#each catalogs as url, index (url)}
      <ChoiceRow label={url} value="Remove" focus={place(`themes-catalog-${index}`, 1 + index)}
        onselect={() => void run(async () => {
          await deck.updateSettings({ marketplaceCatalogs: catalogs.filter((known) => known !== url) });
          market = undefined;
        }, "Catalog removed")} />
    {/each}
    <ChoiceRow label="Add a Catalog…" focus={place("themes-catalog-add", 1 + catalogs.length)}
      onselect={() => void show({ kind: "add-catalog" }, "themes-path")} />
  {:else if view?.kind === "add-catalog"}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("themes-view-back", 0), onSelect: () => back() }}>‹ Add a Catalog</button>
    <p class="note">Enter the catalog's https:// address.</p>
    <input bind:this={textInput} bind:value={text} class="path ps-focus" placeholder="https://example.com/consoleplus/index.json"
      autocomplete="off" spellcheck="false" inputmode="url"
      onkeydown={(event) => { if (event.key === "Enter") { event.stopPropagation(); addCatalog(); } }}
      use:focusable={{ ...place("themes-path", 1), onSelect: () => focusManager.focus("themes-osk-key-1-0") }} />
    <OnScreenKeyboard id="themes-osk" scope="settings" zone="settings-content" startRow={startRow + 2} doneLabel="Add"
      oninput={(typed) => { text += typed; }}
      ondelete={() => { text = Array.from(text).slice(0, -1).join(""); }}
      ondone={addCatalog} />
  {:else}
    <h3>Theme</h3>
    <ChoiceRow label="Built-in" selected={!themes.active} value={!themes.active ? "In Use" : undefined}
      focus={place("themes-builtin", 0)}
      onselect={() => void run(async () => { await themes.useTheme(null); }, "Using the built-in theme")} />
    {#each themes.packages.themes as theme, index (theme.id)}
      <ChoiceRow label={theme.name} selected={themes.active?.id === theme.id} value={themes.active?.id === theme.id ? "In Use" : undefined}
        detail={describeTheme(theme)} focus={place(`themes-theme-${index}`, 1 + index)}
        onselect={() => void show({ kind: "theme", theme }, "themes-use")} />
    {/each}

    <h3>Plugins</h3>
    {#each themes.packages.plugins as plugin, index (plugin.id)}
      <ChoiceRow label={plugin.name} value={enabled.has(plugin.id) ? "On" : "Off"}
        detail={`Shows on ${plugin.widgets.map((widget) => SLOT_NAMES[widget.slot]).join(", ")} · ${plugin.permissions.network.length ? "uses the network" : "no network"}`}
        focus={place(`themes-plugin-${index}`, 1 + themes.packages.themes.length + index)}
        onselect={() => void show({ kind: "plugin", plugin }, "themes-plugin-toggle")} />
    {:else}
      <p class="note">No plugins installed. Plugins add widgets to Home, the Control Center and the Media tab.</p>
    {/each}

    <h3>Get more</h3>
    {@const after = 1 + themes.packages.themes.length + themes.packages.plugins.length}
    <ChoiceRow label="Browse the Marketplace" focus={place("themes-browse", after)}
      onselect={() => { if (!market) void loadMarket(); void show({ kind: "browse" }, "themes-view-back"); }} />
    <ChoiceRow label="Install from a File…" focus={place("themes-file", after + 1)}
      onselect={() => void show({ kind: "file" }, "themes-path")} />
    <ChoiceRow label="Catalogs" value={String(catalogs.length)} focus={place("themes-catalogs", after + 2)}
      onselect={() => void show({ kind: "catalogs" }, catalogs.length ? "themes-catalog-0" : "themes-catalog-add")} />

    {#each themes.packages.broken as broken}
      <p class="note small warn">{broken.kind === "theme" ? "Theme" : "Plugin"} folder "{broken.folder}" isn't used: {broken.error}</p>
    {/each}
    <p class="note small">Hold PS and Options for 3 seconds to go back to the built-in theme at any time.</p>
  {/if}
  {#if message}<p class="message" role="status">{message}</p>{/if}
</section>

<style>
  .system-page { display: grid; gap: 10px; }
  h3 { margin: 18px 0 2px; font-size: calc(19px * var(--text-scale, 1)); font-weight: 500; color: #b9bcc8; }
  .note { font-size: calc(17px * var(--text-scale, 1)); line-height: 1.45; color: #aeb2bf; }
  .note.small { font-size: calc(15px * var(--text-scale, 1)); color: #9fa3b0; }
  .note.warn { color: #ffd08a; }
  .message { font-size: calc(18px * var(--text-scale, 1)); color: var(--fg); }
  .shots { display: flex; gap: 10px; overflow-x: auto; }
  .shots img { height: 140px; border-radius: 8px; }
  .path { --focus-radius: 8px; height: 54px; padding: 0 18px; border-radius: 8px; border: 1px solid #ffffff2e; background: #0b0d14b3; color: var(--fg); font: inherit; font-size: calc(20px * var(--text-scale, 1)); }
</style>
