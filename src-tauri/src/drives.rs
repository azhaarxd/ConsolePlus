use crate::{
    model::{FoundGame, Result},
    storage, AppState,
};
use futures_util::StreamExt;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    fs::{self, File},
    io::Read,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State};
use tokio::sync::watch;
use zbus::{
    fdo::ObjectManagerProxy,
    zvariant::{OwnedObjectPath, OwnedValue, Value},
    Connection, MatchRule, MessageStream,
};

const SERVICE: &str = "org.freedesktop.UDisks2";
const ROOT: &str = "/org/freedesktop/UDisks2";
const FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const DRIVE: &str = "org.freedesktop.UDisks2.Drive";
const MAX_DEPTH: u8 = 9;
const MAX_ENTRIES: usize = 16_000;
const MAX_GAMES: usize = 35;

pub async fn watch_mounts(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut active = state.active.subscribe();
    let mut scanned = HashSet::new();
    loop {
        if !*active.borrow_and_update() {
            if active.changed().await.is_err() {
                return;
            }
            continue;
        }
        if let Err(error) = monitor(&app, &state, &mut active, &mut scanned).await {
            eprintln!("Console+: udisks2: {error}");
            tokio::select! {
                _ = active.changed() => (),
                _ = tokio::time::sleep(std::time::Duration::from_secs(20)) => (),
            }
        }
    }
}

async fn monitor(
    app: &AppHandle,
    state: &AppState,
    active: &mut watch::Receiver<bool>,
    scanned: &mut HashSet<PathBuf>,
) -> zbus::Result<()> {
    let conn = state.buses.system().await?;
    let manager = ObjectManagerProxy::builder(conn)
        .destination(SERVICE)?
        .path(ROOT)?
        .build()
        .await?;
    let mut added = manager.receive_interfaces_added().await?;
    let mut removed = manager.receive_interfaces_removed().await?;
    let rules = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.freedesktop.DBus.Properties")?
        .member("PropertiesChanged")?
        .path_namespace(ROOT)?
        .add_arg(FILESYSTEM)?
        .build();
    let mut changes = MessageStream::for_match_rule(rules, conn, Some(24)).await?;
    while *active.borrow() {
        // Refresh once before waiting, so drives present at startup are offered too.
        let mounts = mount_points(&manager).await?;
        scanned.retain(|path| mounts.contains(path));
        for path in &mounts {
            if !*active.borrow() {
                return Ok(());
            }
            if scanned.contains(path) {
                continue;
            }
            let path_to_scan = path.clone();
            let visible = active.clone();
            match storage::blocking(move || scan(&path_to_scan, || *visible.borrow())).await {
                Ok(found) if *active.borrow() => {
                    let games = state
                        .store
                        .run(|db| storage::games(db))
                        .await
                        .unwrap_or_default();
                    for game in found {
                        if games
                            .iter()
                            .any(|entry| entry.data.launch_cmd == game.suggested_cmd)
                        {
                            continue;
                        }
                        if *active.borrow() {
                            crate::emit(app, "drive:gameFound", game);
                        }
                    }
                    if *active.borrow() {
                        scanned.insert(path.clone());
                    }
                }
                Ok(_) => (),
                Err(error) => eprintln!("Console+: scanning {}: {error}", path.display()),
            }
        }
        tokio::select! {
            _ = active.changed() => return Ok(()),
            signal = added.next() => if signal.is_none() { break; },
            signal = removed.next() => if signal.is_none() { break; },
            signal = changes.next() => if signal.is_none() { break; },
        }
    }
    Ok(())
}

