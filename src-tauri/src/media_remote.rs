//! Remote mode: while Console+ is hidden and a media app (or the video player) has focus,
//! controller buttons become key presses for it: the D-pad and left stick are arrow keys,
//! Cross is Enter, Circle is Back, Square is play/pause.
//!
//! Keys are typed through the Wayland virtual keyboard (`wtype`), one tap per press; a held
//! direction repeats. The phone remote sends its buttons here too when Console+ is hidden.

use crate::{launch, storage, AppState};
use std::{
    sync::OnceLock,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

static SENDER: OnceLock<mpsc::UnboundedSender<(&'static str, bool)>> = OnceLock::new();

/// How long a direction is held before it repeats, and how often it then repeats.
const REPEAT_DELAY: Duration = Duration::from_millis(420);
const REPEAT_EVERY: Duration = Duration::from_millis(95);

/// Players Console+ opens videos in, by window class.
const PLAYERS: &[&str] = &["mpv", "vlc"];

/// The key a button presses in an app (`profile` is the media app's ID, or the player's class),
/// as an X keysym name, with any modifiers first (`ctrl+q`).
pub fn key_for(profile: &str, button: &str) -> Option<&'static str> {
    let special = match (profile, button) {
        // Back stops the video in both players.
        ("mpv", "circle") => Some("q"),
        ("vlc", "circle") => Some("ctrl+q"),
        ("mpv", "l1") => Some("less"),
        ("mpv", "r1") => Some("greater"),
        ("vlc", "l1") => Some("p"),
        ("vlc", "r1") => Some("n"),
        _ => None,
    };
    special.or(match button {
        "up" => Some("Up"),
        "down" => Some("Down"),
        "left" => Some("Left"),
        "right" => Some("Right"),
        "cross" => Some("Return"),
        "circle" => Some("Escape"),
        "square" => Some("space"),
        "triangle" => Some("f"),
        "l1" => Some("XF86AudioPrev"),
        "r1" => Some("XF86AudioNext"),
        "options" => Some("Menu"),
        _ => None,
    })
}

fn repeats(button: &str) -> bool {
    matches!(button, "up" | "down" | "left" | "right")
}

/// Sends a button change from any thread. Does nothing until `start` has run.
pub fn button(button: &'static str, pressed: bool) {
    if let Some(sender) = SENDER.get() {
        let _ = sender.send((button, pressed));
    }
}

/// The media profile for a focused window class: a media app with remote keys on, or a player.
pub fn profile_for(class: &str, apps: &[crate::model::MediaApp]) -> Option<String> {
    let class = class.to_ascii_lowercase();
    if let Some(player) = PLAYERS.iter().find(|player| class == **player) {
        return Some((*player).to_owned());
    }
    apps.iter()
        .find(|app| {
            app.remote_keys
                && app
                    .window_class
                    .as_deref()
                    .is_some_and(|known| known.eq_ignore_ascii_case(&class))
        })
        .map(|app| app.id.clone())
}

async fn focused_class() -> Option<String> {
    let output = crate::system::output("hyprctl", &["-j", "activewindow"])
        .await
        .ok()?;
    let window: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    window
        .get("class")
        .and_then(|class| class.as_str())
        .map(String::from)
}

/// wtype's arguments for a key with its modifiers held around it.
fn wtype_args(key: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = key.split('+').collect();
    let key = parts.pop().unwrap_or(key);
    let mut args = Vec::new();
    for modifier in &parts {
        args.extend(["-M", modifier]);
    }
    args.extend(["-k", key]);
    for modifier in parts.iter().rev() {
        args.extend(["-m", modifier]);
    }
    args
}

async fn tap(key: &str) {
    let result = tokio::process::Command::new("wtype")
        .args(wtype_args(key))
        .kill_on_drop(true)
        .status()
        .await;
    if let Err(error) = result {
        eprintln!("Console+: remote mode could not type ({error}); is wtype installed?");
    }
}

/// Runs the worker that turns button changes into key presses, in order.
pub fn start(app: AppHandle) {
    let (sender, mut changes) = mpsc::unbounded_channel();
    if SENDER.set(sender).is_err() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let mut apps: Vec<crate::model::MediaApp> = Vec::new();
        let mut apps_read = None::<Instant>;
        // The direction held, the key it types, and when it next repeats.
        let mut held: Option<(&'static str, &'static str, Instant)> = None;
        loop {
            let change = match held {
                Some((_, _, next)) => {
                    tokio::select! {
                        change = changes.recv() => change,
                        _ = tokio::time::sleep_until(next.into()) => {
                            if let Some((button, key, _)) = held {
                                tap(key).await;
                                held = Some((button, key, Instant::now() + REPEAT_EVERY));
                            }
                            continue;
                        }
                    }
                }
                None => changes.recv().await,
            };
            let Some((button, pressed)) = change else {
                return;
            };
            if !pressed {
                if held.is_some_and(|(held_button, _, _)| held_button == button) {
                    held = None;
                }
                continue;
            }
            if state.is_ui_active() {
                continue;
            }
            let enabled = state
                .store
                .run(|db| storage::settings(db))
                .await
                .map(|settings| settings.remote_mode)
                .unwrap_or(false);
            if !enabled {
                continue;
            }
            if apps_read.is_none_or(|read| read.elapsed() > Duration::from_secs(30)) {
                if let Ok(list) = launch::media_apps(&state.config_home, &state.data_home).await {
                    apps = list;
                }
                apps_read = Some(Instant::now());
            }
            let Some(profile) = focused_class()
                .await
                .and_then(|class| profile_for(&class, &apps))
            else {
                held = None;
                continue;
            };
            let Some(key) = key_for(&profile, button) else {
                continue;
            };
            tap(key).await;
            held = repeats(button).then(|| (button, key, Instant::now() + REPEAT_DELAY));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MediaApp, MediaKind};

    fn app(id: &str, class: &str, remote_keys: bool) -> MediaApp {
        MediaApp {
            id: id.into(),
            name: id.into(),
            launch_cmd: id.into(),
            icon: None,
            kind: MediaKind::App,
            url: None,
            drm: false,
            window_class: Some(class.into()),
            remote_keys,
        }
    }

    #[test]
    fn maps_buttons_per_app() {
        assert_eq!(key_for("youtube", "cross"), Some("Return"));
        assert_eq!(key_for("youtube", "circle"), Some("Escape"));
        assert_eq!(key_for("mpv", "circle"), Some("q"));
        assert_eq!(key_for("mpv", "left"), Some("Left"));
        assert_eq!(key_for("vlc", "r1"), Some("n"));
        assert_eq!(key_for("vlc", "circle"), Some("ctrl+q"));
        assert_eq!(wtype_args("Return"), ["-k", "Return"]);
        assert_eq!(wtype_args("ctrl+q"), ["-M", "ctrl", "-k", "q", "-m", "ctrl"]);
        assert_eq!(key_for("spotify", "l2"), None);
        assert!(repeats("down") && !repeats("cross"));
    }

    #[test]
    fn finds_the_focused_media_app() {
        let apps = [
            app("youtube", "consoleplus-youtube", true),
            app("kodi", "Kodi", false),
            app("spotify", "spotify", true),
        ];
        assert_eq!(
            profile_for("consoleplus-youtube", &apps).as_deref(),
            Some("youtube")
        );
        assert_eq!(profile_for("Spotify", &apps).as_deref(), Some("spotify"));
        assert_eq!(profile_for("mpv", &apps).as_deref(), Some("mpv"));
        // Kodi reads controllers itself.
        assert_eq!(profile_for("Kodi", &apps), None);
        assert_eq!(profile_for("firefox", &apps), None);
    }
}
