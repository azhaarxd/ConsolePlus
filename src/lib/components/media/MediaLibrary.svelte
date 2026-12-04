<!-- Videos and Music from ~/Videos, ~/Music and the same folders on drives. Videos open full
     screen in mpv (or VLC), where the controller works as a remote; music plays inside Console+
     and shows in Now Playing and the Control Center. -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "../../api";
  import { focusable, focusManager } from "../../focus.svelte";
  import { formatDuration } from "../../mediaTime";
  import { playSelect } from "../../sound";
  import { deck } from "../../state/deck.svelte";
  import { localPlayer } from "../../state/localPlayer.svelte";
  import ButtonGlyph from "../common/ButtonGlyph.svelte";

  const SCOPE = "media-library";
  const TABS = [
    { id: "videos", title: "Videos" },
    { id: "music", title: "Music" },
  ] as const;
  const COLUMNS = 4;

  let tab = $state<"videos" | "music">(deck.mediaLibraryTab);
  let library = $state<api.MediaLibrary>();
  let error = $state("");

  const items = $derived(tab === "videos" ? library?.videos ?? [] : library?.music ?? []);
  const playingId = $derived(localPlayer.current?.id);
  /** Music rows start after Play All and Shuffle. */
  const firstRow = $derived(tab === "music" && items.length ? 1 : 0);

  async function load() {
    error = "";
    try {
      library = await api.media_library();
    } catch (reason) {
      error = reason instanceof Error ? reason.message : String(reason);
    }
  }

  onMount(() => {
    void load();
  });

  /** Switches tab. The tab takes focus first when it hasn't it, since the focused item may
   *  be about to disappear; the tab is set before, so its onFocus doesn't switch again. */
  function selectTab(next: "videos" | "music", index: number) {
    if (tab === next) return;
    tab = next;
    if (focusManager.focusedId !== "lib-tab-" + index) focusManager.focus("lib-tab-" + index, { playSound: false });
  }

  function shuffled(files: api.MediaFile[]): api.MediaFile[] {
    const copy = [...files];
    for (let i = copy.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [copy[i], copy[j]] = [copy[j], copy[i]];
    }
    return copy;
  }

  function play(queue: api.MediaFile[], index: number) {
    playSelect();
    void localPlayer.play(queue, index);
  }

  function folderOf(path: string): string {
    const parts = path.split("/");
    return parts.slice(-2, -1)[0] ?? "";
  }

  const emptyText = $derived(
    tab === "videos"
      ? "No videos yet. Put them in your Videos folder, or a Videos or Movies folder on a drive."
      : "No music yet. Put it in your Music folder, or a Music folder on a drive."
  );
</script>

