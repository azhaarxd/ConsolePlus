//! Cloud gaming: GeForce NOW, Xbox Cloud Gaming, Amazon Luna and Boosteroid.
//!
//! A service opens in its own app when one is installed (the GeForce NOW app, or Greenlight
//! for Xbox), else as a web app in the preferred browser, with one profile per service so its
//! sign-in stays. A title the user adds by its link becomes a library game: it opens that link
//! in the service's web profile, and its window is followed by that profile's window class, so
//! it still ends properly when the profile was already open.

use crate::{
    browser::{self, WebApp},
    model::{DeckError, Game, NewGame, Result, Source},
    platform::browsers,
    storage, AppState,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};

pub struct Service {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    /// Hosts its game links are on.
    hosts: &'static [&'static str],
    executables: &'static [&'static str],
    flatpaks: &'static [&'static str],
    /// Some services only let browsers they recognise in.
    user_agent: Option<&'static str>,
}

const CHROME_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/138.0.0.0 Safari/537.36";

pub const SERVICES: &[Service] = &[
    Service {
        id: "geforcenow",
        name: "GeForce NOW",
        url: "https://play.geforcenow.com/",
        hosts: &["play.geforcenow.com"],
        executables: &["geforcenow", "GeForceNOW"],
        flatpaks: &["com.nvidia.geforcenow"],
        user_agent: Some(CHROME_AGENT),
    },
    Service {
        id: "xcloud",
        name: "Xbox Cloud Gaming",
        url: "https://www.xbox.com/play",
        hosts: &["www.xbox.com", "xbox.com"],
        executables: &["greenlight"],
        flatpaks: &["io.github.unknownskl.greenlight"],
        user_agent: None,
    },
    Service {
        id: "luna",
        name: "Amazon Luna",
        url: "https://luna.amazon.com/",
        hosts: &["luna.amazon.com", "luna.amazon.co.uk", "luna.amazon.de"],
        executables: &[],
        flatpaks: &[],
        user_agent: Some(CHROME_AGENT),
    },
    Service {
        id: "boosteroid",
        name: "Boosteroid",
        url: "https://cloud.boosteroid.com/",
        hosts: &["cloud.boosteroid.com"],
        executables: &[],
        flatpaks: &[],
        user_agent: Some(CHROME_AGENT),
    },
];

fn service(id: &str) -> Result<&'static Service> {
    SERVICES
        .iter()
        .find(|service| service.id == id)
        .ok_or_else(|| DeckError::new("cloud", "Unknown cloud gaming service."))
}

/// The web app a service (and its games) open in: one profile per service.
fn web_app<'a>(service: &Service, url: &'a str) -> WebApp<'a> {
    WebApp {
        id: profile_id(service.id),
        url,
        kiosk: false,
        drm: false,
        user_agent: service.user_agent,
    }
}

fn profile_id(service: &str) -> &'static str {
    match service {
        "geforcenow" => "cloud-geforcenow",
        "xcloud" => "cloud-xcloud",
        "luna" => "cloud-luna",
        _ => "cloud-boosteroid",
    }
}

/// The window class a service's web games have.
pub fn window_class(service: &str) -> String {
    browser::window_class(profile_id(service))
}

