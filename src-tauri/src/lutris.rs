use crate::{
    model::{Art, DeckError, NewGame, Result, Source},
    storage::{self, ImportGame},
};
use chrono::{Local, NaiveDateTime, TimeZone, Utc};
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::process::Command;

#[derive(Debug, Deserialize)]
struct ListedGame {
    id: u64,
    #[serde(alias = "title")]
    name: String,
    directory: Option<String>,
    #[serde(rename = "playtimeSeconds")]
    playtime_seconds: Option<f64>,
    lastplayed: Option<String>,
    installed: Option<bool>,
}

pub async fn list(data_home: &Path) -> Result<Vec<ImportGame>> {
    let candidates = [
        data_home.join("lutris/pga.db"),
        crate::home()?.join(".var/app/net.lutris.Lutris/data/lutris/pga.db"),
    ];
    for (index, path) in candidates.into_iter().enumerate() {
        if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
            continue;
        }
        match storage::blocking(move || read_db(path, index == 1)).await {
            Ok(items) => return Ok(items),
            Err(error) => eprintln!("Console+: reading Lutris database: {error}"),
        }
    }
    let mut command = Command::new("lutris");
    command.args(["-l", "-j", "--installed"]).kill_on_drop(true);
    let output = match tokio::time::timeout(Duration::from_secs(3), command.output()).await {
        Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Ok(output) => output?,
        Err(_) => {
            return Err(DeckError::new(
                "lutris",
                "Lutris did not list its games in time.",
            ))
        }
    };
    if !output.status.success() {
        return Err(DeckError::new(
            "lutris",
            "Lutris could not list its installed games.",
        ));
    }
    parse(&output.stdout)
}

fn read_db(path: PathBuf, flatpak: bool) -> Result<Vec<ImportGame>> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut query = db
        .prepare("SELECT id, name, directory, playtime, lastplayed FROM games WHERE installed=1")?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, Option<f64>>(3)?,
            row.get::<_, Option<i64>>(4)?,
        ))
    })?;
    let mut games = Vec::new();
    for row in rows {
        let (id, name, directory, hours, last) = row?;
        let Ok(id) = u64::try_from(id) else {
            continue;
        };
        let last = last
            .filter(|last| *last > 0)
            .and_then(|value| chrono::DateTime::<Utc>::from_timestamp(value, 0))
            .map(|date| date.to_rfc3339());
        if let Some(game) = create(
            id,
            name.unwrap_or_default(),
            directory,
            hours.unwrap_or(0.0) * 3600.0,
            last,
            flatpak,
        ) {
            games.push(game);
        }
    }
    Ok(games)
}

fn parse(json: &[u8]) -> Result<Vec<ImportGame>> {
    let games: Vec<ListedGame> = serde_json::from_slice(json)?;
    Ok(games
        .into_iter()
        .filter(|entry| entry.installed != Some(false))
        .filter_map(|entry| {
            let last = entry.lastplayed.as_deref().and_then(|date| {
                chrono::DateTime::parse_from_rfc3339(date)
                    .map(|date| date.to_rfc3339())
                    .ok()
                    .or_else(|| {
                        NaiveDateTime::parse_from_str(date, "%Y-%m-%d %H:%M:%S%.f")
                            .ok()
                            .and_then(|date| Local.from_local_datetime(&date).earliest())
                            .map(|date| date.to_rfc3339())
                    })
            });
            create(
                entry.id,
                entry.name,
                entry.directory,
                entry.playtime_seconds.unwrap_or(0.0),
                last,
                false,
            )
        })
        .collect())
}

fn create(
    id: u64,
    title: String,
    directory: Option<String>,
    seconds: f64,
    last_played: Option<String>,
    flatpak: bool,
) -> Option<ImportGame> {
    if id == 0 || title.trim().is_empty() {
        return None;
    }
    let prefix = if flatpak {
        "flatpak run net.lutris.Lutris"
    } else {
        "lutris"
    };
    Some(ImportGame {
        id: if flatpak {
            format!("lutris-flatpak-{id}")
        } else {
            format!("lutris-{id}")
        },
        data: NewGame {
            title,
            source: Source::Lutris,
            launch_cmd: format!("{prefix} lutris:rungameid/{id}"),
            working_dir: directory.filter(|dir| !dir.trim().is_empty() && !flatpak),
            env: None,
            use_gamescope: false,
            gamescope_args: None,
            art: Art::default(),
            last_played,
            ..NewGame::default()
        },
        elapsed_ms: (seconds.max(0.0) * 1000.0).min(i64::MAX as f64) as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_installed_games_and_uses_numeric_ids() -> Result<()> {
        let games = parse(br#"[
            {"id":37,"name":"RDR2","directory":"/games/Red Dead","playtimeSeconds":92.5,"lastplayed":"2026-04-03 12:00:00"},
            {"id":38,"name":"Not installed","installed":false},
            {"id":39,"name":"Native game","directory":null}
        ]"#)?;
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].id, "lutris-37");
        assert_eq!(games[0].data.launch_cmd, "lutris lutris:rungameid/37");
        assert_eq!(
            games[0].data.working_dir.as_deref(),
            Some("/games/Red Dead")
        );
        assert!(games[0].data.last_played.is_some());
        assert_eq!(games[0].elapsed_ms, 92_500);
        assert_eq!(games[1].data.working_dir, None);
        assert!(parse(b"failed to list").is_err());
        Ok(())
    }
}
