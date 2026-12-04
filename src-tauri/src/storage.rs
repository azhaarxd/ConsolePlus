use crate::model::{Art, DeckError, Game, NewGame, Result, Settings, Source};
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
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
    migrate(&tx)?;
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

pub fn save_settings(db: &Connection, settings: Settings) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO settings (key,data) VALUES ('main',?1)",
        [serde_json::to_string(&settings)?],
    )?;
    Ok(())
}

pub fn record_session(
    db: &mut Connection,
    id: &str,
    session_id: &str,
    started_at: DateTime<Utc>,
    elapsed: Duration,
) -> Result<u64> {
    let tx = db.transaction()?;
    let before = game(&tx, id)?.0.playtime_minutes;
    let elapsed_ms = elapsed.as_millis().min(i64::MAX as u128) as i64;
    tx.execute(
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
    let after = game(&tx, id)?.0.playtime_minutes;
    tx.commit()?;
    Ok(after.saturating_sub(before))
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
    fn records_fractional_minutes_and_makes_retries_idempotent() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("test.db");
        initialize(&path)?;
        let mut db = connect(&path)?;
        let start = Utc::now();
        assert_eq!(
            record_session(&mut db, GOW_ID, "first", start, Duration::from_secs(35))?,
            0
        );
        assert_eq!(
            record_session(&mut db, GOW_ID, "second", start, Duration::from_secs(30))?,
            1
        );
        assert_eq!(
            record_session(&mut db, GOW_ID, "second", start, Duration::from_secs(30))?,
            0
        );
        let game = game(&db, GOW_ID)?.0;
        assert_eq!(game.playtime_minutes, 1);
        assert!(game.data.last_played.is_some());
        Ok(())
    }
}
