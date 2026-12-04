<!-- Settings > Library Sources: Steam, emulated games, ROM folders (and letting Flatpak
     emulators read them), and the emulator for each console. Rows start at `startRow`. -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import * as api from "../../api";
  import { focusManager, focusable } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import ChoiceRow from "../common/ChoiceRow.svelte";
  import OnScreenKeyboard from "../common/OnScreenKeyboard.svelte";
  import Toggle from "../common/Toggle.svelte";

  let { startRow = 1 }: { startRow?: number } = $props();

  let sources = $state<api.LibrarySources>();
  let message = $state("");
  let busy = $state(false);

  /** What the page shows in place of its rows: a folder's actions, a confirmation, or the
   *  add-folder form. */
  type View =
    | { kind: "folder"; folder: api.RomFolder }
    | { kind: "grant"; folder: api.RomFolder; emulator: [string, string] }
    | { kind: "add" };
  let view = $state<View | null>(null);
  let returnTo = "";
  let newFolder = $state("");
  let folderInput = $state<HTMLInputElement>();

  const KNOWN = "RetroArch, Dolphin, PCSX2, DuckStation, PPSSPP, RPCS3, Ryujinx, Cemu, melonDS, mGBA and Azahar";
  const playable = $derived(sources?.platforms.filter((platform) => platform.emulators.length > 0) ?? []);
  const emulatorName = (id?: string | null) => sources?.emulators.find((entry) => entry.id === id)?.name ?? "None";
  const flatpakOf = (id: string) => sources?.emulators.find((entry) => entry.id === id)?.flatpak ?? "";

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

  async function load() {
    try {
      sources = await api.library_sources();
    } catch (error) {
      message = error instanceof Error ? error.message : String(error);
    }
  }
  onMount(() => { void load(); });

  async function show(next: View | null, focusId: string) {
    if (next && !view) returnTo = focusManager.focusedId ?? "";
    view = next;
    await tick();
    focusManager.focus(focusId, { playSound: false });
  }

  /** Circle: leaves a folder view or the form. False when on the page itself. */
  export function back(): boolean {
    if (!view) return false;
    if (document.activeElement === folderInput) folderInput?.blur();
    const target = returnTo;
    view = null;
    void tick().then(() => focusManager.focus(target || "lib-steam", { playSound: false }));
    return true;
  }

  async function rescan(done: string) {
    await api.rescan_library();
    await deck.reloadGames();
    await load();
    message = done;
  }

  async function setFolders(romFolders: string[]) {
    const saved = await deck.updateSettings({ romFolders });
    if (!saved) throw new Error("Could not save the ROM folders.");
    await rescan("ROM folders updated");
  }

  function addFolder() {
    const path = newFolder.trim();
    if (!path.startsWith("/")) {
      message = "Enter the folder's full path, starting with /.";
      return;
    }
    void run(async () => {
      await setFolders([...(deck.settings.romFolders ?? []), path]);
      newFolder = "";
      back();
    });
  }

  function chooseEmulator(platform: api.LibraryPlatform) {
    if (platform.emulators.length < 2) return;
    const next = platform.emulators[(platform.emulators.indexOf(platform.chosen ?? "") + 1) % platform.emulators.length];
    void run(async () => {
      const saved = await deck.updateSettings({
        emulatorChoices: { ...(deck.settings.emulatorChoices ?? {}), [platform.id]: next },
      });
      if (!saved) throw new Error("Could not save the choice.");
      const changed = await api.apply_emulator_choices();
      await deck.reloadGames();
      await load();
      message = changed ? `${platform.name} games now open in ${emulatorName(next)} (${changed} changed).` : `${platform.name} games open in ${emulatorName(next)}.`;
    });
  }
</script>

