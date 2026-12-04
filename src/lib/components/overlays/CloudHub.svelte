<!-- Cloud Gaming: open a streaming service, play the cloud titles in the library, or add one by
     its link. Services open in their own app when one is installed, else in a browser profile
     of their own (so each keeps its sign-in). -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import * as api from "../../api";
  import { focusable, focusManager } from "../../focus.svelte";
  import { playSelect } from "../../sound";
  import { deck } from "../../state/deck.svelte";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";
  import OnScreenKeyboard from "../common/OnScreenKeyboard.svelte";

  const TABS = ["Services", "Your Cloud Games", "Add a Game"] as const;
  type Tab = (typeof TABS)[number];
  const SCOPE = "cloud";

  let tab = $state<Tab>("Services");
  let selected = $state(0);
  let services = $state<api.CloudService[]>([]);
  let loadError = $state("");

  let service = $state("geforcenow");
  let title = $state("");
  let link = $state("");
  let field = $state<"title" | "link">("title");
  let formError = $state("");
  let adding = $state(false);
  let titleInput = $state<HTMLInputElement>();
  let linkInput = $state<HTMLInputElement>();

  const cloudGames = $derived(deck.orderedGames.filter((game) => game.source === "cloud"));
  const serviceName = (id?: string) => services.find((entry) => entry.id === id)?.name ?? "Cloud";

  function opensIn(entry: api.CloudService): string {
    if (entry.app) return `Opens in the ${entry.name} app.`;
    if (entry.browser) return `Opens in ${entry.browser}, with a sign-in kept just for ${entry.name}.`;
    return "Needs a web browser: install Chromium to play.";
  }

  type Tile = { key: string; title: string; detail: string; tone: string; art?: string; action: () => void };
  const tiles = $derived.by<Tile[]>(() => {
    if (tab === "Services") {
      return services.map((entry) => ({
        key: entry.id, title: entry.name, detail: opensIn(entry), tone: entry.id,
        action: () => void open(entry),
      }));
    }
    const games: Tile[] = cloudGames.map((game) => ({
      key: game.id, title: game.title, detail: `On ${serviceName(game.cloudService)}`,
      tone: game.cloudService ?? "", art: game.art.grid, action: () => deck.focusGameOnHome(game.id),
    }));
    return [...games, {
      key: "add", title: "Add a Game", detail: "Add a cloud game to your library by its link.", tone: "add",
      action: () => void showForm(),
    }];
  });
  const current = $derived(tiles[selected] ?? tiles[0]);

  function selectTab(next: Tab) {
    if (tab === next) return;
    tab = next;
    selected = 0;
    formError = "";
  }

  async function open(entry: api.CloudService) {
    try {
      await api.open_cloud_service(entry.id);
    } catch (error) {
      deck.pushToast({ title: `Could not open ${entry.name}`, subtitle: String(error), kind: "info" });
    }
  }

  /** Switches tab by focusing it first: a focused tile that disappears would otherwise hand
   *  focus to the first tab, which switches back to Services. */
  async function goToTab(index: number, focusId: string) {
    focusManager.focus("cloud-tab-" + index, { playSound: false });
    selectTab(TABS[index]);
    await tick();
    focusManager.focus(focusId);
  }

  function showForm() {
    void goToTab(2, "cloud-service-0");
  }

  function startTyping(which: "title" | "link") {
    field = which;
    focusManager.focus("cloud-osk-key-1-0");
  }

  async function add() {
    if (adding) return;
    adding = true;
    formError = "";
    try {
      await deck.addCloudGame(service, title, link);
      title = "";
      link = "";
      field = "title";
      await goToTab(1, "cloud-item-0");
    } catch (error) {
      formError = String(error).replace(/^Error: /, "");
    } finally {
      adding = false;
    }
  }

  function type(text: string) {
    if (field === "title") title += text;
    else link += text;
  }
  function erase() {
    if (field === "title") title = Array.from(title).slice(0, -1).join("");
    else link = Array.from(link).slice(0, -1).join("");
  }

  onMount(() => {
    void api.cloud_services()
      .then((list) => { services = list; })
      .catch((error) => { loadError = String(error); });
    // Back leaves the form for the tabs before it closes the hub.
    const back = (event: Event) => {
      if (tab !== "Add a Game") return;
      const active = document.activeElement;
      if (active === titleInput || active === linkInput) {
        event.preventDefault();
        (active as HTMLInputElement).blur();
        focusManager.focus(active === titleInput ? "cloud-title" : "cloud-link");
      } else if (/^cloud-(service|title|link|osk|add)/.test(focusManager.focusedId ?? "")) {
        event.preventDefault();
        focusManager.focus("cloud-tab-2");
      }
    };
    window.addEventListener("consoleplus:back", back);
    return () => window.removeEventListener("consoleplus:back", back);
  });
</script>

