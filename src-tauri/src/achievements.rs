//! Fetches one provider's complete set before replacing its cached copy.
use crate::{
    model::{Achievement, DeckError, NewGame, Result, Settings, Source},
    steam, storage, AppState,
};
use md5::{Digest, Md5};
use reqwest::{Client, RequestBuilder};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    time::Duration,
};
use tauri::State;

fn invalid() -> DeckError {
    DeckError::new(
        "achievementResponse",
        "The achievement service returned an incomplete response.",
    )
}

async fn json(request: RequestBuilder, service: &str) -> Result<Value> {
    // reqwest errors may include the complete request URL, including an API key.
    let response = request.send().await.map_err(|_| {
        DeckError::new(
            "offline",
            format!("Could not reach {service}. Check your connection."),
        )
    })?;
    let status = response.status();
    if !status.is_success() {
        let code = if status.as_u16() == 429 || status.is_server_error() {
            "unavailable"
        } else {
            "request"
        };
        return Err(DeckError::new(
            code,
            format!(
                "{service} returned HTTP {}. Check the account settings or try again later.",
                status.as_u16()
            ),
        ));
    }
    response.json().await.map_err(|_| invalid())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SteamDefinition {
    name: String,
    display_name: String,
    #[serde(default)]
    description: String,
    icon: Option<String>,
    icongray: Option<String>,
}
fn steam_definitions(schema: &Value) -> Result<Vec<SteamDefinition>> {
    let game = schema
        .get("game")
        .filter(|g| g.get("gameName").is_some() || g.get("availableGameStats").is_some())
        .ok_or_else(invalid)?;
    match game.pointer("/availableGameStats/achievements") {
        Some(entries) => serde_json::from_value(entries.clone()).map_err(|_| invalid()),
        None => Ok(Vec::new()),
    }
}

fn icon_url(raw: String) -> Option<String> {
    let mut url = url::Url::parse(&raw).ok()?;
    match url.scheme() {
        "https" => (),
        "http" => url.set_scheme("https").ok()?,
        _ => return None,
    }
    Some(url.into())
}

fn steam_entries(
    game_id: &str,
    definitions: Vec<SteamDefinition>,
    player: &Value,
    global: &Value,
) -> Result<Vec<Achievement>> {
    let stats = player.get("playerstats").ok_or_else(invalid)?;
    if stats["success"] != true {
        return Err(DeckError::new("steamStats", "Steam could not read player achievements. Check the API key and Steam game-details privacy setting."));
    }
    let mut progress = HashMap::new();
    for a in stats["achievements"].as_array().ok_or_else(invalid)? {
        progress.insert(
            a["apiname"].as_str().ok_or_else(invalid)?,
            a["achieved"].as_u64().ok_or_else(invalid)? != 0,
        );
    }
    let mut rarity = HashMap::new();
    for a in global
        .pointer("/achievementpercentages/achievements")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?
    {
        let p = &a["percent"];
        if let Some(p) = p
            .as_f64()
            .or_else(|| p.as_str()?.parse().ok())
            .filter(|p| (0.0..=100.0).contains(p))
        {
            rarity.insert(a["name"].as_str().ok_or_else(invalid)?, p);
        }
    }
    Ok(definitions
        .into_iter()
        .map(|d| {
            let unlocked = progress.get(d.name.as_str()).copied().unwrap_or(false);
            Achievement {
                game_id: Some(game_id.into()),
                source: "steam".into(),
                rarity_pct: rarity.get(d.name.as_str()).copied(),
                id: d.name,
                title: d.display_name,
                description: d.description,
                unlocked,
                rank: "bronze".into(),
                icon: (if unlocked { d.icon } else { d.icongray }).and_then(icon_url),
            }
        })
        .collect())
}

async fn steam_game(
    client: &Client,
    id: &str,
    app: u32,
    user: &str,
    key: &str,
) -> Result<Vec<Achievement>> {
    let endpoint = |method: &str, version: u8| {
        client.get(format!(
            "https://api.steampowered.com/ISteamUserStats/{method}/v{version}/"
        ))
    };
    let app = app.to_string();
    let schema = json(
        endpoint("GetSchemaForGame", 2).query(&[("key", key), ("appid", &app), ("l", "english")]),
        "Steam",
    )
    .await?;
    let definitions = steam_definitions(&schema)?;
    if definitions.is_empty() {
        return Ok(Vec::new());
    }
    let player = json(
        endpoint("GetPlayerAchievements", 1).query(&[
            ("key", key),
            ("appid", &app),
            ("steamid", user),
        ]),
        "Steam",
    )
    .await?;
    let global = json(
        endpoint("GetGlobalAchievementPercentagesForApp", 2).query(&[("gameid", &app)]),
        "Steam",
    )
    .await?;
    steam_entries(id, definitions, &player, &global)
}

fn console_ids(platform: &str) -> &'static [u32] {
    match platform {
        "megadrive" => &[1],
        "n64" => &[2],
        "snes" => &[3],
        "gb" => &[4],
        "gba" => &[5],
        "gbc" => &[6],
        "nes" => &[7],
        "psx" => &[12],
        "nds" => &[18],
        "ps2" => &[21],
        "gamecube" => &[16],
        "psp" => &[41],
        "wii" => &[19],
        "gcwii" => &[16, 19],
        "wiiu" => &[20],
        "3ds" => &[62],
        "ps3" => &[82],
        _ => &[],
    }
}

