//! Library sources: games Console+ adds by itself (Lutris, Steam, ROMs for installed
//! emulators), and their settings.
//!
//! Imports only add: a game the user removes stays removed, and one that disappears (an
//! uninstalled game, an unplugged drive) keeps its play time until the user removes it.

use crate::{
    emulators, lutris,
    model::{DeckError, Result, Source},
    steam, storage, AppState,
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::State;

/// Adds what every enabled source has that the library doesn't yet.
pub async fn import_all(state: &AppState) -> Result<()> {
    let settings = state.store.run(|db| storage::settings(db)).await?;
    let mut items = match lutris::list(&state.data_home).await {
        Ok(items) => items,
        Err(error) => {
            eprintln!("Console+: importing Lutris: {error}");
            Vec::new()
        }
    };
    let home = crate::home()?;
    let data_home = state.data_home.clone();
    let found = tokio::task::spawn_blocking(move || {
        let mut found = Vec::new();
        if settings.library_steam {
            found.extend(steam::list(&home));
        }
        if settings.library_emulators {
            let installed = emulators::installed(&emulators::Places::system(&home, &data_home));
            found.extend(emulators::list(
                &home,
                &installed,
                &settings.rom_folders,
                &settings.emulator_choices,
            ));
        }
        found
    })
    .await
    .unwrap_or_default();
    items.extend(found);
    if items.is_empty() {
        return Ok(());
    }
    state
        .store
        .run(move |db| {
            let tx = db.transaction()?;
            storage::import(&tx, items)?;
            tx.commit()?;
            Ok(())
        })
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    id: &'static str,
    name: &'static str,
    /// Installed emulators that play it, preferred first.
    emulators: Vec<&'static str>,
    chosen: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInfo {
    path: String,
    /// Added by the user (others are found by Console+).
    custom: bool,
    roms: usize,
    /// Flatpak emulators that can't read it yet: (emulator ID, name).
    blocked: Vec<(&'static str, &'static str)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySources {
    steam_found: bool,
    steam_games: usize,
    emulators: Vec<emulators::Installed>,
    platforms: Vec<PlatformInfo>,
    folders: Vec<FolderInfo>,
}

async fn flatpak_permissions(app_id: &str) -> String {
    let mut text = String::new();
    for args in [
        vec!["info", "--show-permissions", app_id],
        vec!["override", "--user", "--show", app_id],
    ] {
        if let Ok(Ok(out)) = tokio::time::timeout(
            Duration::from_secs(5),
            tokio::process::Command::new("flatpak")
                .args(&args)
                .kill_on_drop(true)
                .output(),
        )
        .await
        {
            text.push_str(&String::from_utf8_lossy(&out.stdout));
            text.push('\n');
        }
    }
    text
}

fn can_read(permissions: &str, folder: &Path, home: &Path) -> bool {
    // Both outputs may list filesystems=; any of them granting access counts.
    permissions
        .split("[Context]")
        .any(|block| emulators::flatpak_can_read(&format!("[Context]{block}"), folder, home))
}

#[tauri::command]
pub async fn library_sources(state: State<'_, AppState>) -> Result<LibrarySources> {
    let settings = state.store.run(|db| storage::settings(db)).await?;
    let home = crate::home()?;
    let data_home = state.data_home.clone();
    let scan_home = home.clone();
    let custom = settings.rom_folders.clone();
    let (installed, steam_found, steam_games, folders) = tokio::task::spawn_blocking(move || {
        let installed = emulators::installed(&emulators::Places::system(&scan_home, &data_home));
        let folders: Vec<(PathBuf, usize)> = emulators::rom_folders(&scan_home, &custom)
            .into_iter()
            .map(|(path, hint)| {
                let mut roms = Vec::new();
                emulators::scan(&path, hint, &mut roms);
                (path, roms.len())
            })
            .collect();
        (
            installed,
            !steam::installs(&scan_home).is_empty(),
            steam::list(&scan_home).len(),
            folders,
        )
    })
    .await
    .map_err(|error| DeckError::new("library", error.to_string()))?;

    let mut permissions = BTreeMap::new();
    for emulator in installed
        .iter()
        .filter(|emulator| !emulator.platforms.is_empty())
    {
        if let Some(app_id) = &emulator.flatpak {
            permissions.insert(emulator.id, flatpak_permissions(app_id).await);
        }
    }
    let folders = folders
        .into_iter()
        .map(|(path, roms)| FolderInfo {
            custom: settings
                .rom_folders
                .iter()
                .any(|folder| Path::new(folder) == path),
            blocked: installed
                .iter()
                .filter_map(|emulator| {
                    let text = permissions.get(emulator.id)?;
                    (!can_read(text, &path, &home)).then_some((emulator.id, emulator.name))
                })
                .collect(),
            path: path.to_string_lossy().into_owned(),
            roms,
        })
        .collect();
    let platforms = emulators::PLATFORMS
        .iter()
        .filter(|platform| platform.id != "gcwii")
        .map(|platform| {
            let players: Vec<&'static str> = installed
                .iter()
                .filter(|emulator| emulator.platforms.contains(&platform.id))
                .map(|emulator| emulator.id)
                .collect();
            let chosen = emulators::choose(
                &installed,
                platform.id,
                settings
                    .emulator_choices
                    .get(platform.id)
                    .map(String::as_str),
            )
            .map(|emulator| emulator.id);
            PlatformInfo {
                id: platform.id,
                name: platform.name,
                emulators: players,
                chosen,
            }
        })
        .collect();
    Ok(LibrarySources {
        steam_found,
        steam_games,
        emulators: installed,
        platforms,
        folders,
    })
}

/// Lets a Flatpak emulator read a ROM folder (read-only), after the user asks for it.
#[tauri::command]
pub async fn grant_emulator_access(
    state: State<'_, AppState>,
    emulator: String,
    folder: String,
) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    let settings = state.store.run(|db| storage::settings(db)).await?;
    let home = crate::home()?;
    let path = PathBuf::from(&folder);
    if !emulators::rom_folders(&home, &settings.rom_folders)
        .iter()
        .any(|(known, _)| *known == path)
    {
        return Err(DeckError::new(
            "library",
            "That isn't one of the ROM folders.",
        ));
    }
    let installed = emulators::installed(&emulators::Places::system(&home, &state.data_home));
    let app_id = installed
        .iter()
        .find(|entry| entry.id == emulator)
        .and_then(|entry| entry.flatpak.clone())
        .ok_or_else(|| DeckError::new("library", "That emulator isn't an installed Flatpak."))?;
    let out = tokio::process::Command::new("flatpak")
        .args(["override", "--user"])
        .arg(format!("--filesystem={}:ro", path.display()))
        .arg(&app_id)
        .kill_on_drop(true)
        .output()
        .await?;
    if !out.status.success() {
        return Err(DeckError::new(
            "library",
            format!(
                "Flatpak didn't change the permission: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    Ok(())
}

/// Looks for new games now instead of at the next library refresh.
#[tauri::command]
pub async fn rescan_library(state: State<'_, AppState>) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    let mut last = state.last_import.lock().await;
    import_all(&state).await?;
    *last = Some(std::time::Instant::now());
    Ok(())
}

/// Rewrites emulator games' commands for the emulators now chosen (and installed).
#[tauri::command]
pub async fn apply_emulator_choices(state: State<'_, AppState>) -> Result<usize> {
    crate::ensure_unlocked(&state)?;
    let settings = state.store.run(|db| storage::settings(db)).await?;
    let home = crate::home()?;
    let installed = emulators::installed(&emulators::Places::system(&home, &state.data_home));
    state
        .store
        .run(move |db| {
            let tx = db.transaction()?;
            let mut changed = 0;
            for (id, mut data) in storage::raw_games(&tx)? {
                let (Source::Emulator, Some(platform), Some(rom)) =
                    (data.source, data.platform.clone(), data.rom_path.clone())
                else {
                    continue;
                };
                let Some(emulator) = emulators::choose(
                    &installed,
                    &platform,
                    settings.emulator_choices.get(&platform).map(String::as_str),
                ) else {
                    continue;
                };
                let Some(argv) = emulators::command(emulator, &platform, Path::new(&rom)) else {
                    continue;
                };
                let Ok(launch_cmd) = shlex::try_join(argv.iter().map(String::as_str)) else {
                    continue;
                };
                if launch_cmd != data.launch_cmd {
                    data.launch_cmd = launch_cmd;
                    data.emulator_id = Some(emulator.id.into());
                    storage::replace_data(&tx, &id, &data)?;
                    changed += 1;
                }
            }
            tx.commit()?;
            Ok(changed)
        })
        .await
}

#[cfg(test)]
mod machine {
    /// What the importers find here: `cargo test -- --ignored finds_this_machines_sources --nocapture`.
    #[test]
    #[ignore]
    fn finds_this_machines_sources() {
        let home = crate::home().unwrap();
        let data_home = home.join(".local/share");
        println!("steam installs: {:?}", super::steam::installs(&home));
        println!(
            "steam games: {:?}",
            super::steam::list(&home)
                .iter()
                .map(|g| &g.data.title)
                .collect::<Vec<_>>()
        );
        let installed =
            super::emulators::installed(&super::emulators::Places::system(&home, &data_home));
        for emulator in &installed {
            println!(
                "emulator {} {:?} plays {:?}",
                emulator.id, emulator.command, emulator.platforms
            );
        }
        println!(
            "rom folders: {:?}",
            super::emulators::rom_folders(&home, &[])
                .iter()
                .map(|(p, _)| p)
                .collect::<Vec<_>>()
        );
        println!(
            "emulator games: {}",
            super::emulators::list(&home, &installed, &[], &Default::default()).len()
        );
    }
}
