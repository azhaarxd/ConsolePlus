//! Installed Steam games, read from Steam's own files: every library in libraryfolders.vdf,
//! each app's appmanifest, and play time from each account's localconfig.vdf. Runtimes,
//! Proton and other tools are left out.
//!
//! Games start through the Steam client (`steam://rungameid/<id>`), which keeps running on its
//! own, so a launch follows the game's window class, `steam_app_<id>`.

use crate::{
    model::{Art, NewGame, Source},
    storage::ImportGame,
};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

/// A parsed VDF (KeyValues text) node.
#[derive(Debug, PartialEq)]
pub enum Vdf {
    Value(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// A child by key, case-insensitively as Steam treats them.
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(entries) => entries
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(key))
                .map(|(_, value)| value),
            Vdf::Value(_) => None,
        }
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Vdf::Value(text) => Some(text),
            Vdf::Map(_) => None,
        }
    }

    pub fn path(&self, keys: &[&str]) -> Option<&Vdf> {
        keys.iter().try_fold(self, |node, key| node.get(key))
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Map(entries) => entries,
            Vdf::Value(_) => &[],
        }
    }
}

/// Parses KeyValues text: quoted or bare tokens, `{ }` blocks, `//` comments.
pub fn parse_vdf(text: &str) -> Option<Vdf> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            c if c.is_whitespace() => {
                chars.next();
            }
            '{' | '}' => {
                tokens.push(c.to_string());
                chars.next();
            }
            '/' => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                } else {
                    tokens.push("/".into());
                }
            }
            '"' => {
                chars.next();
                let mut token = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => token.push('\n'),
                            Some('t') => token.push('\t'),
                            Some(other) => token.push(other),
                            None => break,
                        },
                        other => token.push(other),
                    }
                }
                // Quoted tokens are marked so a quoted "{" isn't a block.
                tokens.push(format!("\u{0}{token}"));
            }
            _ => {
                let mut token = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || c == '{' || c == '}' || c == '"' {
                        break;
                    }
                    token.push(c);
                    chars.next();
                }
                tokens.push(format!("\u{0}{token}"));
            }
        }
    }
    let mut position = 0;
    let root = parse_block(&tokens, &mut position, true)?;
    Some(root)
}

fn parse_block(tokens: &[String], position: &mut usize, top: bool) -> Option<Vdf> {
    let mut entries = Vec::new();
    loop {
        let Some(token) = tokens.get(*position) else {
            return top.then_some(Vdf::Map(entries));
        };
        if token == "}" {
            *position += 1;
            return (!top).then_some(Vdf::Map(entries));
        }
        let key = token.strip_prefix('\u{0}')?.to_owned();
        *position += 1;
        let value = tokens.get(*position)?;
        *position += 1;
        let value = if value == "{" {
            parse_block(tokens, position, false)?
        } else {
            Vdf::Value(value.strip_prefix('\u{0}')?.to_owned())
        };
        entries.push((key, value));
    }
}

/// Where a Steam installation keeps its data, and how to start it.
#[derive(Clone, Debug)]
pub struct Install {
    pub root: PathBuf,
    pub flatpak: bool,
}

/// Steam installations: native (~/.local/share/Steam, also linked as ~/.steam/steam), then
/// the Flatpak.
pub fn installs(home: &Path) -> Vec<Install> {
    let mut found: Vec<Install> = Vec::new();
    let candidates = [
        (home.join(".local/share/Steam"), false),
        (home.join(".steam/steam"), false),
        (home.join(".steam/root"), false),
        (
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
            true,
        ),
        (
            home.join(".var/app/com.valvesoftware.Steam/data/Steam"),
            true,
        ),
    ];
    for (path, flatpak) in candidates {
        let Ok(real) = path.canonicalize() else {
            continue;
        };
        if real.join("steamapps").is_dir() && !found.iter().any(|install| install.root == real) {
            found.push(Install {
                root: real,
                flatpak,
            });
        }
    }
    found
}

fn recent_user(text: &str) -> Option<String> {
    parse_vdf(text)?
        .get("users")?
        .entries()
        .iter()
        .find_map(|(id, entry)| {
            (entry.text("MostRecent") == Some("1")
                && id.len() == 17
                && id.bytes().all(|b| b.is_ascii_digit()))
            .then(|| id.clone())
        })
}

pub fn recent_account(home: &Path) -> Option<String> {
    installs(home).into_iter().find_map(|install| {
        recent_user(&std::fs::read_to_string(install.root.join("config/loginusers.vdf")).ok()?)
    })
}