async fn mount_points(manager: &ObjectManagerProxy<'_>) -> zbus::Result<HashSet<PathBuf>> {
    let objects = manager.get_managed_objects().await?;
    let mut paths = HashSet::new();
    for interfaces in objects.values() {
        let interface = |name| {
            interfaces
                .iter()
                .find(|(key, _)| key.as_str() == name)
                .map(|(_, value)| value)
        };
        let Some(properties) = interface(FILESYSTEM) else {
            continue;
        };
        let Some(mounts) = property::<Vec<Vec<u8>>>(properties.get("MountPoints")) else {
            continue;
        };
        let drive = interface(BLOCK)
            .and_then(|block| property::<OwnedObjectPath>(block.get("Drive")))
            .and_then(|path| objects.get(&path))
            .and_then(|entry| {
                entry
                    .iter()
                    .find(|(key, _)| key.as_str() == DRIVE)
                    .map(|(_, value)| value)
            });
        let external = drive.is_some_and(|properties| {
            property::<bool>(properties.get("Removable")).unwrap_or(false)
                || property::<bool>(properties.get("MediaRemovable")).unwrap_or(false)
                || property::<String>(properties.get("ConnectionBus"))
                    .is_some_and(|bus| matches!(bus.as_str(), "usb" | "firewire"))
        });
        for bytes in mounts {
            let Ok(str_path) = std::str::from_utf8(bytes.strip_suffix(&[0]).unwrap_or(&bytes))
            else {
                continue;
            };
            let path = PathBuf::from(str_path);
            if path == Path::new("/") || !path.is_absolute() {
                continue;
            }
            if external || path.starts_with("/run/media/") || path.starts_with("/media/") {
                paths.insert(path);
            }
        }
    }
    Ok(paths)
}

/// A game installed on removable storage: the drive's mount point, and whether it is
/// mounted there now.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDrive {
    label: String,
    mount_point: PathBuf,
    connected: bool,
}

/// When a mount attempt last failed, so polling does not retry it every second.
static MOUNT_FAILED_AT: Mutex<Option<Instant>> = Mutex::new(None);
const MOUNT_RETRY: Duration = Duration::from_secs(8);

/// The removable drive a game is installed on, if any. When the drive is plugged in
/// but not mounted (there may be no automounter), this mounts it through udisks2.
#[tauri::command]
pub async fn game_drive(state: State<'_, AppState>, id: String) -> Result<Option<GameDrive>> {
    let (game, _) = state.store.run(move |db| storage::game(db, &id)).await?;
    let Some(mount_point) = game
        .data
        .working_dir
        .as_deref()
        .and_then(removable_root)
        .or_else(|| removable_root(&game.data.launch_cmd))
    else {
        return Ok(None);
    };
    let label = mount_point
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut connected = is_mount_point(&mount_point).await;
    let may_retry = MOUNT_FAILED_AT
        .lock()
        .map(|failed| failed.is_none_or(|at| at.elapsed() >= MOUNT_RETRY))
        .unwrap_or(true);
    if !connected && may_retry {
        let mounted = match state.buses.system().await {
            Ok(conn) => mount_label(conn, &label).await,
            Err(error) => Err(error),
        };
        match mounted {
            Ok(true) => connected = is_mount_point(&mount_point).await,
            Ok(false) => (),
            Err(error) => {
                eprintln!("Console+: mounting {label}: {error}");
                if let Ok(mut failed) = MOUNT_FAILED_AT.lock() {
                    *failed = Some(Instant::now());
                }
            }
        }
    }
    Ok(Some(GameDrive {
        label,
        mount_point,
        connected,
    }))
}

/// The mount point of removable storage that `text` (a path or a command) refers to:
/// `/run/media/<user>/<label>` as udisks2 mounts it, or `/media/<user>/<label>`.
fn removable_root(text: &str) -> Option<PathBuf> {
    for (prefix, depth) in [("/run/media/", 5), ("/media/", 4)] {
        for (start, _) in text.match_indices(prefix) {
            // A path starts the text, an argument, or a quoted string.
            if start > 0 && !matches!(text.as_bytes()[start - 1], b' ' | b'\'' | b'"' | b'=') {
                continue;
            }
            let end = text[start..]
                .find(['\'', '"'])
                .map_or(text.len(), |offset| start + offset);
            let root: PathBuf = Path::new(&text[start..end]).components().take(depth).collect();
            if root.components().count() == depth {
                return Some(root);
            }
        }
    }
    None
}

/// Whether a filesystem is mounted at `path`, rather than it being an empty directory
/// left behind or not existing at all.
async fn is_mount_point(path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    match (tokio::fs::metadata(path).await, tokio::fs::metadata(parent).await) {
        (Ok(own), Ok(above)) => own.is_dir() && own.dev() != above.dev(),
        _ => false,
    }
}

