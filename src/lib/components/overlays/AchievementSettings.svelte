<script lang="ts">
  import { tick } from "svelte";
  import { focusable, focusManager } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import ChoiceRow from "../common/ChoiceRow.svelte";
  import OnScreenKeyboard from "../common/OnScreenKeyboard.svelte";

  const fields = [
    { key: "steamApiKey", label: "Steam Web API key" },
    { key: "raUsername", label: "RetroAchievements username" },
    { key: "raApiKey", label: "RetroAchievements Web API key" },
  ] as const;
  type Field = typeof fields[number]["key"];
  type Editor = { key: Field | "rom"; label: string; id: string; gameId?: string };
  let editor = $state<Editor | null>(null);
  let value = $state("");
  let message = $state("");
  let saving = $state(false);
  const roms = $derived(deck.games.filter(g => g.source === "emulator" && g.platform && g.romPath));
  const place = (id: string, row: number) => ({ id, row, col: 0, scope: "settings", zone: "settings-content" });

  async function edit(next: Editor, current: string) {
    editor = next;
    value = current;
    message = "";
    await tick();
    focusManager.focus("achievement-value", { playSound: false });
  }

  export function back() {
    if (!editor) return false;
    const id = editor.id;
    editor = null;
    value = "";
    message = "";
    void tick().then(() => focusManager.focus(id, { playSound: false }));
    return true;
  }

  async function save() {
    if (!editor || saving) return;
    const current = editor;
    const v = value.trim();
    saving = true;
    try {
      if (current.key === "rom") {
        if (v && (!/^\d+$/.test(v) || Number(v) < 1 || Number(v) > 4294967295)) {
          message = "Enter a positive game ID or leave it empty for automatic matching.";
          return;
        }
        const game = deck.games.find(g => g.id === current.gameId);
        if (!game) throw new Error("Game no longer in the library.");
        await deck.setRetroGameId(game.id, v ? Number(v) : null);
      } else if (!await deck.updateSettings({ [current.key]: v || null })) {
        message = "Could not save the account setting.";
        return;
      }
      back();
      if (current.key === "rom") message = "Game ID saved. Choose Sync Achievements to update this game.";
      else void deck.syncAchievements();
    } catch (e) {
      message = e instanceof Error ? e.message : "Could not save.";
    } finally { saving = false; }
  }
</script>

<div class="options">
  {#if editor}
    <label for="achievement-value">{editor.label}</label>
    <input id="achievement-value" class="ps-focus" type={editor.key.endsWith("Key") ? "password" : "text"} bind:value
      autocomplete="off" spellcheck="false" use:focusable={{ ...place("achievement-value",1), onSelect: () => focusManager.focus("achievement-keys-key-0-0") }}
      onkeydown={(e) => { if (e.key === "Enter") { e.stopPropagation(); void save(); } }} />
    <OnScreenKeyboard id="achievement-keys" scope="settings" zone="settings-content" startRow={2} doneLabel="Save"
      oninput={s => value += s} ondelete={() => value = Array.from(value).slice(0,-1).join("")} ondone={() => void save()} />
  {:else}
    {#each fields as field, i (field.key)}
      <ChoiceRow label={field.label} value={field.key === "raUsername" ? deck.settings.raUsername || "Enter username" : deck.settings[field.key] ? "Saved" : "Enter key"}
        focus={place("achievement-"+field.key,i+1)}
        onselect={() => void edit({ ...field, id: "achievement-"+field.key }, deck.settings[field.key] ?? "")} />
    {/each}
    <ChoiceRow label="Sync Achievements" value={deck.syncingAchievements ? "Syncing…" : undefined}
      detail="Fetch progress for Steam games and matched ROMs. Your last sync is available offline."
      focus={{ ...place("achievement-sync",4), disabled: !!deck.syncingAchievements }} onselect={() => { message = ""; void deck.syncAchievements(); }} />
    {#if deck.syncStatus}<p role="status">{deck.syncStatus}</p>{/if}
    {#if roms.length}<h3>RetroAchievements game IDs</h3>{/if}
    {#each roms as game, i (game.id)}
      <ChoiceRow label={game.title} value={game.raGameId?.toString() ?? "Automatic match"}
        focus={place("achievement-rom-"+game.id,5+i)}
        onselect={() => void edit({ key: "rom", label: game.title + " · RetroAchievements game ID", id: "achievement-rom-"+game.id, gameId: game.id }, game.raGameId?.toString() ?? "")} />
    {/each}
  {/if}
  {#if message}<p role="status">{message}</p>{/if}
</div>
<style>
  .options { display: grid; gap: .6em; }
  label, h3, p, input { font-size: calc(18px * var(--text-scale, 1)); }
  input { padding: .75em 1em; color: var(--fg); background: var(--bg-card); border: 1px solid var(--text-muted); border-radius: 8px; }
  h3 { margin-top: 1em; font-weight: 500; }
</style>
