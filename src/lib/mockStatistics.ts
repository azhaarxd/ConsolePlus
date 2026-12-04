// Session fixtures for the browser preview. The chart and milestones share this history.
import rules from "./milestones.json";
import type { Achievement, ActivitySummary, Game, GameStats, TrophyRank } from "./types";

type Session = { gameId: string; start: number; end: number };
const sessions: Session[] = [];

export function seedSessions(games: Game[]) {
  for (const game of games) {
    if (!game.lastPlayed || !game.playtimeMinutes) continue;
    let end = Date.parse(game.lastPlayed);
    for (let left = game.playtimeMinutes; left > 0; left -= 110) {
      sessions.push({ gameId: game.id, start: end - Math.min(left, 110) * 60000, end });
      const previous = new Date(end);
      previous.setDate(previous.getDate() - 1);
      end = +previous;
    }
  }
}

export function recordMockSession(gameId: string, start: number, end: number) {
  sessions.push({ gameId, start, end });
}

const dateKey = (d: Date) => [d.getFullYear(), String(d.getMonth()+1).padStart(2,"0"), String(d.getDate()).padStart(2,"0")].join("-");

function daysFor(rows: Session[]) {
  const days = new Map<string, number>();
  for (const { start, end } of rows) {
    let cursor = start;
    while (cursor < end) {
      const date = new Date(cursor);
      const key = dateKey(date);
      date.setHours(24, 0, 0, 0);
      const next = Math.min(+date, end);
      days.set(key, (days.get(key) ?? 0) + next - cursor);
      cursor = next;
    }
  }
  return days;
}

function daily(days: Map<string, number>) {
  return Array.from({ length: 30 }, (_, i) => {
    const date = new Date();
    date.setDate(date.getDate() + i - 29);
    const key = dateKey(date);
    return { date: key, minutes: (days.get(key) ?? 0) / 60000 };
  });
}

export function mockGameStats(game: Game): GameStats {
  const rows = sessions.filter(s => s.gameId === game.id);
  const lengths = rows.map(s => s.end - s.start);
  const totalMs = lengths.reduce((sum, ms) => sum + ms, 0);
  return { sessions: rows.length, totalMs, averageMs: rows.length ? Math.floor(totalMs / rows.length) : 0,
    longestMs: Math.max(0, ...lengths), firstPlayed: rows.length ? new Date(Math.min(...rows.map(s => s.start))).toISOString() : null,
    lastPlayed: game.lastPlayed ?? null, daily: daily(daysFor(rows)) };
}

export function mockActivity(games: Game[]): ActivitySummary {
  const ids = new Set(games.map(g => g.id));
  const rows = sessions.filter(s => ids.has(s.gameId));
  const days = daysFor(rows);
  const cursor = new Date();
  if (!days.has(dateKey(cursor))) cursor.setDate(cursor.getDate() - 1);
  let currentStreak = 0;
  while (days.has(dateKey(cursor))) {
    currentStreak++;
    cursor.setDate(cursor.getDate() - 1);
  }
  const mostPlayed = games.map(g => ({ id: g.id, title: g.title, totalMs: mockGameStats(g).totalMs }))
    .filter(g => g.totalMs > 0).sort((a,b) => b.totalMs - a.totalMs || a.title.localeCompare(b.title));
  return { totalMs: mostPlayed.reduce((sum,g) => sum + g.totalMs,0), sessions: rows.length, gamesPlayed: mostPlayed.length,
    currentStreak, mostPlayed: mostPlayed.slice(0,5), daily: daily(days) };
}

export function mockMilestones(games: Game[]): Achievement[] {
  const library = mockActivity(games);
  return [...games, null].flatMap(game => {
    const stats = game && mockGameStats(game);
    const hours = (stats?.totalMs ?? 0) / 3600000;
    const unlocked: Record<string, boolean> = {
      first: Boolean(stats?.sessions), hour: hours >= 1, "ten-hours": hours >= 10, "fifty-hours": hours >= 50,
      "long-session": (stats?.longestMs ?? 0) >= 3 * 3600000,
      "seven-days": !!game && daysFor(sessions.filter(s => s.gameId === game.id)).size >= 7,
      "ten-games": library.gamesPlayed >= 10, "hundred-hours": library.totalMs >= 100 * 3600000,
    };
    return rules.filter(r => !!r.library === !game).map(r => ({
      id: r.id, title: r.title, description: r.description, rank: r.rank as TrophyRank, gameId: game?.id ?? null,
      source: "console", icon: null, rarityPct: null, unlocked: unlocked[r.id],
    }));
  });
}
