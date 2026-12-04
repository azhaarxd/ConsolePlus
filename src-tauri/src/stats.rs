//! Session time is measured by a monotonic clock. The wall-clock interval only determines
//! which local dates receive that time. Imported time has no interval.
use crate::model::{Achievement, DailyPlay, GameStats};
use chrono::{DateTime, Days, NaiveDate, TimeZone, Utc};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Default)]
pub struct History {
    pub recorded_ms: i64,
    pub sessions: usize,
    pub longest_ms: i64,
    first: Option<DateTime<Utc>>,
    last: Option<DateTime<Utc>>,
    pub days: BTreeMap<NaiveDate, i64>,
}

fn next_day_start<T: TimeZone>(zone: &T, date: NaiveDate) -> DateTime<Utc> {
    // Some clock changes skip midnight (occasionally a whole date).
    let mut midnight = date.succ_opt().unwrap().and_hms_opt(0, 0, 0).unwrap();
    loop {
        if let Some(start) = zone.from_local_datetime(&midnight).earliest() {
            return start.to_utc();
        }
        midnight += chrono::Duration::minutes(1);
    }
}

fn wall_nanos(t: DateTime<Utc>) -> i128 {
    i128::from(t.timestamp()) * 1_000_000_000 + i128::from(t.timestamp_subsec_nanos())
}

impl History {
    pub fn add<T: TimeZone>(
        &mut self,
        zone: &T,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        ms: i64,
    ) {
        self.sessions += 1;
        self.first = Some(self.first.unwrap_or(start).min(start));
        self.last = Some(self.last.unwrap_or(end).max(end));
        self.recorded_ms += ms;
        self.longest_ms = self.longest_ms.max(ms);
        let start_ns = wall_nanos(start);
        let span = wall_nanos(end) - start_ns;
        let mut cursor = start;
        let mut assigned = 0;
        while assigned < ms {
            let date = cursor.with_timezone(zone).date_naive();
            let boundary = next_day_start(zone, date);
            let through = if boundary >= end || span <= 0 {
                ms
            } else {
                (i128::from(ms) * (wall_nanos(boundary) - start_ns) / span) as i64
            };
            if through > assigned {
                *self.days.entry(date).or_default() += through - assigned;
            }
            assigned = through;
            cursor = boundary;
        }
    }

    pub fn game_stats(
        &self,
        base_ms: i64,
        today: NaiveDate,
        imported_last: Option<String>,
    ) -> GameStats {
        GameStats {
            total_ms: base_ms + self.recorded_ms,
            sessions: self.sessions,
            average_ms: self
                .recorded_ms
                .checked_div(self.sessions as i64)
                .unwrap_or(0),
            longest_ms: self.longest_ms,
            first_played: self.first.map(|d| d.to_rfc3339()),
            last_played: self.last.map(|d| d.to_rfc3339()).or(imported_last),
            daily: daily(&self.days, today),
        }
    }
}

pub fn daily(days: &BTreeMap<NaiveDate, i64>, today: NaiveDate) -> Vec<DailyPlay> {
    (0..30)
        .rev()
        .map(|ago| {
            let date = today - Days::new(ago);
            DailyPlay {
                date: date.to_string(),
                minutes: days.get(&date).copied().unwrap_or(0) as f64 / 60_000.0,
            }
        })
        .collect()
}

pub fn streak(days: &BTreeMap<NaiveDate, i64>, today: NaiveDate) -> usize {
    let mut date = if days.contains_key(&today) {
        today
    } else {
        today - Days::new(1)
    };
    let mut n = 0;
    while days.contains_key(&date) {
        n += 1;
        date = date.pred_opt().unwrap();
    }
    n
}

#[derive(Deserialize)]
struct Rule {
    id: String,
    title: String,
    description: String,
    rank: String,
    #[serde(default)]
    library: bool,
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../src/lib/milestones.json"))
        .expect("milestone definitions")
});

pub fn milestones(
    game_id: Option<&str>,
    history: &History,
    played_games: usize,
) -> Vec<Achievement> {
    const HOUR: i64 = 3_600_000;
    RULES
        .iter()
        .filter(|rule| rule.library == game_id.is_none())
        .map(|rule| {
            let unlocked = match rule.id.as_str() {
                "first" => history.sessions >= 1,
                "hour" => history.recorded_ms >= HOUR,
                "ten-hours" => history.recorded_ms >= 10 * HOUR,
                "fifty-hours" => history.recorded_ms >= 50 * HOUR,
                "long-session" => history.longest_ms >= 3 * HOUR,
                "seven-days" => history.days.len() >= 7,
                "ten-games" => played_games >= 10,
                "hundred-hours" => history.recorded_ms >= 100 * HOUR,
                _ => unreachable!("unknown milestone"),
            };
            Achievement {
                game_id: game_id.map(str::to_owned),
                source: "console".into(),
                id: rule.id.clone(),
                title: rule.title.clone(),
                description: rule.description.clone(),
                rank: rule.rank.clone(),
                unlocked,
                rarity_pct: None,
                icon: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;
    #[test]
    fn splits_scaled_time_across_local_midnight_and_keeps_empty_dates() {
        let zone = FixedOffset::east_opt(19800).unwrap();
        let start = "2025-02-11T18:00:00Z".parse().unwrap();
        let end = "2025-02-11T20:00:00Z".parse().unwrap();
        let mut h = History::default();
        h.add(&zone, start, end, 3_600_003);
        let today = end.with_timezone(&zone).date_naive();
        assert_eq!(h.days[&today], 2_700_003);
        assert_eq!(h.days[&(today - Days::new(1))], 900_000);
        let stats = h.game_stats(12345, today, None);
        assert_eq!(stats.total_ms, 3_612_348);
        assert_eq!(stats.average_ms, 3_600_003);
        assert_eq!(stats.daily.len(), 30);
        assert_eq!(stats.daily[27].minutes, 0.0);
        assert_eq!(stats.daily[28].minutes, 15.0);
        assert_eq!(streak(&h.days, today), 2);
        assert_eq!(streak(&h.days, today + Days::new(1)), 2);
        assert_eq!(streak(&h.days, today + Days::new(2)), 0);
    }

    #[test]
    fn preserves_fractional_wall_time_at_a_day_boundary() {
        let mut h = History::default();
        let start = "2025-02-11T23:59:59.9995Z".parse().unwrap();
        let end = "2025-02-12T00:00:00.0005Z".parse().unwrap();
        h.add(&Utc, start, end, 2);
        assert_eq!(h.days[&start.date_naive()], 1);
        assert_eq!(h.days[&end.date_naive()], 1);
    }

    #[test]
    fn milestone_thresholds_use_recorded_sessions() {
        let today = Utc::now().date_naive();
        let mut h = History::default();
        assert!(milestones(Some("g"), &h, 0).iter().all(|a| !a.unlocked));
        h.sessions = 7;
        h.recorded_ms = 50 * 3_600_000;
        h.longest_ms = 3 * 3_600_000;
        for d in 0..7 {
            h.days.insert(today - Days::new(d), 1);
        }
        assert!(milestones(Some("g"), &h, 0)
            .iter()
            .all(|a| a.unlocked && a.rarity_pct.is_none()));
        assert!(milestones(None, &h, 9).iter().all(|a| !a.unlocked));
        h.recorded_ms *= 2;
        assert!(milestones(None, &h, 10).iter().all(|a| a.unlocked));
    }
}
