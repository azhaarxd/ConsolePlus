<script lang="ts">
  import { get_activity_summary, get_game_stats } from "../../api";
  import { tick } from "svelte";
  import { focusable, focusManager } from "../../focus.svelte";
  import { deck } from "../../state/deck.svelte";
  import { playTime } from "../../statistics";
  import type { ActivitySummary, GameStats } from "../../types";

  let stats = $state<GameStats | null>(null);
  let library = $state<ActivitySummary | null>(null);
  let error = $state("");
  const game = $derived(deck.games.find(g => g.id === deck.statsGameId));
  const daily = $derived(stats?.daily ?? library?.daily ?? []);
  const maximum = $derived(Math.max(1, ...daily.map(day => day.minutes)));
  const scale = $derived(maximum > 60 ? Math.ceil(maximum / 60) * 60 : Math.ceil(maximum));

  $effect(() => {
    const id = deck.statsGameId;
    let active = true;
    stats = null;
    library = null;
    error = "";
    const load = id ? get_game_stats(id).then(s => { if (active) stats = s; })
      : get_activity_summary().then(s => { if (active) library = s; });
    void load.catch(e => { if (active) error = e instanceof Error ? e.message : "Could not load activity."; });
    return () => { active = false; };
  });

  async function selectScope(id: string | null) {
    deck.statsGameId = id;
    await tick();
    focusManager.focus(id ? "statistics-library" : "statistics-back", { playSound: false });
  }

  function shortDate(date: string) {
    return new Date(date + "T12:00:00").toLocaleDateString(undefined, { month: "short", day: "numeric" });
  }
  const playedDate = (iso: string | null) => iso ? new Date(iso).toLocaleDateString() : "—";
  const place = (id: string, row: number, col: number) => ({ id, row, col, scope: "statistics", zone: "statistics" });
</script>

<section class="statistics" data-focus-scroll aria-label="Statistics">
  <header>
    <div><p>{game?.title ?? "Game Library"}</p><h1>Statistics</h1></div>
    <nav aria-label="Statistics controls">
      {#if game}
        <button class="ps-btn ps-focus" use:focusable={{ ...place("statistics-library",0,0), onSelect: () => void selectScope(null) }}>All games</button>
      {/if}
      <button class="ps-btn ps-focus" use:focusable={{ ...place("statistics-back",0,1), onSelect: () => deck.closeOverlay() }}>Back</button>
    </nav>
  </header>

  {#if error}<p role="status">{error}</p>
  {:else if stats || library}
    <dl class="totals">
      <div><dt>Total played</dt><dd>{playTime((stats ?? library)!.totalMs)}</dd></div>
      <div><dt>Sessions</dt><dd>{(stats ?? library)!.sessions}</dd></div>
      {#if stats}
        <div><dt>Average session</dt><dd>{playTime(stats.averageMs)}</dd></div>
        <div><dt>Longest session</dt><dd>{playTime(stats.longestMs)}</dd></div>
        <div><dt>First played</dt><dd>{playedDate(stats.firstPlayed)}</dd></div>
        <div><dt>Last played</dt><dd>{playedDate(stats.lastPlayed)}</dd></div>
      {:else if library}
        <div><dt>Games played</dt><dd>{library.gamesPlayed}</dd></div>
        <div><dt>Current streak</dt><dd>{library.currentStreak} {library.currentStreak === 1 ? "day" : "days"}</dd></div>
      {/if}
    </dl>
    <figure>
      <figcaption>Daily playtime <span>Last 30 days</span></figcaption>
      <svg viewBox="0 0 900 145" role="img" aria-label="Recorded playtime for each of the last 30 local dates. Daily minutes are listed in the table.">
        <text x="0" y="16">{scale >= 60 ? playTime(scale * 60000) : scale + "m"}</text>
        <text x="0" y="109">0m</text>
        <line x1="61" x2="897" y1="109" y2="109"/>
        {#each daily as day, i (day.date)}
          {@const height = day.minutes / scale * 92}
          <rect x={64 + 28*i} y={109-height} width="19" {height} rx="2"><title>{day.date} · {playTime(day.minutes * 60000)}</title></rect>
        {/each}
        {#if daily.length}
          <text x="61" y="137">{shortDate(daily[0].date)}</text>
          <text x="475" y="137" text-anchor="middle">{shortDate(daily[14].date)}</text>
          <text x="897" y="137" text-anchor="end">{shortDate(daily[29].date)}</text>
        {/if}
      </svg>
      <table class="sr-only"><caption>Recorded minutes by local date</caption><thead><tr><th>Date</th><th>Minutes</th></tr></thead>
        <tbody>{#each daily as day (day.date)}<tr><th scope="row">{day.date}</th><td>{day.minutes.toLocaleString(undefined, { maximumFractionDigits: 3 })}</td></tr>{/each}</tbody>
      </table>
    </figure>
    {#if library}
      <h2>Most played</h2>
      {#each library.mostPlayed as item, i (item.id)}
        <button class="ranked ps-focus" use:focusable={{ ...place("statistics-game-"+item.id,1+i,0), onSelect: () => void selectScope(item.id) }}>
          <span>{item.title}</span><strong>{playTime(item.totalMs)}</strong>
        </button>
      {:else}<p>Play a game to start your history.</p>{/each}
    {/if}
  {:else}<p role="status">Loading activity…</p>{/if}
</section>

<style>
  .statistics { position: absolute; inset: 0; overflow: auto; background: var(--bg-deep); color: var(--fg); padding: 5vh var(--safe-x); }
  header, nav, .ranked, figcaption { display: flex; align-items: center; justify-content: space-between; gap: 1rem; }
  header, figure, .totals, .ranked, h2 { max-width: 1120px; margin-inline: auto; }
  h1 { font-size: calc(44px * var(--text-scale, 1)); font-weight: 400; margin: 0; }
  header p, dt, figcaption span { color: var(--text-secondary); font-size: calc(16px * var(--text-scale, 1)); }
  .totals { display: flex; flex-wrap: wrap; gap: 1em 3em; margin-block: 3vh; }
  dd { margin: .2em 0 0; font-size: calc(25px * var(--text-scale, 1)); font-variant-numeric: tabular-nums; }
  figure { position: relative; padding: 2vh 2vw; border-radius: 12px; background: var(--bg-card); }
  figcaption, h2 { font-size: calc(22px * var(--text-scale, 1)); font-weight: 500; }
  svg { display: block; width: 100%; margin-top: 1vh; }
  rect { fill: var(--accent); }
  text { fill: var(--text-secondary); font-size: calc(14px * var(--text-scale, 1)); }
  line { stroke: var(--text-secondary); }
  h2 { margin-block: 2vh .4em; }
  .ranked { width: 100%; background: transparent; color: inherit; padding: .45em .65em; font-size: calc(18px * var(--text-scale, 1)); border-bottom: 1px solid var(--bg-card); }
  .sr-only { position: absolute; height: 1px; width: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