<section class="system-page" aria-busy={busy}>
  {#if view?.kind === "folder"}
    {@const folder = view.folder}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("lib-view-back", 0), onSelect: () => back() }}>‹ {folder.path}</button>
    <p class="note">{folder.roms === 1 ? "1 game" : `${folder.roms} games`} found here{folder.custom ? ", in a folder you added" : ""}.</p>
    {#each folder.blocked as emulator, index (emulator[0])}
      <ChoiceRow label={`Let ${emulator[1]} Read This Folder`} detail="It's a Flatpak, so it can only open files it has been given access to."
        focus={place(`lib-grant-${index}`, 1 + index)}
        onselect={() => void show({ kind: "grant", folder, emulator }, "lib-grant-confirm")} />
    {/each}
    {#if folder.custom}
      <ChoiceRow label="Remove From the List" detail="Its games stay in the library until you remove them."
        focus={place("lib-folder-remove", 1 + folder.blocked.length)}
        onselect={() => void run(async () => {
          await setFolders((deck.settings.romFolders ?? []).filter((path) => path !== folder.path));
          back();
        })} />
    {/if}
    {#if folder.blocked.length === 0 && !folder.custom}
      <p class="note">Console+ found this folder by itself, and every emulator can read it.</p>
    {/if}
  {:else if view?.kind === "grant"}
    {@const grant = view}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("lib-view-back", 0), onSelect: () => back() }}>‹ {grant.emulator[1]}</button>
    <p class="note">This lets {grant.emulator[1]} read <strong>{grant.folder.path}</strong> (read-only), by running:</p>
    <pre>flatpak override --user --filesystem={grant.folder.path}:ro {flatpakOf(grant.emulator[0])}</pre>
    <p class="note">You can take it back later in Flatseal or with <code>flatpak override --user --reset</code>.</p>
    <ChoiceRow label="Allow" focus={place("lib-grant-confirm", 1)}
      onselect={() => void run(async () => {
        await api.grant_emulator_access(grant.emulator[0], grant.folder.path);
        await load();
        back();
      }, `${grant.emulator[1]} can read ${grant.folder.path} now.`)} />
    <ChoiceRow label="Cancel" focus={place("lib-grant-cancel", 2)} onselect={() => back()} />
  {:else if view?.kind === "add"}
    <button class="ps-btn ps-focus" use:focusable={{ ...place("lib-view-back", 0), onSelect: () => back() }}>‹ Add a ROM Folder</button>
    <p class="note">Enter the folder's full path. Put each console's games in a folder named after it inside (gba, snes, psx, ps2…), or name the folder itself that way.</p>
    <input bind:this={folderInput} bind:value={newFolder} class="path ps-focus" placeholder="/home/you/Games/ROMs"
      autocomplete="off" spellcheck="false"
      onkeydown={(event) => { if (event.key === "Enter") { event.stopPropagation(); addFolder(); } }}
      use:focusable={{ ...place("lib-folder-path", 1), onSelect: () => focusManager.focus("lib-osk-key-1-0") }} />
    <OnScreenKeyboard id="lib-osk" scope="settings" zone="settings-content" startRow={startRow + 2} doneLabel="Add"
      oninput={(text) => { newFolder += text; }}
      ondelete={() => { newFolder = Array.from(newFolder).slice(0, -1).join(""); }}
      ondone={addFolder} />
  {:else if !sources}
    <p class="note">{message || "Looking for games…"}</p>
  {:else}
    <Toggle label="Steam Games" checked={deck.settings.librarySteam ?? true} focus={place("lib-steam", 0)}
      onchange={(librarySteam) => void run(async () => {
        await deck.updateSettings({ librarySteam });
        if (librarySteam) await rescan("Steam games added");
      })} />
    <p class="note">
      {#if !sources.steamFound}Steam isn't installed.
      {:else}{sources.steamGames === 1 ? "1 installed game" : `${sources.steamGames} installed games`} (Proton and the Steam runtimes are left out). They open through Steam.{/if}
    </p>
    <Toggle label="Emulated Games" checked={deck.settings.libraryEmulators ?? true} focus={place("lib-emulators", 1)}
      onchange={(libraryEmulators) => void run(async () => {
        await deck.updateSettings({ libraryEmulators });
        if (libraryEmulators) await rescan("Emulated games added");
      })} />
    <p class="note">
      {#if sources.emulators.length === 0}No emulators found. Console+ knows {KNOWN}.
      {:else}Installed: {sources.emulators.map((entry) => entry.flatpak ? `${entry.name} (Flatpak)` : entry.name).join(", ")}.{/if}
    </p>

    <p class="note">Turning a source off stops new games being added. Games already in the library stay until you remove them.</p>

    <h3>ROM folders</h3>
    {#each sources.folders as folder, index (folder.path)}
      <ChoiceRow label={folder.path} value={folder.roms === 1 ? "1 game" : `${folder.roms} games`}
        detail={folder.blocked.length ? `${folder.blocked.map(([, name]) => name).join(" and ")} can't read it yet` : folder.custom ? "Added by you" : "Found by Console+"}
        focus={place(`lib-folder-${index}`, 2 + index)}
        onselect={() => void show({ kind: "folder", folder }, folder.blocked.length ? "lib-grant-0" : folder.custom ? "lib-folder-remove" : "lib-view-back")} />
    {:else}
      <p class="note">None yet. Console+ looks in ~/ROMs, ~/Emulation/roms, Dolphin's game folders, and ROMs folders on drives.</p>
    {/each}
    <ChoiceRow label="Add a Folder…" focus={place("lib-folder-add", 2 + sources.folders.length)}
      onselect={() => void show({ kind: "add" }, "lib-folder-path")} />

    {#if playable.length}
      <h3>Emulator for each console</h3>
      {#each playable as platform, index (platform.id)}
        <ChoiceRow label={platform.name} value={emulatorName(platform.chosen)}
          detail={platform.emulators.length > 1 ? "Select to change" : undefined}
          focus={place(`lib-platform-${platform.id}`, 3 + sources.folders.length + index)}
          onselect={() => chooseEmulator(platform)} />
      {/each}
    {/if}
    <ChoiceRow label="Look for New Games Now" detail="Otherwise the library checks every 30 seconds while it's open."
      focus={place("lib-rescan", 3 + sources.folders.length + playable.length)}
      onselect={() => void run(() => rescan("Library checked"))} />
  {/if}
  {#if message}<p class="message" role="status">{message}</p>{/if}
</section>

<style>
  .system-page { display: grid; gap: 10px; }
  h3 { margin: 18px 0 2px; font-size: calc(19px * var(--text-scale, 1)); font-weight: 500; color: #b9bcc8; }
  .note { font-size: calc(17px * var(--text-scale, 1)); line-height: 1.45; color: #aeb2bf; }
  .message { font-size: calc(18px * var(--text-scale, 1)); color: var(--fg); }
  pre { padding: 12px 16px; border-radius: 8px; background: #0b0d14b3; font-size: calc(15px * var(--text-scale, 1)); white-space: pre-wrap; word-break: break-all; }
  .path { --focus-radius: 8px; height: 54px; padding: 0 18px; border-radius: 8px; border: 1px solid #ffffff2e; background: #0b0d14b3; color: var(--fg); font: inherit; font-size: calc(20px * var(--text-scale, 1)); }
</style>
