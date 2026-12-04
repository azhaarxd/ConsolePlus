use crate::{
    model::{DeckError, Result},
    system, AppState,
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tauri::{AppHandle, Manager, State};

fn error(message: impl Into<String>) -> DeckError {
    DeckError::new("desktop", message)
}

#[derive(Deserialize, Serialize)]
pub struct DesktopApp {
    id: String,
    name: String,
}

const GIO_LIST: &str = r#"
from gi.repository import Gio
import json
apps = {}
for app in Gio.AppInfo.get_all():
    desktop_id = app.get_id()
    if desktop_id and desktop_id.endswith(".desktop") and app.should_show() and desktop_id != "consoleplus.desktop":
        apps[desktop_id] = {"id": desktop_id, "name": app.get_display_name()}
print(json.dumps(sorted(apps.values(), key=lambda app: app["name"].casefold())))
"#;

#[tauri::command]
pub async fn desktop_apps() -> Result<Vec<DesktopApp>> {
    let output = system::output("/usr/bin/python3", &["-c", GIO_LIST]).await?;
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[tauri::command]
pub async fn launch_desktop_app(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    if !desktop_apps().await?.iter().any(|app| app.id == id) {
        return Err(error("This desktop app is unavailable."));
    }
    let _guard = state.running.lock().await;
    // GTK can pass its streams to the launched app. Close them so launch
    // completion is tied to gtk-launch's exit, even for a long-lived app.
    let status = tokio::time::timeout(
        std::time::Duration::from_secs(8),
        tokio::process::Command::new("gtk-launch")
            .args(["--", &id])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .status(),
    )
    .await
    .map_err(|_| error("Desktop app launch timed out."))??;
    if !status.success() {
        return Err(error(format!("GTK could not launch {id} ({status}).")));
    }
    // Leave the game unit alive and release shell input to the desktop app.
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        crate::compositor::reset_hyprland_overlay(&state).await?;
    }
    crate::hide_window(&app, &state)?;
    crate::emit(&app, "game:overlay", false);
    Ok(())
}

#[derive(Deserialize, Serialize)]
pub struct DesktopWindow {
    address: String,
    title: String,
    class: String,
    pid: i64,
    mapped: bool,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    xwayland: bool,
}

#[tauri::command]
pub async fn desktop_windows() -> Result<Vec<DesktopWindow>> {
    let output = system::output("hyprctl", &["-j", "clients"]).await?;
    let mut windows: Vec<DesktopWindow> = serde_json::from_slice(&output.stdout)?;
    windows.retain(|window| {
        window.pid > 0
            && window.pid != i64::from(std::process::id())
            && window.mapped
            && !window.hidden
            && crate::compositor::valid_hypr_address(&window.address)
    });
    Ok(windows)
}

#[tauri::command]
pub async fn switch_desktop_window(
    app: AppHandle,
    state: State<'_, AppState>,
    address: String,
) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    if !desktop_windows()
        .await?
        .iter()
        .any(|window| window.address == address)
    {
        return Err(error("This window has closed."));
    }
    let _guard = state.running.lock().await;
    crate::compositor::reset_hyprland_overlay(&state).await?;
    crate::hide_window(&app, &state)?;
    if let Err(err) = crate::compositor::focus_client(&address).await {
        let _ = crate::show_window(&app, &state, true).await;
        return Err(err);
    }
    crate::emit(&app, "game:overlay", false);
    Ok(())
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    name: String,
    description: String,
    width: u32,
    height: u32,
    refresh_rate: f64,
    x: i32,
    y: i32,
    scale: f64,
    #[serde(default)]
    available_modes: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct DisplayChange {
    name: String,
    mode: String,
    x: i32,
    y: i32,
    scale: f64,
}

#[derive(Default)]
pub struct DisplayState {
    pending: Option<(u64, DisplayChange)>,
    serial: u64,
}

#[tauri::command]
pub async fn displays() -> Result<Vec<Display>> {
    let output = system::output("hyprctl", &["-j", "monitors", "all"]).await?;
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn mode_parts(mode: &str) -> Option<(u32, u32, f64)> {
    let (size, rate) = mode.strip_suffix("Hz").unwrap_or(mode).split_once('@')?;
    let (width, height) = size.split_once('x')?;
    let rate: f64 = rate.parse().ok()?;
    rate.is_finite()
        .then_some((width.parse().ok()?, height.parse().ok()?, rate))
}

fn display_directory() -> Result<PathBuf> {
    let signature = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .map_err(|_| error("Hyprland is unavailable."))?;
    if signature.is_empty()
        || !signature
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(error("The Hyprland instance signature is invalid."));
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| error("The session runtime directory is unavailable."))?;
    Ok(PathBuf::from(runtime).join("hypr").join(signature))
}

async fn reload_displays() -> Result<()> {
    let output = system::output("hyprctl", &["reload"]).await?;
    if output.stdout.trim_ascii() != b"ok" {
        return Err(error("Hyprland rejected the display rules."));
    }
    let errors = system::output("hyprctl", &["configerrors"]).await?;
    if !errors.stdout.trim_ascii().is_empty() {
        return Err(error("Hyprland reported a configuration error."));
    }
    Ok(())
}

async fn write_preview(directory: &Path, change: &DisplayChange) -> Result<()> {
    let name = &change.name;
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(error("Invalid display connector."));
    }
    let (w, h, hz) = mode_parts(&change.mode).ok_or_else(|| error("Invalid display mode."))?;
    let confirmed = match tokio::fs::read_to_string(directory.join("consoleplus-displays.lua")).await {
        Ok(data) => data,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(cause) => return Err(cause.into()),
    };
    let prefix = format!("hl.monitor({{ output = \"{name}\",");
    let mut rules: String = confirmed
        .lines()
        .filter(|line| !line.starts_with(&prefix))
        .map(|line| format!("{line}\n"))
        .collect();
    let DisplayChange { x, y, scale, .. } = change;
    rules.push_str(&format!(
        "{prefix} mode = \"{w}x{h}@{hz}\", position = \"{x}x{y}\", scale = {scale} }})\n"
    ));
    let temporary = directory.join("consoleplus-displays.tmp");
    tokio::fs::write(&temporary, rules).await?;
    tokio::fs::rename(temporary, directory.join("consoleplus-displays-preview.lua")).await?;
    reload_displays().await
}