/// Mounts the filesystem labelled `label` if it is attached and not mounted yet.
/// Returns whether such a filesystem is attached.
async fn mount_label(conn: &Connection, label: &str) -> zbus::Result<bool> {
    let manager = ObjectManagerProxy::builder(conn)
        .destination(SERVICE)?
        .path(ROOT)?
        .build()
        .await?;
    let objects = manager.get_managed_objects().await?;
    for (path, interfaces) in &objects {
        let interface = |name| {
            interfaces
                .iter()
                .find(|(key, _)| key.as_str() == name)
                .map(|(_, value)| value)
        };
        let (Some(block), Some(filesystem)) = (interface(BLOCK), interface(FILESYSTEM)) else {
            continue;
        };
        if property::<String>(block.get("IdLabel")).as_deref() != Some(label) {
            continue;
        }
        let mounted = property::<Vec<Vec<u8>>>(filesystem.get("MountPoints"))
            .is_some_and(|mounts| !mounts.is_empty());
        if !mounted {
            // Never wait on a password prompt: removable drives mount without one for
            // the active session, and otherwise the user can mount it themselves.
            let options = HashMap::from([("auth.no_user_interaction", Value::from(true))]);
            conn.call_method(Some(SERVICE), path.as_str(), Some(FILESYSTEM), "Mount", &(options,))
                .await?;
        }
        return Ok(true);
    }
    Ok(false)
}

fn property<T: TryFrom<OwnedValue>>(value: Option<&OwnedValue>) -> Option<T> {
    T::try_from(value?.try_clone().ok()?).ok()
}

fn scan(root: &Path, active: impl Fn() -> bool) -> Result<Vec<FoundGame>> {
    let root_device = fs::metadata(root)?.dev();
    let mut pending = VecDeque::from([(root.to_path_buf(), 0, None::<PathBuf>)]);
    let mut candidates = BTreeMap::<PathBuf, (u8, PathBuf, FoundGame)>::new();
    let mut visited = 0;
    'scan: while let Some((directory, depth, mut prefix)) = pending.pop_front() {
        if !active() {
            break;
        }
        if directory.join("drive_c").is_dir()
            && (directory.join("system.reg").is_file() || directory.join("user.reg").is_file())
        {
            prefix = Some(directory.clone());
        }
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > MAX_ENTRIES || (visited % 64 == 0 && !active()) {
                break 'scan;
            }
            let path = entry.path();
            let name = entry.file_name();
            let Some(name) = name.to_str().filter(|name| !name.starts_with('.')) else {
                continue;
            };
            let folded = name.to_ascii_lowercase();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < MAX_DEPTH && !ignored_directory(&folded) {
                if entry.metadata().is_ok_and(|meta| meta.dev() == root_device) {
                    pending.push_back((path, depth + 1, prefix.clone()));
                }
                continue;
            }
            if !kind.is_file() || ignored_program(&folded) {
                continue;
            }
            let windows = folded.ends_with(".exe");
            let executable = entry
                .metadata()
                .is_ok_and(|metadata| metadata.permissions().mode() & 0o111 != 0);
            if !executable && !windows {
                continue;
            }
            let mut signature = [0; 4];
            if File::open(&path)
                .and_then(|mut file| file.read_exact(&mut signature))
                .is_err()
            {
                continue;
            }
            let native = executable && (signature == *b"\x7fELF" || signature.starts_with(b"#!"));
            if !(native || windows && signature.starts_with(b"MZ")) {
                continue;
            }

            let Some(quoted) = path.to_str().and_then(|value| shlex::try_quote(value).ok()) else {
                continue;
            };
            let Some(working_dir) = directory.to_str() else {
                continue;
            };
            let (score, suggested_cmd) = if windows && !native {
                let command = match prefix
                    .as_ref()
                    .and_then(|prefix| prefix.to_str())
                    .and_then(|value| shlex::try_quote(value).ok())
                {
                    Some(prefix) => format!("env WINEPREFIX={prefix} wine {quoted}"),
                    None => format!("wine {quoted}"),
                };
                (1, command)
            } else {
                let score = if folded.ends_with(".appimage")
                    || matches!(
                        folded.as_str(),
                        "start.sh" | "launch.sh" | "run.sh" | "play.sh"
                    ) {
                    3
                } else {
                    2
                };
                (score, quoted.into_owned())
            };
            let stem = path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or(name);
            let descriptive_stem = !matches!(
                stem.to_ascii_lowercase().as_str(),
                "launch" | "start" | "run" | "play" | "game"
            );
            let title = if descriptive_stem {
                stem
            } else {
                directory
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(stem)
            }
            .replace(['_', '-'], " ");
            let game = FoundGame {
                title,
                path: working_dir.to_owned(),
                suggested_cmd,
            };
            let replace = candidates
                .get(&directory)
                .is_none_or(|(current, previous, _)| {
                    score > *current || (score == *current && path < *previous)
                });
            if replace {
                candidates.insert(directory.clone(), (score, path, game));
            }
        }
    }
    Ok(candidates
        .into_values()
        .take(MAX_GAMES)
        .map(|(_, _, game)| game)
        .collect())
}