/// The service's own app, if installed: its command line and name.
fn native_app(service: &Service, path: &[PathBuf], data_home: &Path) -> Option<Vec<String>> {
    use std::os::unix::fs::PermissionsExt;
    let executable = service.executables.iter().find_map(|name| {
        path.iter().map(|dir| dir.join(name)).find(|file| {
            file.metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
    });
    if let Some(file) = executable {
        return Some(vec![file.to_string_lossy().into_owned()]);
    }
    service
        .flatpaks
        .iter()
        .find(|id| {
            [
                PathBuf::from("/var/lib/flatpak/app"),
                data_home.join("flatpak/app"),
            ]
            .iter()
            .any(|apps| apps.join(id).join("current").exists())
        })
        .map(|id| vec!["flatpak".into(), "run".into(), (*id).to_owned()])
}

/// Checks a game link belongs to the service: https, on one of its hosts.
pub fn check_link(service: &Service, link: &str) -> Result<String> {
    let link = link.trim();
    let rest = link
        .strip_prefix("https://")
        .ok_or_else(|| DeckError::new("cloud", "Use the game's full https:// link."))?;
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if !service.hosts.iter().any(|known| *known == host) {
        return Err(DeckError::new(
            "cloud",
            format!("That link isn't for {}.", service.name),
        ));
    }
    if link.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(DeckError::new("cloud", "The link can't contain spaces."));
    }
    Ok(link.to_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudService {
    id: &'static str,
    name: &'static str,
    url: &'static str,
    /// Opens in its own app.
    app: bool,
    /// The browser its web version opens in, if any.
    browser: Option<String>,
}

#[tauri::command]
pub async fn cloud_services(state: State<'_, AppState>) -> Result<Vec<CloudService>> {
    let home = crate::home()?;
    let path: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin".into()))
            .collect();
    let installed = browsers::installed(&browsers::Places::system(&home, &state.data_home));
    let chosen = browser::choose(&installed, false).map(|browser| browser.name.clone());
    Ok(SERVICES
        .iter()
        .map(|service| CloudService {
            id: service.id,
            name: service.name,
            url: service.url,
            app: native_app(service, &path, &state.data_home).is_some(),
            browser: chosen.clone(),
        })
        .collect())
}

/// Opens a service's home: its app, or its web version.
#[tauri::command]
pub async fn open_cloud_service(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    let service = service(&id)?;
    let path: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin".into()))
            .collect();
    let argv = match native_app(service, &path, &state.data_home) {
        Some(argv) => argv,
        None => {
            let command = crate::launch::web_app_command(
                &crate::home()?,
                &state.data_home,
                &web_app(service, service.url),
            )?;
            shlex::split(&command).ok_or_else(|| DeckError::new("cloud", "Bad browser command."))?
        }
    };
    crate::launch::spawn_detached(&app, &state, service.name, argv).await
}

/// Adds a cloud title to the library from its link.
#[tauri::command]
pub async fn add_cloud_game(
    state: State<'_, AppState>,
    service: String,
    title: String,
    link: String,
) -> Result<Game> {
    crate::ensure_unlocked(&state)?;
    let entry = crate::cloud::service(&service)?;
    let title = title.trim().to_owned();
    if title.is_empty() {
        return Err(DeckError::new("cloud", "Enter the game's name."));
    }
    let link = check_link(entry, &link)?;
    let launch_cmd =
        crate::launch::web_app_command(&crate::home()?, &state.data_home, &web_app(entry, &link))?;
    let game = NewGame {
        title,
        source: Source::Cloud,
        launch_cmd,
        cloud_service: Some(entry.id.into()),
        ..NewGame::default()
    };
    game.validate()?;
    let _guard = state.edit.lock().await;
    let id = uuid::Uuid::new_v4().to_string();
    let created = state
        .store
        .run(move |db| storage::add(db, &id, game))
        .await?;
    Ok(state.game_urls(created))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_links() {
        let gfn = service("geforcenow").unwrap();
        assert!(check_link(gfn, " https://play.geforcenow.com/games?game-id=abc ").is_ok());
        assert!(check_link(gfn, "http://play.geforcenow.com/").is_err());
        assert!(check_link(gfn, "https://play.geforcenow.com.evil.example/").is_err());
        assert!(check_link(gfn, "https://example.com/?u=play.geforcenow.com").is_err());
        let xcloud = service("xcloud").unwrap();
        assert_eq!(
            check_link(
                xcloud,
                "https://www.xbox.com/en-US/play/games/halo/9NP1P1WFS0LB"
            )
            .unwrap(),
            "https://www.xbox.com/en-US/play/games/halo/9NP1P1WFS0LB"
        );
        assert!(check_link(xcloud, "https://www.xbox.com/play x").is_err());
        assert!(service("stadia").is_err());
        assert_eq!(window_class("xcloud"), "consoleplus-cloud-xcloud");
    }
}