async fn clear_preview() -> Result<()> {
    let preview = display_directory()?.join("consoleplus-displays-preview.lua");
    match tokio::fs::remove_file(preview).await {
        Ok(()) => reload_displays().await,
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(cause.into()),
    }
}

pub async fn recover_display_preview() -> Result<()> {
    if crate::is_console_session() {
        clear_preview().await?;
    }
    Ok(())
}

async fn verified(change: &DisplayChange) -> Result<()> {
    let (width, height, rate) =
        mode_parts(&change.mode).ok_or_else(|| error("Invalid display mode."))?;
    for _ in 0..12 {
        if displays().await?.iter().any(|display| {
            display.name == change.name
                && display.width == width
                && display.height == height
                && (display.refresh_rate - rate).abs() < 0.15
                && (display.scale - change.scale).abs() < 0.01
                && display.x == change.x
                && display.y == change.y
        }) {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(error(
        "The display did not report the requested mode and placement.",
    ))
}

#[tauri::command]
pub async fn preview_display(
    app: AppHandle,
    state: State<'_, AppState>,
    change: DisplayChange,
) -> Result<u64> {
    crate::ensure_unlocked(&state)?;
    if !crate::is_console_session() {
        return Err(error(
            "Display changes are available in the dedicated Console+ session.",
        ));
    }
    let mut session = state.display.lock().await;
    if session.pending.is_some() {
        return Err(error("Finish the current display preview first."));
    }
    let old = displays()
        .await?
        .into_iter()
        .find(|display| display.name == change.name)
        .ok_or_else(|| error("The display disconnected."))?;
    if !old.available_modes.iter().any(|mode| mode == &change.mode)
        || !(0.5..=4.0).contains(&change.scale)
        || change.x.abs_diff(0) > 32000
        || change.y.abs_diff(0) > 32000
    {
        return Err(error(
            "Select an advertised mode, a scale from 0.5 to 4, and a valid position.",
        ));
    }
    let directory = display_directory()?;
    let applied = match write_preview(&directory, &change).await {
        Ok(()) => verified(&change).await,
        Err(cause) => Err(cause),
    };
    if let Err(cause) = applied {
        clear_preview().await?;
        return Err(cause);
    }
    session.serial += 1;
    let ticket = session.serial;
    session.pending = Some((ticket, change));
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
        let state = app.state::<AppState>();
        let mut session = state.display.lock().await;
        if session
            .pending
            .as_ref()
            .is_some_and(|(serial, _)| *serial == ticket)
        {
            session.pending = None;
            let message = match clear_preview().await {
                Ok(()) => "Display preview expired. Restored the previous mode.".to_owned(),
                Err(error) => format!("Display restore failed: {error}"),
            };
            crate::emit(&app, "display:expired", message);
        }
    });
    Ok(ticket)
}

#[tauri::command]
pub async fn finish_display(
    state: State<'_, AppState>,
    ticket: u64,
    keep: bool,
) -> Result<Vec<Display>> {
    crate::ensure_unlocked(&state)?;
    let mut session = state.display.lock().await;
    if !session
        .pending
        .as_ref()
        .is_some_and(|(serial, _)| *serial == ticket)
    {
        return Err(error("The preview already expired."));
    }
    if keep {
        let (_, change) = session.pending.as_ref().unwrap();
        verified(change).await?;
        let directory = display_directory()?;
        tokio::fs::rename(
            directory.join("consoleplus-displays-preview.lua"),
            directory.join("consoleplus-displays.lua"),
        )
        .await?;
    } else {
        clear_preview().await?;
    }
    session.pending = None;
    displays().await
}
