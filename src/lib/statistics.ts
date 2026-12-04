import type { Achievement, TrophyRank } from "./types";

export function playTime(ms: number): string {
  const mins = Math.floor(ms / 60000);
  if (ms > 0 && !mins) return "<1m";
  const hours = Math.floor(mins / 60);
  return hours ? `${hours}h${mins % 60 ? ` ${mins % 60}m` : ""}` : `${mins}m`;
}

export function achievementSummary(entries: Achievement[]) {
  const total: Record<TrophyRank, number> = { platinum: 0, gold: 0, silver: 0, bronze: 0 };
  const earned = { ...total };
  let count = 0;
  for (const entry of entries) {
    total[entry.rank]++;
    if (entry.unlocked) {
      earned[entry.rank]++;
      count++;
    }
  }
  return { entries, total, earned, count, progressPct: entries.length ? Math.round(100 * count / entries.length) : 0 };
}