/// Library folders, from libraryfolders.vdf (the install's own library is always one).
fn libraries(install: &Install) -> Vec<PathBuf> {
    let mut list = vec![install.root.clone()];
    let file = install.root.join("steamapps/libraryfolders.vdf");
    if let Some(vdf) = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| parse_vdf(&text))
    {
        let root = vdf.get("libraryfolders").unwrap_or(&vdf);
        for (_, folder) in root.entries() {
            // Old files list bare paths; new ones a block with "path".
            let path = match folder {
                Vdf::Value(path) => Some(path.as_str()),
                Vdf::Map(_) => folder.text("path"),
            };
            if let Some(path) = path.map(PathBuf::from).filter(|path| path.is_absolute()) {
                let path = path.canonicalize().unwrap_or(path);
                if !list.contains(&path) {
                    list.push(path);
                }
            }
        }
    }
    list
}

/// Tools that appear as apps: Proton, the runtimes, redistributables.
fn is_tool(app_id: u32, name: &str) -> bool {
    const TOOL_IDS: [u32; 3] = [228980, 1391110, 1826330];
    let lower = name.to_ascii_lowercase();
    TOOL_IDS.contains(&app_id)
        || lower.starts_with("proton")
        || lower.starts_with("steam linux runtime")
        || lower.starts_with("steamworks common")
        || lower.starts_with("steamvr")
        || lower.contains("dedicated server")
}

#[derive(Debug, PartialEq)]
pub struct Manifest {
    pub app_id: u32,
    pub name: String,
}

/// An installed game from an appmanifest's text.
pub fn read_manifest(text: &str) -> Option<Manifest> {
    let vdf = parse_vdf(text)?;
    let state = vdf.get("AppState")?;
    let app_id = state.text("appid")?.parse().ok()?;
    let name = state.text("name")?.trim().to_owned();
    // StateFlags bit 4: fully installed.
    let flags: u32 = state.text("StateFlags")?.parse().ok()?;
    (flags & 4 != 0 && !name.is_empty() && !is_tool(app_id, &name))
        .then_some(Manifest { app_id, name })
}

/// Minutes played per app, the most any account on this computer has.
fn playtimes(install: &Install) -> HashMap<u32, u64> {
    let mut minutes = HashMap::new();
    let Ok(users) = std::fs::read_dir(install.root.join("userdata")) else {
        return minutes;
    };
    for user in users.flatten() {
        let Some(vdf) = std::fs::read_to_string(user.path().join("config/localconfig.vdf"))
            .ok()
            .and_then(|text| parse_vdf(&text))
        else {
            continue;
        };
        let Some(apps) = vdf.path(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"])
        else {
            continue;
        };
        for (id, app) in apps.entries() {
            let (Ok(id), Some(played)) = (
                id.parse::<u32>(),
                app.text("Playtime")
                    .and_then(|value| value.parse::<u64>().ok()),
            ) else {
                continue;
            };
            let entry = minutes.entry(id).or_insert(0);
            *entry = (*entry).max(played);
        }
    }
    minutes
}

pub fn launch_command(install: &Install, app_id: u32) -> String {
    if install.flatpak {
        format!("flatpak run com.valvesoftware.Steam -silent steam://rungameid/{app_id}")
    } else {
        format!("steam -silent steam://rungameid/{app_id}")
    }
}

/// Every installed Steam game, as stable library entries (`steam-<id>`).
pub fn list(home: &Path) -> Vec<ImportGame> {
    let mut games: BTreeMap<u32, ImportGame> = BTreeMap::new();
    for install in installs(home) {
        let played = playtimes(&install);
        for library in libraries(&install) {
            let Ok(entries) = std::fs::read_dir(library.join("steamapps")) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                    continue;
                }
                let Some(manifest) = std::fs::read_to_string(entry.path())
                    .ok()
                    .and_then(|text| read_manifest(&text))
                else {
                    continue;
                };
                games.entry(manifest.app_id).or_insert_with(|| ImportGame {
                    id: format!("steam-{}", manifest.app_id),
                    data: NewGame {
                        title: manifest.name,
                        source: Source::Steam,
                        launch_cmd: launch_command(&install, manifest.app_id),
                        working_dir: None,
                        env: None,
                        use_gamescope: false,
                        gamescope_args: None,
                        art: Art::default(),
                        last_played: None,
                        steam_app_id: Some(manifest.app_id),
                        ..NewGame::default()
                    },
                    elapsed_ms: played.get(&manifest.app_id).copied().unwrap_or(0) as i64 * 60_000,
                });
            }
        }
    }
    games.into_values().collect()
}

fn process_running(name: &str) -> bool {
    std::fs::read_dir("/proc").is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            std::fs::read_to_string(entry.path().join("comm")).is_ok_and(|comm| comm.trim() == name)
        })
    })
}

/// A Steam client already runs (games then hand off to it).
pub fn client_running() -> bool {
    process_running("steam")
}