fn ignored_directory(name: &str) -> bool {
    matches!(
        name,
        "windows"
            | "system32"
            | "syswow64"
            | "_commonredist"
            | "redist"
            | "dosdevices"
            | "lost+found"
            | "system volume information"
            | "$recycle.bin"
            | "node_modules"
            | "crashdumps"
    )
}

fn ignored_program(name: &str) -> bool {
    [
        "unins",
        "uninstall",
        "crash",
        "vcredist",
        "dxsetup",
        "install",
        "setup",
        "unitycrash",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_removable_roots() {
        let root = |text: &str| removable_root(text).map(|path| path.display().to_string());
        assert_eq!(
            root("/run/media/azhaar/MyDrive/GTA - The Original Trilogy/GTA3").as_deref(),
            Some("/run/media/azhaar/MyDrive")
        );
        assert_eq!(
            root("/usr/bin/umu-run '/run/media/azhaar/My Drive/Games/gta-sa.exe' -windowed").as_deref(),
            Some("/run/media/azhaar/My Drive")
        );
        assert_eq!(
            root("env WINEPREFIX=/media/sam/Games/prefix wine game.exe").as_deref(),
            Some("/media/sam/Games")
        );
        assert_eq!(root("/run/media/azhaar").as_deref(), None);
        assert_eq!(root("/home/azhaar/Games/media/x/y/game").as_deref(), None);
        assert_eq!(root("gow3 --play").as_deref(), None);
    }

    #[test]
    fn discovers_native_and_prefix_games_and_ignores_setup_and_symlinks() -> Result<()> {
        let drive = tempfile::tempdir()?;
        let root = drive.path();
        let linux = root.join("Space Game");
        fs::create_dir(&linux)?;
        fs::write(linux.join("start.sh"), b"#!/bin/sh\nexit 0\n")?;
        fs::set_permissions(linux.join("start.sh"), fs::Permissions::from_mode(0o755))?;
        let prefix = root.join("Wine Prefix");
        let windows = prefix.join("drive_c/Games/Demo");
        fs::create_dir_all(&windows)?;
        fs::write(prefix.join("system.reg"), "")?;
        fs::write(windows.join("Demo.exe"), b"MZ\x00\x00")?;
        fs::write(windows.join("setup.exe"), b"MZ\x00\x00")?;
        std::os::unix::fs::symlink(&linux, root.join("Alias"))?;
        let games = scan(root, || true)?;
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].title, "Space Game");
        assert_eq!(
            shlex::split(&games[0].suggested_cmd).unwrap(),
            [linux.join("start.sh").to_string_lossy()]
        );
        let wine = shlex::split(&games[1].suggested_cmd).unwrap();
        assert_eq!(
            wine,
            [
                "env".to_owned(),
                format!("WINEPREFIX={}", prefix.display()),
                "wine".to_owned(),
                windows.join("Demo.exe").to_string_lossy().into_owned()
            ]
        );
        assert!(scan(root, || false)?.is_empty());
        Ok(())
    }
}