/// Hash supported uncompressed cartridges in chunks. A missing file or container can still
/// be matched against the catalog by title.
fn rom_hash(platform: &str, path: &Path) -> Option<String> {
    if !matches!(
        platform,
        "gb" | "gbc" | "gba" | "megadrive" | "snes" | "nes"
    ) {
        return None;
    }
    let meta = path.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let skip = match platform {
        "snes" if meta.len() % 1024 == 512 => 512,
        "nes" => {
            let mut magic = [0; 4];
            file.read_exact(&mut magic).ok()?;
            if &magic == b"NES\x1a" {
                16
            } else {
                0
            }
        }
        _ => 0,
    };
    file.seek(SeekFrom::Start(skip)).ok()?;
    let mut hash = Md5::new();
    let mut buffer = [0; 32 * 1024];
    loop {
        let n = file.read(&mut buffer).ok()?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Some(hex::encode(hash.finalize()))
}

#[derive(Deserialize)]
struct CatalogGame {
    #[serde(rename = "ID")]
    id: u32,
    #[serde(rename = "Title")]
    title: String,
    #[serde(rename = "Hashes")]
    hashes: Vec<String>,
}

fn match_game(list: &[CatalogGame], title: &str, hash: Option<&str>) -> Option<u32> {
    if let Some(hash) = hash {
        if let Some(game) = list
            .iter()
            .find(|g| g.hashes.iter().any(|h| h.eq_ignore_ascii_case(hash)))
        {
            return Some(game.id);
        }
    }
    // Never guess between two editions with the same title.
    let mut matches = list
        .iter()
        .filter(|g| g.title.trim().eq_ignore_ascii_case(title.trim()));
    let first = matches.next()?;
    matches.next().is_none().then_some(first.id)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RetroEntry {
    title: String,
    description: String,
    badge_name: Option<String>,
    date_earned: Option<String>,
    date_earned_hardcore: Option<String>,
}

fn retro_entries(id: &str, value: &Value) -> Result<Vec<Achievement>> {
    let raw = value.get("Achievements").ok_or_else(invalid)?;
    if raw.as_array().is_some_and(Vec::is_empty) {
        return Ok(vec![]);
    }
    let set: BTreeMap<String, RetroEntry> =
        serde_json::from_value(raw.clone()).map_err(|_| invalid())?;
    Ok(set
        .into_iter()
        .map(|(key, a)| {
            let unlocked = a
                .date_earned
                .or(a.date_earned_hardcore)
                .is_some_and(|d| !d.is_empty());
            let suffix = if unlocked { "" } else { "_lock" };
            Achievement {
                game_id: Some(id.into()),
                source: "retro".into(),
                id: key,
                title: a.title,
                description: a.description,
                icon: a
                    .badge_name
                    .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
                    .map(|n| format!("https://media.retroachievements.org/Badge/{n}{suffix}.png")),
                unlocked,
                rank: "bronze".into(),
                rarity_pct: None,
            }
        })
        .collect())
}

struct RetroCatalog(HashMap<u32, Vec<CatalogGame>>);

impl RetroCatalog {
    async fn resolve(&mut self, client: &Client, game: &NewGame, key: &str) -> Result<Option<u32>> {
        if let Some(id) = game.ra_game_id {
            return Ok(Some(id));
        }
        let platform = game.platform.clone().unwrap_or_default();
        let consoles = console_ids(&platform);
        let path = game.rom_path.clone().unwrap_or_default();
        let hash = storage::blocking(move || Ok(rom_hash(&platform, Path::new(&path)))).await?;
        let mut found = None;
        for &console in consoles {
            let list = match self.0.entry(console) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let v = json(
                        client
                            .get("https://retroachievements.org/API/API_GetGameList.php")
                            .query(&[
                                ("y", key),
                                ("i", &console.to_string()),
                                ("h", "1"),
                                ("f", "1"),
                            ]),
                        "RetroAchievements",
                    )
                    .await?;
                    entry.insert(serde_json::from_value(v).map_err(|_| invalid())?)
                }
            };
            if let Some(id) = match_game(list, &game.title, hash.as_deref()) {
                if found.is_some() {
                    return Ok(None);
                }
                found = Some(id);
            }
        }
        Ok(found)
    }
}

