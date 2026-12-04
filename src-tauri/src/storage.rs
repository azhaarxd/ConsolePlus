use crate::model::{Art, DeckError, Game, NewGame, Result, Settings, Source};
use crate::{
    model::{Achievement, ActivitySummary, GameStats, PlayedGame},
    stats::{self, History},
};
use chrono::{DateTime, Local, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeMap, HashMap};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::OnceCell;

pub const GOW_ID: &str = "god-of-war-iii-remastered";
const GOW_OLD_PLACEHOLDER: &str = "<GOW3_LAUNCH_CMD>";
pub const GOW_LAUNCH_CMD: &str = "gow3 --play";
const SELECT_GAMES: &str = "SELECT g.id, g.data, g.fetched_art, g.base_ms +
    COALESCE((SELECT SUM(s.elapsed_ms) FROM sessions s WHERE s.game_id=g.id), 0),
    (SELECT ended_at FROM sessions s WHERE s.game_id=g.id ORDER BY s.rowid DESC LIMIT 1)
    FROM games g";

pub struct Store {
    db_path: PathBuf,
    initialized: OnceCell<()>,
}

#[derive(Default)]
pub struct GameRecord {
    pub original_art: Art,
    pub fetched_art: Art,
}

pub struct ImportGame {
    pub id: String,
    pub data: NewGame,
    pub elapsed_ms: i64,
}

impl Store {
    pub fn new(db_path: PathBuf) -> Self {
        Self {
            db_path,
            initialized: OnceCell::new(),
        }
    }

    pub async fn run<T: Send + 'static>(
        &self,
        action: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        self.initialized
            .get_or_try_init(|| {
                let path = self.db_path.clone();
                async move { blocking(move || initialize(&path)).await }
            })
            .await?;
        let path = self.db_path.clone();
        blocking(move || action(&mut connect(&path)?)).await
    }
}

pub async fn blocking<T: Send + 'static>(
    action: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(action)
        .await
        .map_err(|error| DeckError::new("worker", error.to_string()))?
}

fn connect(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(3))?;
    db.pragma_update(None, "foreign_keys", true)?;
    Ok(db)
}

fn initialize(path: &Path) -> Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| DeckError::new("database", "Missing data directory."))?;
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    let mut db = connect(path)?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    let tx = db.transaction()?;
    let previous: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    migrate(&tx)?;
    if previous < 2 {
        for (id, history) in histories(&tx, None)? {
            save_unlocks(&tx, stats::milestones(Some(&id), &history, 0))?;
        }
        save_unlocks(&tx, library_milestones(&tx)?)?;
    }
    let gow = NewGame {
        title: "God of War III Remastered".into(),
        source: Source::Custom,
        launch_cmd: GOW_LAUNCH_CMD.into(),
        working_dir: None,
        env: None,
        use_gamescope: false,
        gamescope_args: None,
        art: Art::default(),
        last_played: None,
        ..NewGame::default()
    };
    import(
        &tx,
        vec![ImportGame {
            id: GOW_ID.into(),
            data: gow,
            elapsed_ms: 0,
        }],
    )?;
    migrate_gow_launch_command(&tx)?;
    tx.commit()?;
    Ok(())
}