<div class="store cloud" role="dialog" aria-modal="true" aria-label="Cloud Gaming">
  {#if current?.art && tab !== "Add a Game"}
    {#key current}<img class="backdrop" src={current.art} alt="" />{/key}
  {/if}
  <div class="shade tone-{tab === 'Add a Game' ? service : current?.tone ?? ''}"></div>
  <header><h1>Cloud Gaming</h1><time>{deck.clockText}</time></header>
  <nav aria-label="Cloud Gaming sections">
    {#each TABS as t, i}
      <button class:current={tab === t} class="ps-focus" use:focusable={{
        id: "cloud-tab-" + i, scope: SCOPE, zone: "store-tabs", col: i,
        downZone: t === "Add a Game" ? "cloud-form" : "store-content",
        onFocus: () => selectTab(t), onSelect: () => selectTab(t),
      }}>{t}</button>
    {/each}
  </nav>

  {#if tab === "Add a Game"}
    <form class="add" onsubmit={(event) => { event.preventDefault(); void add(); }}>
      <p class="lead">Open the game's page on the service, copy its link, and enter it here. It joins your library and opens straight into the game.</p>
      <div class="services" role="radiogroup" aria-label="Service">
        {#each services as entry, i (entry.id)}
          <button type="button" role="radio" aria-checked={service === entry.id}
            class="chip ps-focus tone-{entry.id}" class:chosen={service === entry.id}
            use:focusable={{ id: "cloud-service-" + i, scope: SCOPE, zone: "cloud-form", row: 0, col: i,
              upZone: "store-tabs", onSelect: () => { playSelect(); service = entry.id; } }}>{entry.name}</button>
        {/each}
      </div>
      <label class:typing={field === "title"}>
        <span>Name</span>
        <input bind:this={titleInput} bind:value={title} placeholder="The game's name" autocomplete="off"
          spellcheck="false" class="ps-focus" onfocus={() => { field = "title"; }}
          use:focusable={{ id: "cloud-title", scope: SCOPE, zone: "cloud-form", row: 1, col: 0,
            onFocus: () => { field = "title"; }, onSelect: () => startTyping("title") }} />
      </label>
      <label class:typing={field === "link"}>
        <span>Link</span>
        <input bind:this={linkInput} bind:value={link} placeholder="https://" autocomplete="off" inputmode="url"
          spellcheck="false" class="ps-focus" onfocus={() => { field = "link"; }}
          use:focusable={{ id: "cloud-link", scope: SCOPE, zone: "cloud-form", row: 2, col: 0,
            onFocus: () => { field = "link"; }, onSelect: () => startTyping("link") }} />
      </label>
      <OnScreenKeyboard id="cloud-osk" scope={SCOPE} zone="cloud-form" startRow={3}
        doneLabel={field === "title" ? "Next" : "Add"}
        oninput={type} ondelete={erase}
        ondone={() => { if (field === "title") startTyping("link"); else void add(); }} />
      <div class="actions">
        <button type="submit" class="ps-btn ps-focus" disabled={adding} use:focusable={{
          id: "cloud-add", scope: SCOPE, zone: "cloud-form", row: 8, col: 0,
          onSelect: () => { playSelect(); void add(); } }}>{adding ? "Adding…" : "Add to Library"}</button>
        {#if formError}<p class="error" role="alert">{formError}</p>{/if}
      </div>
    </form>
  {:else if current}
    <div class="store-copy" aria-live="polite">
      <p>{tab === "Services" ? "Stream games from" : current.key === "add" ? "Cloud Gaming" : current.detail}</p>
      <h2>{current.title}</h2>
      {#if tab === "Services" || current.key === "add"}<p class="detail">{current.detail}</p>{/if}
    </div>
    <div class="shelf" style="--shift: {-Math.max(0, selected - 3) * 296}px">
      {#each tiles as item, i (item.key)}
        <button class="store-tile ps-focus tone-{item.tone}" aria-label={item.title} use:focusable={{
          id: "cloud-item-" + i, scope: SCOPE, zone: "store-content", col: i, upZone: "store-tabs",
          onFocus: () => selected = i, onSelect: () => { playSelect(); item.action(); },
        }}>
          {#if item.art}
            <img src={item.art} alt="" />
          {:else}
            <svg class="mark" viewBox="0 0 64 64" aria-hidden="true">
              {#if item.key === "add"}
                <path d="M32 14v36M14 32h36" stroke="currentColor" stroke-width="4" stroke-linecap="round" />
              {:else}
                <path d="M18 50a12 12 0 0 1-1.5-23.9A17 17 0 0 1 49 23a13.5 13.5 0 0 1-1 27Z" fill="currentColor" opacity=".9" />
                <path d="m28 29 12 7.5L28 44Z" fill="#0b0d12" opacity=".55" />
              {/if}
            </svg>
          {/if}
          <span>{item.title}</span>
        </button>
      {/each}
    </div>
  {:else}
    <div class="empty"><h2>Cloud Gaming</h2><p>{loadError || "Loading services…"}</p></div>
  {/if}
  <button class="back" aria-label="Back" onclick={() => deck.closeOverlay()}><ButtonGlyph button="circle" size={20} /> Back</button>
</div>

<style>
  .store { position: absolute; inset: 0; z-index: 64; overflow: hidden; background: var(--system-wall); }
  .backdrop, .shade { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; pointer-events: none; }
  .backdrop { animation: reveal 330ms ease; }
  .shade { background: linear-gradient(180deg,#080a13b8,transparent 31%,#070810e8),linear-gradient(90deg,#08091094,transparent 77%); transition: background-color 400ms ease; }
  /* A tint per service; no brand marks. */
  .shade.tone-geforcenow { background-color: #3f6b1c66; }
  .shade.tone-xcloud { background-color: #0f5a2a66; }
  .shade.tone-luna { background-color: #4a2a8a66; }
  .shade.tone-boosteroid { background-color: #7a2e1c66; }
  header { position: relative; display: flex; justify-content: space-between; align-items: center; margin: 52px var(--safe-x) 28px; }
  h1 { font-size: 46px; font-weight: 300; }
  time { font-size: calc(32px * var(--text-scale, 1)); font-weight: 300; }
  nav { position: relative; display: flex; gap: 29px; margin: 0 var(--safe-x); }
  nav button { --focus-radius: 6px; font-size: calc(28px * var(--text-scale, 1)); font-weight: 300; padding: 5px 12px; color: #c2c4ce; cursor: pointer; }
  nav .current { color: var(--fg); font-weight: 500; }
  .store-copy, .empty { position: absolute; left: var(--focal-x); bottom: 360px; max-width: 1100px; }
  .store-copy p, .empty p { font-size: calc(26px * var(--text-scale, 1)); font-weight: 300; color: #d1d3dd; }
  .store-copy .detail { margin-top: -8px; font-size: calc(22px * var(--text-scale, 1)); color: #b9bcc8; }
  h2 { margin: 9px 0 20px; font-size: 59px; font-weight: 300; }
  .shelf { position: absolute; bottom: 80px; left: var(--focal-x); display: flex; gap: 16px; transform: translateX(var(--shift)); transition: transform 280ms var(--ease-ps-expo); }
  .store-tile { --focus-radius: 7px; position: relative; width: 280px; height: 245px; border-radius: 7px; background: linear-gradient(150deg,#394a61,#242630); text-align: left; cursor: pointer; color: #eef1f8; }
  .store-tile.tone-geforcenow { background: linear-gradient(150deg,#5d8f2a,#1f2f12); }
  .store-tile.tone-xcloud { background: linear-gradient(150deg,#1f8a43,#0c2a16); }
  .store-tile.tone-luna { background: linear-gradient(150deg,#7451d6,#24174a); }
  .store-tile.tone-boosteroid { background: linear-gradient(150deg,#d05a33,#3a170d); }
  .store-tile.tone-add { background: #ffffff14; border: 2px dashed #ffffff3d; }
  .store-tile img { width: 100%; height: 100%; object-fit: cover; border-radius: inherit; }
  .store-tile .mark { position: absolute; top: 46px; left: 50%; width: 92px; height: 92px; transform: translateX(-50%); }
  .store-tile span { position: absolute; inset: 0; padding: 18px; display: flex; align-items: flex-end; background: linear-gradient(transparent 40%,#080911cf); border-radius: inherit; font-size: calc(24px * var(--text-scale, 1)); }
  .add { position: absolute; top: 210px; left: var(--focal-x); width: 980px; display: grid; gap: 16px; }
  .lead { font-size: calc(22px * var(--text-scale, 1)); font-weight: 300; color: #c9ccd8; max-width: 900px; }
  .services { display: flex; gap: 12px; flex-wrap: wrap; }
  .chip { --focus-radius: 999px; padding: 10px 22px; border-radius: 999px; background: #ffffff14; font-size: calc(20px * var(--text-scale, 1)); color: #d8dbe6; cursor: pointer; }
  .chip.chosen { background: #f2f4f8; color: #10121a; font-weight: 500; }
  label { display: grid; grid-template-columns: 110px 1fr; align-items: center; gap: 16px; font-size: calc(20px * var(--text-scale, 1)); color: #b9bcc8; }
  label.typing span { color: var(--fg); }
  input { --focus-radius: 8px; height: 54px; padding: 0 18px; border-radius: 8px; border: 1px solid #ffffff2e; background: #0b0d14b3; color: var(--fg); font: inherit; font-size: calc(22px * var(--text-scale, 1)); }
  label.typing input { border-color: #ffffff80; }
  .actions { display: flex; align-items: center; gap: 22px; }
  .error { color: #ff9a8a; font-size: calc(20px * var(--text-scale, 1)); }
  .back { position: absolute; bottom: 25px; right: var(--safe-x); font-size: calc(21px * var(--text-scale, 1)); cursor: pointer; display: inline-flex; align-items: center; gap: 8px; }
  @keyframes reveal { from { opacity: .35; } }
</style>