/// Waits until a starting Steam client shows its interface (its web helper runs), at most
/// `limit`.
pub async fn wait_for_client(limit: std::time::Duration) {
    let started = std::time::Instant::now();
    while started.elapsed() < limit {
        if tokio::task::spawn_blocking(|| process_running("steamwebhelper"))
            .await
            .unwrap_or(false)
        {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_only_the_most_recent_login() {
        let users = r#""users" { "76561190000000000" { "MostRecent" "0" } "76561190000000001" { "mostrecent" "1" } }"#;
        assert_eq!(recent_user(users).as_deref(), Some("76561190000000001"));
        assert!(recent_user(&users.replace(r#""1""#, r#""0""#)).is_none());
    }

    #[test]
    fn parses_vdf() {
        let text = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"/home/u/.local/share/Steam"
		"apps" { "620" "123" }
	}
	// a comment
	"1" { "path" "/mnt/games/Steam\\Library" }
}
"#;
        let vdf = parse_vdf(text).unwrap();
        let folders = vdf.get("libraryfolders").unwrap();
        assert_eq!(folders.entries().len(), 2);
        assert_eq!(
            folders.path(&["0", "apps"]).unwrap().text("620"),
            Some("123")
        );
        assert_eq!(
            folders.get("1").unwrap().text("PATH"),
            Some("/mnt/games/Steam\\Library")
        );
        assert!(parse_vdf("\"a\" {").is_none());
        assert!(parse_vdf("\"a\" }").is_none());
    }

    #[test]
    fn reads_manifests_and_skips_tools() {
        let game = "\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"name\"\t\t\"Portal 2\"\n\t\"StateFlags\"\t\t\"4\"\n}\n";
        assert_eq!(
            read_manifest(game),
            Some(Manifest {
                app_id: 620,
                name: "Portal 2".into()
            })
        );
        let updating = game.replace("\"4\"", "\"1030\"");
        assert!(read_manifest(&updating).is_some());
        let downloading = game.replace("\"4\"", "\"1024\"");
        assert!(read_manifest(&downloading).is_none());
        for (id, name) in [
            (1493710, "Proton Experimental"),
            (4183110, "Steam Linux Runtime 4.0"),
            (228980, "Steamworks Common Redistributables"),
        ] {
            let tool = game
                .replace("620", &id.to_string())
                .replace("Portal 2", name);
            assert!(read_manifest(&tool).is_none(), "{name}");
        }
    }

    #[test]
    fn lists_games_from_a_steam_folder() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join(".local/share/Steam");
        let other = home.path().join("library2");
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::create_dir_all(other.join("steamapps")).unwrap();
        std::fs::create_dir_all(root.join("userdata/42/config")).unwrap();
        std::fs::write(
            root.join("steamapps/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} }}",
                root.display(),
                other.display()
            ),
        )
        .unwrap();
        let manifest = |id: u32, name: &str| {
            format!(
                "\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"{name}\" \"StateFlags\" \"4\" }}"
            )
        };
        std::fs::write(
            root.join("steamapps/appmanifest_620.acf"),
            manifest(620, "Portal 2"),
        )
        .unwrap();
        std::fs::write(
            root.join("steamapps/appmanifest_1493710.acf"),
            manifest(1493710, "Proton Experimental"),
        )
        .unwrap();
        std::fs::write(
            other.join("steamapps/appmanifest_70.acf"),
            manifest(70, "Half-Life"),
        )
        .unwrap();
        std::fs::write(
            root.join("userdata/42/config/localconfig.vdf"),
            "\"UserLocalConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"apps\" { \"620\" { \"Playtime\" \"95\" } } } } } }",
        )
        .unwrap();
        let games = list(home.path());
        let summary: Vec<_> = games
            .iter()
            .map(|game| (game.id.as_str(), game.data.title.as_str(), game.elapsed_ms))
            .collect();
        assert_eq!(
            summary,
            [
                ("steam-70", "Half-Life", 0),
                ("steam-620", "Portal 2", 95 * 60_000)
            ]
        );
        assert_eq!(
            games[1].data.launch_cmd,
            "steam -silent steam://rungameid/620"
        );
        assert_eq!(games[1].data.steam_app_id, Some(620));
    }
}

#[cfg(test)]
mod machine {
    /// Parses this computer's real Steam files: `cargo test -- --ignored parses_this_machines_steam --nocapture`.
    #[test]
    #[ignore]
    fn parses_this_machines_steam() {
        let home = crate::home().unwrap();
        for install in super::installs(&home) {
            println!("libraries: {:?}", super::libraries(&install));
            let played = super::playtimes(&install);
            println!("apps with play time: {}", played.len());
            for entry in std::fs::read_dir(install.root.join("steamapps"))
                .unwrap()
                .flatten()
            {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with("appmanifest_") {
                    let text = std::fs::read_to_string(entry.path()).unwrap();
                    let vdf = super::parse_vdf(&text).expect("manifest parses");
                    let state = vdf.get("AppState").unwrap();
                    println!(
                        "{name}: {:?} flags {:?} -> {:?}",
                        state.text("name"),
                        state.text("StateFlags"),
                        super::read_manifest(&text)
                    );
                }
            }
        }
    }
}