/// Schema changes in order. `PRAGMA user_version` records how many have run.
/// Only ever append: a released step must never be edited or reordered.
const MIGRATIONS: &[&str] = &[
    // 1: the schema PlayDeck created. `IF NOT EXISTS` lets databases from before
    // versioning (user_version 0) adopt it without changes.
    "
    CREATE TABLE IF NOT EXISTS games (
        id TEXT PRIMARY KEY, data TEXT NOT NULL, fetched_art TEXT NOT NULL DEFAULT '{}',
        base_ms INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE IF NOT EXISTS sessions (
        id TEXT PRIMARY KEY, game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        started_at TEXT NOT NULL, ended_at TEXT NOT NULL, elapsed_ms INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS sessions_game ON sessions(game_id);
    CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS removed_seeds (id TEXT PRIMARY KEY);
    ",
    "CREATE TABLE achievements (
        game_id TEXT REFERENCES games(id) ON DELETE CASCADE,
        source TEXT NOT NULL, id TEXT NOT NULL, data TEXT NOT NULL
    );
    CREATE UNIQUE INDEX achievement_identity ON achievements(IFNULL(game_id,''),source,id);
    CREATE INDEX achievements_game ON achievements(game_id);
    CREATE TRIGGER invalidate_achievement_set AFTER UPDATE OF data ON games BEGIN
        DELETE FROM achievements WHERE game_id=NEW.id AND (
            (source='steam' AND (OLD.data->>'steamAppId' IS NOT NEW.data->>'steamAppId'
                 OR NEW.data->>'source' != 'steam'))
            OR (source='retro' AND (OLD.data->>'raGameId' IS NOT NEW.data->>'raGameId'
                 OR OLD.data->>'platform' IS NOT NEW.data->>'platform'
                 OR OLD.data->>'romPath' IS NOT NEW.data->>'romPath'
                 OR (NEW.data->>'raGameId' IS NULL AND OLD.data->>'title' IS NOT NEW.data->>'title')
                 OR NEW.data->>'source' != 'emulator')));
    END;",
];

/// Brings the schema up to date inside the caller's transaction, so a failed step leaves
/// the database as it was. Returns the schema version now in place.
fn migrate(db: &Connection) -> Result<usize> {
    run_migrations(db, MIGRATIONS)
}

fn run_migrations(db: &Connection, steps: &[&str]) -> Result<usize> {
    let current: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let current = usize::try_from(current).unwrap_or(usize::MAX);
    if current > steps.len() {
        return Err(DeckError::new(
            "databaseNewer",
            "A newer version of Console+ has updated this library. Update Console+ to open it.",
        ));
    }
    for (index, step) in steps.iter().enumerate().skip(current) {
        db.execute_batch(step)?;
        db.pragma_update(None, "user_version", index as i64 + 1)?;
    }
    Ok(steps.len())
}

fn migrate_gow_launch_command(db: &Connection) -> Result<()> {
    let stored: Option<String> = db
        .query_row("SELECT data FROM games WHERE id=?1", [GOW_ID], |row| {
            row.get(0)
        })
        .optional()?;
    let Some(stored) = stored else {
        return Ok(());
    };
    let mut game: NewGame = serde_json::from_str(&stored)?;
    if game.launch_cmd.trim() == GOW_OLD_PLACEHOLDER {
        game.launch_cmd = GOW_LAUNCH_CMD.into();
        db.execute(
            "UPDATE games SET data=?1 WHERE id=?2",
            params![serde_json::to_string(&game)?, GOW_ID],
        )?;
    }
    Ok(())
}

fn read_game(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(String, String, String, i64, Option<String>)> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

fn decode(
    (id, data, fetched, elapsed_ms, last): (String, String, String, i64, Option<String>),
) -> Result<(Game, GameRecord)> {
    let mut data: NewGame = serde_json::from_str(&data)?;
    let fetched_art = serde_json::from_str(&fetched)?;
    let original_art = data.art.clone();
    data.art = original_art.overlay(&fetched_art);
    data.last_played = last.or(data.last_played);
    Ok((
        Game {
            id,
            data,
            playtime_minutes: (elapsed_ms.max(0) / 60_000) as u64,
        },
        GameRecord {
            original_art,
            fetched_art,
        },
    ))
}

pub fn games(db: &Connection) -> Result<Vec<Game>> {
    let mut stmt = db.prepare(&format!(
        "{SELECT_GAMES} ORDER BY g.data->>'title' COLLATE NOCASE, g.id"
    ))?;
    let rows = stmt.query_map([], read_game)?;
    rows.map(|row| Ok(decode(row?)?.0)).collect()
}

pub fn game(db: &Connection, id: &str) -> Result<(Game, GameRecord)> {
    let row = db
        .query_row(&format!("{SELECT_GAMES} WHERE g.id=?1"), [id], read_game)
        .optional()?
        .ok_or_else(|| DeckError::missing("Game", id))?;
    decode(row)
}

pub fn add(db: &Connection, id: &str, data: NewGame) -> Result<Game> {
    db.execute(
        "INSERT INTO games (id, data) VALUES (?1, ?2)",
        params![id, serde_json::to_string(&data)?],
    )?;
    Ok(game(db, id)?.0)
}

pub fn update(db: &Connection, id: &str, mut data: NewGame, fetched: Art) -> Result<Game> {
    let previous: String = db
        .query_row("SELECT data FROM games WHERE id=?1", [id], |row| row.get(0))
        .optional()?
        .ok_or_else(|| DeckError::missing("Game", id))?;
    data.last_played = serde_json::from_str::<NewGame>(&previous)?.last_played;
    db.execute(
        "UPDATE games SET data=?1, fetched_art=?2 WHERE id=?3",
        params![
            serde_json::to_string(&data)?,
            serde_json::to_string(&fetched)?,
            id
        ],
    )?;
    Ok(game(db, id)?.0)
}

pub fn set_ra_game_id(db: &Connection, id: &str, ra_id: Option<u32>) -> Result<Game> {
    if ra_id == Some(0) {
        return Err(DeckError::new(
            "gameId",
            "Enter a positive RetroAchievements game ID.",
        ));
    }
    if db.execute("UPDATE games SET data=json_set(data,'$.raGameId',?1)
        WHERE id=?2 AND data->>'source'='emulator' AND data->>'platform' IS NOT NULL AND data->>'romPath' IS NOT NULL", params![ra_id,id])? == 0 {
        return Err(DeckError::new("gameId", "Choose an emulated game with a ROM path."));
    }
    Ok(game(db, id)?.0)
}

pub fn set_fetched(db: &Connection, id: &str, title: &str, new_art: Art) -> Result<Game> {
    let (_, record) = game(db, id)?;
    let new_art = new_art.overlay(&record.fetched_art);
    let count = db.execute(
        "UPDATE games SET fetched_art=?1 WHERE id=?2 AND data->>'title'=?3",
        params![serde_json::to_string(&new_art)?, id, title],
    )?;
    if count == 0 {
        return Err(DeckError::new(
            "conflict",
            "The game changed while its artwork was downloading.",
        ));
    }
    Ok(game(db, id)?.0)
}

pub fn remove(db: &mut Connection, id: &str) -> Result<()> {
    let tx = db.transaction()?;
    if tx.execute("DELETE FROM games WHERE id=?1", [id])? == 0 {
        return Err(DeckError::missing("Game", id));
    }
    tx.execute("INSERT OR IGNORE INTO removed_seeds (id) VALUES (?1)", [id])?;
    tx.commit()?;
    Ok(())
}

pub fn import(db: &Connection, items: Vec<ImportGame>) -> Result<()> {
    let mut stmt = db.prepare_cached(
        "INSERT OR IGNORE INTO games (id, data, base_ms)
         SELECT ?1, ?2, ?3 WHERE NOT EXISTS (SELECT 1 FROM removed_seeds WHERE id=?1)",
    )?;
    for item in items {
        stmt.execute(params![
            item.id,
            serde_json::to_string(&item.data)?,
            item.elapsed_ms
        ])?;
    }
    Ok(())
}

/// Every game's stored data as saved, without fetched art merged in.
pub fn raw_games(db: &Connection) -> Result<Vec<(String, NewGame)>> {
    let mut stmt = db.prepare("SELECT id, data FROM games")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    rows.map(|row| {
        let (id, data) = row?;
        Ok((id, serde_json::from_str(&data)?))
    })
    .collect()
}

/// Replaces a game's data as an importer computed it (its launch command, say), keeping the
/// rest of the row.
pub fn replace_data(db: &Connection, id: &str, data: &NewGame) -> Result<()> {
    db.execute(
        "UPDATE games SET data=?1 WHERE id=?2",
        params![serde_json::to_string(data)?, id],
    )?;
    Ok(())
}

pub fn settings(db: &Connection) -> Result<Settings> {
    let stored: Option<String> = db
        .query_row("SELECT data FROM settings WHERE key='main'", [], |row| {
            row.get(0)
        })
        .optional()?;
    stored
        .map(|data| serde_json::from_str(&data).map_err(Into::into))
        .unwrap_or_else(|| Ok(Settings::default()))
}

pub fn save_settings(db: &mut Connection, next: Settings) -> Result<()> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if settings(&tx)?.ra_username != next.ra_username {
        tx.execute("DELETE FROM achievements WHERE source='retro'", [])?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO settings (key,data) VALUES ('main',?1)",
        [serde_json::to_string(&next)?],
    )?;
    tx.commit()?;
    Ok(())
}

/// Reads recorded sessions once for the selected scope. Callers keep the games and sessions
/// in the same SQLite snapshot.
fn histories(db: &Connection, id: Option<&str>) -> Result<HashMap<String, History>> {
    let mut stmt = db.prepare(if id.is_some() {
        "SELECT game_id,started_at,ended_at,elapsed_ms FROM sessions WHERE game_id=?"
    } else {
        "SELECT game_id,started_at,ended_at,elapsed_ms FROM sessions"
    })?;
    let mut rows = stmt.query(rusqlite::params_from_iter(id))?;
    let mut histories = HashMap::<String, History>::new();
    while let Some(row) = rows.next()? {
        let timestamp = |i| -> Result<DateTime<Utc>> {
            row.get::<_, String>(i)?
                .parse()
                .map_err(|_| DeckError::new("session", "Invalid date in a recorded session."))
        };
        histories.entry(row.get(0)?).or_default().add(
            &Local,
            timestamp(1)?,
            timestamp(2)?,
            row.get::<_, i64>(3)?.max(0),
        );
    }
    Ok(histories)
}

pub fn game_stats(db: &mut Connection, id: &str) -> Result<GameStats> {
    let tx = db.transaction()?;
    let (base, last) = tx
        .query_row(
            "SELECT base_ms, data->>'lastPlayed' FROM games WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| DeckError::missing("Game", id))?;
    let history = histories(&tx, Some(id))?.remove(id).unwrap_or_default();
    Ok(history.game_stats(base, Local::now().date_naive(), last))
}

pub fn activity_summary(db: &mut Connection) -> Result<ActivitySummary> {
    let tx = db.transaction()?;
    let today = Local::now().date_naive();
    let histories = histories(&tx, None)?;
    let mut days = BTreeMap::new();
    let mut sessions = 0;
    for history in histories.values() {
        sessions += history.sessions;
        for (&date, &ms) in &history.days {
            *days.entry(date).or_default() += ms;
        }
    }
    let mut stmt = tx.prepare(
        "SELECT id, data->>'title', base_ms FROM games ORDER BY data->>'title' COLLATE NOCASE, id",
    )?;
    let mut ranked: Vec<PlayedGame> = stmt
        .query_map([], |r| {
            let id: String = r.get(0)?;
            let total_ms = r.get::<_, i64>(2)? + histories.get(&id).map_or(0, |h| h.recorded_ms);
            Ok(PlayedGame {
                id,
                title: r.get(1)?,
                total_ms,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    ranked.retain(|g| g.total_ms > 0 || histories.contains_key(&g.id));
    ranked.sort_by_key(|g| std::cmp::Reverse(g.total_ms));
    let total_ms = ranked.iter().map(|g| g.total_ms).sum();
    let games_played = ranked.len();
    ranked.truncate(5);
    Ok(ActivitySummary {
        total_ms,
        sessions,
        games_played,
        current_streak: stats::streak(&days, today),
        daily: stats::daily(&days, today),
        most_played: ranked,
    })
}

fn library_milestones(db: &Connection) -> Result<Vec<Achievement>> {
    let (count, recorded_ms): (i64, i64) = db.query_row(
        "SELECT COUNT(DISTINCT game_id), COALESCE(SUM(elapsed_ms),0) FROM sessions",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut history = History::default();
    history.recorded_ms = recorded_ms;
    Ok(stats::milestones(None, &history, count as usize))
}

fn save_unlocks(db: &Connection, candidates: Vec<Achievement>) -> Result<Vec<Achievement>> {
    let mut earned = Vec::new();
    for a in candidates.into_iter().filter(|a| a.unlocked) {
        if db.execute(
            "INSERT OR IGNORE INTO achievements(game_id,source,id,data) VALUES (?,?,?,?)",
            params![a.game_id, a.source, a.id, serde_json::to_string(&a)?],
        )? == 1
        {
            earned.push(a);
        }
    }
    Ok(earned)
}

pub fn achievements(db: &mut Connection) -> Result<Vec<Achievement>> {
    let tx = db.transaction()?;
    let mut entries = Vec::new();
    let mut earned = std::collections::HashSet::new();
    let mut stmt = tx.prepare("SELECT data FROM achievements ORDER BY rowid")?;
    for row in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let a: Achievement = serde_json::from_str(&row?)?;
        if a.source == "console" {
            earned.insert((a.game_id, a.id));
        } else {
            entries.push(a);
        }
    }
    let mut ids = tx.prepare("SELECT id FROM games")?;
    let history = History::default();
    let mut rules = stats::milestones(None, &history, 0);
    for id in ids.query_map([], |r| r.get::<_, String>(0))? {
        rules.extend(stats::milestones(Some(&id?), &history, 0));
    }
    for mut a in rules {
        a.unlocked = earned.contains(&(a.game_id.clone(), a.id.clone()));
        entries.push(a);
    }
    Ok(entries)
}

pub fn begin_achievement_sync(db: &Connection, automatic: bool) -> Result<bool> {
    // Record attempts, including failures, so restarting offline doesn't hammer the APIs.
    let changed = db.execute(
        "INSERT INTO settings(key,data) VALUES ('achievement-sync',unixepoch())
        ON CONFLICT(key) DO UPDATE SET data=excluded.data
        WHERE NOT ?1 OR CAST(settings.data AS INTEGER) <= unixepoch()-86400",
        [automatic],
    )?;
    Ok(changed > 0)
}

/// A successful provider response replaces one game's set atomically. Keep an older set on
/// network errors. Discard results if the game was edited or the account changed during sync.
pub fn cache_achievements(
    db: &mut Connection,
    id: &str,
    game: &NewGame,
    account: &Settings,
    source: &str,
    entries: Vec<Achievement>,
) -> Result<bool> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let current = settings(&tx)?;
    let data: Option<String> = tx
        .query_row("SELECT data FROM games WHERE id=?", [id], |r| r.get(0))
        .optional()?;
    let Some(data) = data else {
        return Ok(false);
    };
    let current_game: NewGame = serde_json::from_str(&data)?;
    if current_game.source != game.source
        || current_game.ra_game_id != game.ra_game_id
        || current_game.steam_app_id != game.steam_app_id
        || current_game.title != game.title
        || current_game.rom_path != game.rom_path
        || current_game.platform != game.platform
        || (source == "steam" && current.steam_api_key != account.steam_api_key)
        || (source == "retro"
            && (current.ra_username != account.ra_username
                || current.ra_api_key != account.ra_api_key))
    {
        return Ok(false);
    }
    tx.execute(
        "DELETE FROM achievements WHERE game_id=? AND source=?",
        params![id, source],
    )?;
    for entry in entries {
        tx.execute(
            "INSERT INTO achievements(game_id,source,id,data) VALUES (?,?,?,?)",
            params![id, source, entry.id, serde_json::to_string(&entry)?],
        )?;
    }
    tx.commit()?;
    Ok(true)
}

pub fn record_session(
    db: &mut Connection,
    id: &str,
    session_id: &str,
    started_at: DateTime<Utc>,
    elapsed: Duration,
) -> Result<(u64, Vec<Achievement>)> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let before = game(&tx, id)?.0.playtime_minutes;
    let elapsed_ms = elapsed.as_millis().min(i64::MAX as u128) as i64;
    let inserted = tx.execute(
        "INSERT OR IGNORE INTO sessions (id,game_id,started_at,ended_at,elapsed_ms)
         VALUES (?1,?2,?3,?4,?5)",
        params![
            session_id,
            id,
            started_at.to_rfc3339(),
            Utc::now().to_rfc3339(),
            elapsed_ms
        ],
    )?;
    if inserted == 0 {
        return Ok((0, Vec::new()));
    }
    let history = histories(&tx, Some(id))?.remove(id).unwrap_or_default();
    let mut candidates = stats::milestones(Some(id), &history, 0);
    candidates.extend(library_milestones(&tx)?);
    let earned = save_unlocks(&tx, candidates)?;
    let after = game(&tx, id)?.0.playtime_minutes;
    tx.commit()?;
    Ok((after.saturating_sub(before), earned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_and_migrates_gow_direct_launch_command() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("test.db");
        initialize(&path)?;
        let db = connect(&path)?;
        assert_eq!(game(&db, GOW_ID)?.0.data.launch_cmd, GOW_LAUNCH_CMD);

        let mut legacy = game(&db, GOW_ID)?.0.data;
        legacy.launch_cmd = GOW_OLD_PLACEHOLDER.into();
        db.execute(
            "UPDATE games SET data=?1 WHERE id=?2",
            params![serde_json::to_string(&legacy)?, GOW_ID],
        )?;
        drop(db);

        initialize(&path)?;
        let db = connect(&path)?;
        assert_eq!(game(&db, GOW_ID)?.0.data.launch_cmd, GOW_LAUNCH_CMD);

        let mut custom = game(&db, GOW_ID)?.0.data;
        custom.launch_cmd = "/custom/gow3-launch".into();
        db.execute(
            "UPDATE games SET data=?1 WHERE id=?2",
            params![serde_json::to_string(&custom)?, GOW_ID],
        )?;
        drop(db);

        initialize(&path)?;
        let db = connect(&path)?;
        assert_eq!(game(&db, GOW_ID)?.0.data.launch_cmd, "/custom/gow3-launch");
        Ok(())
    }

    fn user_version(db: &Connection) -> i64 {
        db.query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn versions_new_and_unversioned_databases() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("fresh.db");
        initialize(&path)?;
        assert_eq!(user_version(&connect(&path)?), MIGRATIONS.len() as i64);

        // A PlayDeck database: the version-1 tables with data, but user_version 0.
        let path = tmp.path().join("legacy.db");
        let db = connect(&path)?;
        db.execute_batch(MIGRATIONS[0])?;
        db.execute(
            "INSERT INTO games (id, data, base_ms) VALUES ('kept', ?1, 42)",
            [serde_json::to_string(&NewGame {
                title: "Kept".into(),
                source: Source::Custom,
                launch_cmd: "true".into(),
                working_dir: None,
                env: None,
                use_gamescope: false,
                gamescope_args: None,
                art: Art::default(),
                last_played: None,
                ..NewGame::default()
            })?],
        )?;
        drop(db);
        initialize(&path)?;
        let db = connect(&path)?;
        assert_eq!(user_version(&db), MIGRATIONS.len() as i64);
        assert_eq!(game(&db, "kept")?.0.data.title, "Kept");
        Ok(())
    }

    #[test]
    fn applies_only_pending_steps_and_rolls_back_a_failed_one() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        let steps = ["CREATE TABLE a (x INTEGER);", "INSERT INTO a VALUES (1);"];
        let tx = db.transaction()?;
        assert_eq!(run_migrations(&tx, &steps[..1])?, 1);
        tx.commit()?;
        let tx = db.transaction()?;
        assert_eq!(run_migrations(&tx, &steps)?, 2);
        tx.commit()?;
        // Running again changes nothing.
        let tx = db.transaction()?;
        run_migrations(&tx, &steps)?;
        tx.commit()?;
        let rows: i64 = db.query_row("SELECT COUNT(*) FROM a", [], |row| row.get(0))?;
        assert_eq!(rows, 1);

        let broken = [
            steps[0],
            steps[1],
            "INSERT INTO a VALUES (2); INSERT INTO missing VALUES (3);",
        ];
        let tx = db.transaction()?;
        assert!(run_migrations(&tx, &broken).is_err());
        drop(tx);
        assert_eq!(user_version(&db), 2);
        let rows: i64 = db.query_row("SELECT COUNT(*) FROM a", [], |row| row.get(0))?;
        assert_eq!(rows, 1);

        let tx = db.transaction()?;
        let error = run_migrations(&tx, &steps[..1]).unwrap_err();
        assert_eq!(error.code, "databaseNewer");
        Ok(())
    }

    #[test]
    fn migrates_previous_sessions_and_keeps_imported_time_undated() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("previous.db");
        let mut db = connect(&path)?;
        let tx = db.transaction()?;
        run_migrations(&tx, &MIGRATIONS[..1])?;
        let data = NewGame {
            title: "Fixture".into(),
            ..NewGame::default()
        };
        import(
            &tx,
            vec![ImportGame {
                id: "fixture".into(),
                data,
                elapsed_ms: 80 * 3_600_000,
            }],
        )?;
        let end = Utc::now();
        let start = end - chrono::Duration::hours(2);
        tx.execute(
            "INSERT INTO sessions VALUES ('s','fixture',?,?,?)",
            params![start.to_rfc3339(), end.to_rfc3339(), 7_200_000],
        )?;
        tx.commit()?;
        drop(db);
        initialize(&path)?;
        initialize(&path)?;
        let mut db = connect(&path)?;
        assert_eq!(user_version(&db), MIGRATIONS.len() as i64);
        let sets = achievements(&mut db)?;
        let earned: Vec<_> = sets
            .iter()
            .filter(|a| a.unlocked)
            .map(|a| a.id.as_str())
            .collect();
        assert_eq!(earned, ["first", "hour"]);
        let stats = game_stats(&mut db, "fixture")?;
        assert_eq!(stats.total_ms, 82 * 3_600_000);
        assert_eq!(stats.sessions, 1);
        assert_eq!(stats.average_ms, 7_200_000);
        assert_eq!(stats.longest_ms, 7_200_000);
        assert_eq!(
            stats.first_played.as_deref(),
            Some(start.to_rfc3339().as_str())
        );
        assert_eq!(
            stats.last_played.as_deref(),
            Some(end.to_rfc3339().as_str())
        );
        let summary = activity_summary(&mut db)?;
        let chart_minutes: f64 = summary.daily.iter().map(|d| d.minutes).sum();
        assert!((chart_minutes - 120.0).abs() < 1e-9);
        assert_eq!(summary.sessions, 1);
        assert_eq!(summary.games_played, 1);
        assert_eq!(summary.most_played[0].total_ms, stats.total_ms);
        assert_eq!(summary.total_ms, stats.total_ms);
        let (_, repeated) =
            record_session(&mut db, "fixture", "s", start, Duration::from_secs(7200))?;
        assert!(repeated.is_empty());
        Ok(())
    }

    #[test]
    fn keeps_cached_sets_atomic_and_discards_stale_matches() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("cache.db");
        initialize(&path)?;
        let mut db = connect(&path)?;
        let game = NewGame {
            source: Source::Emulator,
            platform: Some("gba".into()),
            rom_path: Some("/roms/fixture".into()),
            ..NewGame::default()
        };
        add(&db, "g", game.clone())?;
        let account = settings(&db)?;
        let entry = Achievement {
            game_id: Some("g".into()),
            source: "retro".into(),
            id: "1".into(),
            title: "Goal".into(),
            description: String::new(),
            rank: "bronze".into(),
            unlocked: true,
            icon: None,
            rarity_pct: None,
        };
        assert!(cache_achievements(
            &mut db,
            "g",
            &game,
            &account,
            "retro",
            vec![entry.clone()]
        )?);
        assert!(cache_achievements(
            &mut db,
            "g",
            &game,
            &account,
            "retro",
            vec![entry.clone(), entry.clone()]
        )
        .is_err());
        drop(db);
        let mut db = connect(&path)?;
        assert_eq!(
            achievements(&mut db)?
                .iter()
                .filter(|a| a.source == "retro")
                .count(),
            1
        );
        assert!(begin_achievement_sync(&db, true)?);
        assert!(!begin_achievement_sync(&db, true)?);
        assert!(begin_achievement_sync(&db, false)?);
        set_ra_game_id(&db, "g", Some(42))?;
        assert!(!cache_achievements(
            &mut db,
            "g",
            &game,
            &account,
            "retro",
            vec![entry]
        )?);
        assert!(!achievements(&mut db)?.iter().any(|a| a.source == "retro"));
        Ok(())
    }

    #[test]
    fn records_fractional_minutes_and_makes_retries_idempotent() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("test.db");
        initialize(&path)?;
        let mut db = connect(&path)?;
        let start = Utc::now();
        assert_eq!(
            record_session(&mut db, GOW_ID, "first", start, Duration::from_secs(35))?.0,
            0
        );
        assert_eq!(
            record_session(&mut db, GOW_ID, "second", start, Duration::from_secs(30))?.0,
            1
        );
        assert_eq!(
            record_session(&mut db, GOW_ID, "second", start, Duration::from_secs(30))?.0,
            0
        );
        let game = game(&db, GOW_ID)?.0;
        assert_eq!(game.playtime_minutes, 1);
        assert!(game.data.last_played.is_some());
        Ok(())
    }
}