async fn retro_game(
    client: &Client,
    id: &str,
    ra_id: u32,
    user: &str,
    key: &str,
) -> Result<Vec<Achievement>> {
    let request = client
        .get("https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php")
        .query(&[("y", key), ("u", user), ("g", &ra_id.to_string())]);
    retro_entries(id, &json(request, "RetroAchievements").await?)
}

fn nonempty(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

#[tauri::command]
pub async fn sync_achievements(state: State<'_, AppState>, automatic: bool) -> Result<String> {
    // A manual sync queued during another one sees the latest settings after taking the lock.
    let _sync = state.achievement_sync.lock().await;
    let (settings, games) = state
        .store
        .run(|db| Ok((storage::settings(db)?, storage::raw_games(db)?)))
        .await?;
    let steam_key = nonempty(&settings.steam_api_key);
    let retro = nonempty(&settings.ra_api_key).zip(nonempty(&settings.ra_username));
    if steam_key.is_none() && retro.is_none() {
        return Ok(if automatic {
            ""
        } else {
            "Enter a Steam API key or a RetroAchievements username and key to sync."
        }
        .into());
    }
    if !state
        .store
        .run(move |db| storage::begin_achievement_sync(db, automatic))
        .await?
    {
        return Ok(String::new());
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| DeckError::new("network", "Could not start achievement sync."))?;
    let user = if steam_key.is_some() {
        storage::blocking(|| Ok(steam::recent_account(&crate::home()?))).await?
    } else {
        None
    };
    let mut catalog = RetroCatalog(HashMap::new());
    let mut synced = 0;
    let mut unmatched = 0;
    let mut issues = Vec::new();
    let mut unavailable = Vec::new();
    for (id, game) in games {
        let (source, result) = match (game.source, game.steam_app_id, steam_key, retro) {
            (Source::Steam, Some(app), Some(key), _) if !unavailable.contains(&"steam") => {
                let Some(user) = user.as_deref() else {
                    issues.push("Sign in to Steam on this computer, then sync again.".to_string());
                    unavailable.push("steam");
                    continue;
                };
                ("steam", steam_game(&client, &id, app, user, key).await)
            }
            (Source::Emulator, _, _, Some((key, user)))
                if game.platform.is_some()
                    && game.rom_path.is_some()
                    && !unavailable.contains(&"retro") =>
            {
                let result = match catalog.resolve(&client, &game, key).await {
                    Ok(Some(ra_id)) => retro_game(&client, &id, ra_id, user, key).await,
                    Ok(None) => {
                        unmatched += 1;
                        continue;
                    }
                    Err(e) => Err(e),
                };
                ("retro", result)
            }
            _ => continue,
        };
        match result {
            Ok(set) => {
                let account: Settings = settings.clone();
                let saved = state
                    .store
                    .run(move |db| {
                        storage::cache_achievements(db, &id, &game, &account, source, set)
                    })
                    .await?;
                if saved {
                    synced += 1;
                }
            }
            Err(error) => {
                if matches!(error.code, "offline" | "unavailable") {
                    unavailable.push(source);
                }
                let issue = format!("{}: {}", game.title, error.message);
                if issues.len() < 3 {
                    issues.push(issue);
                }
            }
        }
    }
    let mut status = format!("Achievement sets synced: {synced}.");
    if unmatched > 0 {
        status.push_str(&format!(
            " Unmatched ROMs: {unmatched}. A manual game ID can link them."
        ));
    }
    if !issues.is_empty() {
        status.push(' ');
        status.push_str(&issues.join(" "));
        return Err(DeckError::new("achievementSync", status));
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn joins_steam_responses_by_api_name() {
        let schema = json!({"game":{"availableGameStats":{"achievements":[
            {"name":"first","displayName":"First","description":"Begin","icon":"https://example.invalid/1"},
            {"name":"second","displayName":"Second","icongray":"http://example.invalid/2"}]}}});
        let player = json!({"playerstats":{"success":true,"achievements":[{"apiname":"second","achieved":0},{"apiname":"first","achieved":1}]}});
        let global = json!({"achievementpercentages":{"achievements":[{"name":"second","percent":"3.2"},{"name":"first","percent":0}]}});
        let rows =
            steam_entries("g", steam_definitions(&schema).unwrap(), &player, &global).unwrap();
        assert!(rows[0].unlocked && !rows[1].unlocked);
        assert_eq!(rows[0].rarity_pct, Some(0.0));
        assert_eq!(rows[1].rarity_pct, Some(3.2));
        assert_eq!(rows[1].icon.as_deref(), Some("https://example.invalid/2"));
        assert!(steam_entries(
            "g",
            vec![],
            &json!({"playerstats":{"success":false}}),
            &global
        )
        .is_err());
    }

    #[test]
    fn matches_retro_catalog_and_reads_progress() {
        let list = serde_json::from_value::<Vec<CatalogGame>>(json!([
            {"ID":12,"Title":"Game","Hashes":["ABCD"]},{"ID":14,"Title":"Other","Hashes":[]}
        ]))
        .unwrap();
        assert_eq!(match_game(&list, "Other", Some("abcd")), Some(12));
        assert_eq!(match_game(&list, "other", None), Some(14));
        let progress = json!({"Achievements":{"10":{"Title":"One","Description":"Begin","DateEarned":"2025-01-01 00:00:00","BadgeName":"10"},
            "11":{"Title":"Two","Description":"Finish","BadgeName":"11"}}});
        let set = retro_entries("g", &progress).unwrap();
        assert!(set[0].unlocked && !set[1].unlocked);
        assert!(set[1].icon.as_ref().unwrap().ends_with("11_lock.png"));
        assert!(retro_entries("g", &json!({"Error":"Unknown user"})).is_err());
    }

    #[test]
    fn hashes_raw_cartridges_and_strips_only_matching_headers() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("rom");
        let data = vec![42; 1024];
        let digest = hex::encode(Md5::digest(&data));
        std::fs::write(&path, &data).unwrap();
        for platform in ["gb", "gbc", "gba", "megadrive", "snes", "nes"] {
            assert_eq!(rom_hash(platform, &path).as_ref(), Some(&digest));
        }
        for (platform, mut header) in [("snes", vec![0; 512]), ("nes", vec![0; 16])] {
            if platform == "nes" {
                header[..4].copy_from_slice(b"NES\x1a");
            }
            header.extend(&data);
            std::fs::write(&path, header).unwrap();
            assert_eq!(rom_hash(platform, &path).as_ref(), Some(&digest));
        }
        assert!(rom_hash("ps2", &path).is_none());
    }
}