<div class="library" role="dialog" aria-modal="true" aria-label="Media Library">
  <header><h1>Media Library</h1><time>{deck.clockText}</time></header>
  <nav aria-label="Media Library sections">
    {#each TABS as entry, i (entry.id)}
      <button class="ps-focus" class:current={tab === entry.id} use:focusable={{
        id: "lib-tab-" + i, scope: SCOPE, zone: "lib-tabs", col: i, downZone: "lib-items",
        onFocus: () => selectTab(entry.id, i), onSelect: () => selectTab(entry.id, i),
      }}>{entry.title}</button>
    {/each}
  </nav>

  <div class="content" data-focus-scroll class:has-player={Boolean(localPlayer.current)}>
    {#if error}
      <p class="note" role="alert">{error}</p>
    {:else if !library}
      <p class="note">Looking for videos and music…</p>
    {:else if items.length === 0}
      <p class="note">{emptyText}</p>
      {#if library.folders.length}
        <p class="note small">Looked in {library.folders.join(", ")}.</p>
      {/if}
    {:else if tab === "videos"}
      {#if !library.videoPlayer}
        <p class="note warn">Install mpv (or VLC) to play videos: <code>sudo pacman -S mpv</code></p>
      {/if}
      <div class="grid">
        {#each items as file, i (file.id)}
          <button class="video ps-focus" style="--focus-radius: 10px" use:focusable={{
            id: "lib-item-" + i, scope: SCOPE, zone: "lib-items",
            row: Math.floor(i / COLUMNS), col: i % COLUMNS, upZone: "lib-tabs", downZone: "lib-player",
            onSelect: () => void deck.playVideo(file),
          }}>
            <span class="thumb" aria-hidden="true">
              <svg viewBox="0 0 24 24" width="44" height="44" fill="currentColor"><path d="M8 5v14l11-7L8 5z" /></svg>
            </span>
            <strong>{file.title}</strong>
            <span class="where">{folderOf(file.path)}</span>
          </button>
        {/each}
      </div>
    {:else}
      <div class="actions">
        <button class="ps-btn ps-focus" use:focusable={{
          id: "lib-play-all", scope: SCOPE, zone: "lib-items", row: 0, col: 0, upZone: "lib-tabs",
          onSelect: () => play(items, 0),
        }}>Play All</button>
        <button class="ps-btn ps-focus" use:focusable={{
          id: "lib-shuffle", scope: SCOPE, zone: "lib-items", row: 0, col: 1, upZone: "lib-tabs",
          onSelect: () => play(shuffled(items), 0),
        }}>Shuffle</button>
        <span class="count">{items.length === 1 ? "1 song" : `${items.length} songs`}</span>
      </div>
      <div class="tracks">
        {#each items as file, i (file.id)}
          <button class="track ps-focus" class:playing={playingId === file.id} style="--focus-radius: 10px" use:focusable={{
            id: "lib-item-" + i, scope: SCOPE, zone: "lib-items", row: firstRow + i, col: 0,
            downZone: "lib-player", onSelect: () => play(items, i),
          }}>
            {#if file.art}<img src={file.art} alt="" />{:else}<span class="note-art" aria-hidden="true">♫</span>{/if}
            <span class="meta">
              <strong>{file.title}</strong>
              <span>{[file.artist, file.album].filter(Boolean).join(" · ") || folderOf(file.path)}</span>
            </span>
            {#if playingId === file.id}<span class="badge">{localPlayer.playing ? "Playing" : "Paused"}</span>{:else}<span></span>{/if}
            <span class="length">{file.durationMs ? formatDuration(file.durationMs) : ""}</span>
          </button>
        {/each}
      </div>
    {/if}
  </div>

  {#if localPlayer.current}
    {@const current = localPlayer.current}
    {@const length = localPlayer.durationMs || current.durationMs || 0}
    <footer class="player" aria-label="Music player">
      {#if current.art}<img src={current.art} alt="" />{:else}<span class="note-art" aria-hidden="true">♫</span>{/if}
      <div class="meta">
        <strong>{current.title}</strong>
        <span>{localPlayer.error || current.artist || ""}</span>
        <div class="bar"><span style="width: {length ? Math.min(100, (localPlayer.positionMs / length) * 100) : 0}%"></span></div>
      </div>
      <span class="times">{formatDuration(localPlayer.positionMs)} / {formatDuration(length)}</span>
      <div class="controls">
        {#each [
          { key: "prev", label: "Previous", action: () => void localPlayer.previous(), path: "M6 6h2v12H6V6zm3.5 6 8.5 6V6l-8.5 6z" },
          { key: "back", label: "Back 10 Seconds", action: () => localPlayer.seek(-10_000), path: "M11 18V6l-8.5 6zm.5-6 8.5 6V6z" },
          { key: "toggle", label: localPlayer.playing ? "Pause" : "Play", action: () => localPlayer.toggle(),
            path: localPlayer.playing ? "M6 5h4v14H6V5zm8 0h4v14h-4V5z" : "M8 5v14l11-7L8 5z" },
          { key: "forward", label: "Forward 10 Seconds", action: () => localPlayer.seek(10_000), path: "M13 6v12l8.5-6zm-.5 6L4 6v12z" },
          { key: "next", label: "Next", action: () => void localPlayer.next(), path: "M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z" },
          { key: "stop", label: "Stop", action: () => localPlayer.stop(), path: "M6 6h12v12H6z" },
        ] as button, col (button.key)}
          <button class="control ps-focus" class:main={button.key === "toggle"} style="--focus-radius: 999px"
            aria-label={button.label} use:focusable={{
              id: "lib-player-" + button.key, scope: SCOPE, zone: "lib-player", col, upZone: "lib-items",
              onSelect: () => { playSelect(); button.action(); },
            }}>
            <svg viewBox="0 0 24 24" width="20" height="20" fill="currentColor"><path d={button.path} /></svg>
          </button>
        {/each}
      </div>
    </footer>
  {/if}

  <button class="back" aria-label="Back" onclick={() => deck.closeOverlay()}><ButtonGlyph button="circle" size={20} /> Back</button>
</div>

<style>
  .library { position: absolute; inset: 0; z-index: 64; overflow: hidden; background: var(--system-wall); display: flex; flex-direction: column; }
  header { display: flex; justify-content: space-between; align-items: center; margin: 52px var(--safe-x) 28px; }
  h1 { font-size: 46px; font-weight: 300; }
  time { font-size: calc(32px * var(--text-scale, 1)); font-weight: 300; }
  nav { display: flex; gap: 29px; margin: 0 var(--safe-x) 22px; }
  nav button { --focus-radius: 6px; font-size: calc(28px * var(--text-scale, 1)); font-weight: 300; padding: 5px 12px; color: #c2c4ce; cursor: pointer; }
  nav .current { color: var(--fg); font-weight: 500; }
  .content { flex: 1; overflow-y: auto; padding: 8px var(--safe-x) 90px; scrollbar-width: none; }
  .content.has-player { padding-bottom: 150px; }
  .note { font-size: calc(22px * var(--text-scale, 1)); font-weight: 300; color: #c9ccd8; max-width: 1000px; }
  .note.small { margin-top: 10px; font-size: calc(17px * var(--text-scale, 1)); color: #9fa3b0; }
  .note.warn { margin-bottom: 18px; color: #ffd08a; }
  code { padding: 2px 8px; border-radius: 6px; background: #ffffff14; }
  .grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 18px; }
  .video { display: grid; gap: 6px; padding: 10px; border-radius: 10px; text-align: left; cursor: pointer; color: var(--fg); }
  .video:global([data-focused="true"]) { background: #ffffff14; }
  .thumb { display: flex; align-items: center; justify-content: center; aspect-ratio: 16 / 9; border-radius: 8px; background: linear-gradient(150deg, #24365a, #11151f); color: #ffffffcc; }
  .video strong { font-size: calc(19px * var(--text-scale, 1)); font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .where { font-size: calc(15px * var(--text-scale, 1)); color: #9fa3b0; }
  .actions { display: flex; align-items: center; gap: 14px; margin-bottom: 16px; }
  .count { margin-left: 8px; font-size: calc(17px * var(--text-scale, 1)); color: #9fa3b0; }
  .tracks { display: grid; gap: 4px; max-width: 1240px; }
  .track { display: grid; grid-template-columns: 54px 1fr auto 70px; align-items: center; gap: 16px; padding: 8px 14px; border-radius: 10px; text-align: left; cursor: pointer; color: var(--fg); }
  .track:global([data-focused="true"]) { background: #ffffff14; }
  .track.playing strong { color: #9cc3ff; }
  img, .note-art { width: 54px; height: 54px; border-radius: 6px; object-fit: cover; }
  .note-art { display: flex; align-items: center; justify-content: center; background: #ffffff12; font-size: 22px; color: #b9bcc8; }
  .meta { display: grid; gap: 2px; min-width: 0; }
  .meta strong { font-size: calc(19px * var(--text-scale, 1)); font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta span { font-size: calc(15px * var(--text-scale, 1)); color: #a8acb9; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .badge { padding: 3px 10px; border-radius: 999px; background: #9cc3ff26; color: #cfe0ff; font-size: calc(13px * var(--text-scale, 1)); }
  .length, .times { font-size: calc(15px * var(--text-scale, 1)); color: #a8acb9; font-variant-numeric: tabular-nums; text-align: right; }
  .player { position: absolute; left: var(--safe-x); right: var(--safe-x); bottom: 70px; display: grid; grid-template-columns: 54px minmax(0, 1fr) auto auto; align-items: center; gap: 18px; padding: 14px 20px; border-radius: 14px; background: rgba(24, 27, 36, 0.9); border: 1px solid rgb(var(--fg-rgb) / 0.1); backdrop-filter: blur(22px); }
  .bar { height: 4px; margin-top: 6px; border-radius: 2px; background: rgb(var(--fg-rgb) / 0.16); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--fg); }
  .controls { display: flex; gap: 8px; }
  .control { width: 42px; height: 42px; border-radius: 50%; display: inline-flex; align-items: center; justify-content: center; background: rgb(var(--fg-rgb) / 0.1); color: var(--fg); cursor: pointer; }
  .control.main { width: 48px; height: 48px; background: rgb(var(--fg-rgb) / 0.2); }
  .back { position: absolute; bottom: 25px; right: var(--safe-x); font-size: calc(21px * var(--text-scale, 1)); cursor: pointer; display: inline-flex; align-items: center; gap: 8px; }
</style>
