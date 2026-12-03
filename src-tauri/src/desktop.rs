use crate::{
    model::{DeckError, Result},
    system, AppState,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

fn error(message: impl Into<String>) -> DeckError {
    DeckError::new("desktop", message)
}

/// An installed desktop app, as the Apps tab shows it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopApp {
    id: String,
    name: String,
    description: Option<String>,
    keywords: Vec<String>,
    /// The Apps tab section: internet, media, games, creative, productivity or utilities.
    group: &'static str,
    /// A `consoleplus-icon:` URL, when an icon file was found.
    icon: Option<String>,
    /// `StartupWMClass`, for matching the app's windows.
    wm_class: Option<String>,
}

#[derive(Deserialize)]
struct ListedApp {
    id: String,
    name: String,
    #[serde(default)]
    comment: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    icon: Option<PathBuf>,
    #[serde(default)]
    wm_class: Option<String>,
}

/// Icon files found for listed apps, by app ID. The `consoleplus-icon:` scheme serves only these.
#[derive(Default)]
pub struct AppIcons(std::sync::Mutex<std::collections::HashMap<String, PathBuf>>);

// Lists visible apps that open a window of their own (terminal-only apps are left out), with
// an icon file resolved through the icon themes in $XDG_DATA_DIRS.
const GIO_LIST: &str = r#"
import json, os
from gi.repository import Gio
bases = []
for base in [os.path.expanduser("~/.local/share")] + os.environ.get("XDG_DATA_DIRS", "/usr/local/share:/usr/share").split(":"):
    if base and base not in bases:
        bases.append(base)
sizes = ["scalable", "512x512", "256x256", "192x192", "128x128", "96x96", "64x64", "48x48"]
themes = ["hicolor", "Papirus", "Adwaita", "breeze"]
def icon_path(icon):
    if isinstance(icon, Gio.FileIcon):
        path = icon.get_file().get_path()
        return path if path and os.path.isfile(path) else None
    if not isinstance(icon, Gio.ThemedIcon):
        return None
    for name in icon.get_names():
        if os.path.isabs(name):
            if os.path.isfile(name):
                return name
            continue
        for base in bases:
            for theme in themes:
                for size in sizes:
                    for ext in ("svg", "png"):
                        path = f"{base}/icons/{theme}/{size}/apps/{name}.{ext}"
                        if os.path.isfile(path):
                            return path
            for ext in ("svg", "png"):
                path = f"{base}/pixmaps/{name}.{ext}"
                if os.path.isfile(path):
                    return path
    return None
apps = {}
for app in Gio.AppInfo.get_all():
    desktop_id = app.get_id()
    if not desktop_id or not desktop_id.endswith(".desktop") or not app.should_show():
        continue
    if desktop_id in ("consoleplus.desktop", "com.consoleplus.launcher.desktop"):
        continue
    if isinstance(app, Gio.DesktopAppInfo) and app.get_boolean("Terminal"):
        continue
    info = app if isinstance(app, Gio.DesktopAppInfo) else None
    apps[desktop_id] = {
        "id": desktop_id,
        "name": app.get_display_name(),
        "comment": app.get_description(),
        "categories": [c for c in (info.get_categories() or "").split(";") if c] if info else [],
        "keywords": list(info.get_keywords() or []) if info else [],
        "icon": icon_path(app.get_icon()),
        "wm_class": info.get_startup_wm_class() if info else None,
    }
print(json.dumps(sorted(apps.values(), key=lambda app: app["name"].casefold())))
"#;

/// The Apps tab section for a set of freedesktop categories.
fn group(categories: &[String]) -> &'static str {
    let has = |names: &[&str]| categories.iter().any(|c| names.contains(&c.as_str()));
    if has(&["Game"]) {
        "games"
    } else if has(&["WebBrowser", "Network", "Email", "Chat", "InstantMessaging"]) {
        "internet"
    } else if has(&["AudioVideo", "Audio", "Video", "Player", "Music", "TV"]) {
        "media"
    } else if has(&["Graphics", "Photography", "2DGraphics", "3DGraphics", "VectorGraphics"]) {
        "creative"
    } else if has(&["Office", "Development", "Education", "Science", "TextEditor", "IDE"]) {
        "productivity"
    } else {
        "utilities"
    }
}

fn icon_url(id: &str) -> String {
    format!(
        "consoleplus-icon://localhost/{}",
        percent_encoding::utf8_percent_encode(id, percent_encoding::NON_ALPHANUMERIC)
    )
}

async fn list_apps() -> Result<Vec<ListedApp>> {
    let output = system::output("/usr/bin/python3", &["-c", GIO_LIST]).await?;
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[tauri::command]
pub async fn desktop_apps(state: State<'_, AppState>) -> Result<Vec<DesktopApp>> {
    let listed = list_apps().await?;
    let mut icons = state.app_icons.0.lock().unwrap();
    icons.clear();
    Ok(listed
        .into_iter()
        .map(|app| {
            let icon = app.icon.map(|path| {
                icons.insert(app.id.clone(), path);
                icon_url(&app.id)
            });
            DesktopApp {
                group: group(&app.categories),
                id: app.id,
                name: app.name,
                description: app.comment.filter(|text| !text.trim().is_empty()),
                keywords: app.keywords,
                icon,
                wm_class: app.wm_class.filter(|class| !class.is_empty()),
            }
        })
        .collect())
}

/// Answers a `consoleplus-icon://localhost/<app id>` request with that app's icon file.
pub fn icon_response(icons: &AppIcons, path: &str) -> tauri::http::Response<Vec<u8>> {
    let id = percent_encoding::percent_decode_str(path.trim_start_matches('/'))
        .decode_utf8_lossy()
        .into_owned();
    let file = icons.0.lock().unwrap().get(&id).cloned();
    let body = file.as_deref().and_then(|file| std::fs::read(file).ok());
    let builder = tauri::http::Response::builder();
    match (file, body) {
        (Some(file), Some(body)) => {
            let kind = match file.extension().and_then(|ext| ext.to_str()) {
                Some("svg") => "image/svg+xml",
                Some("png") => "image/png",
                _ => "application/octet-stream",
            };
            builder
                .header("Content-Type", kind)
                .header("Cache-Control", "max-age=3600")
                .body(body)
        }
        _ => builder.status(404).body(Vec::new()),
    }
    .unwrap_or_default()
}

#[tauri::command]
pub async fn launch_desktop_app(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    layout: Option<crate::boxes::Layout>,
) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    let listed = list_apps()
        .await?
        .into_iter()
        .find(|app| app.id == id)
        .ok_or_else(|| error("This desktop app is unavailable."))?;
    let on_hyprland = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
    let before = if on_hyprland {
        crate::platform::windows::addresses().await
    } else {
        Default::default()
    };
    let unit = {
        let _guard = state.running.lock().await;
        // gtk-launch runs the entry's Exec line as its child, and GLib leaves that child in
        // the unit's cgroup, so the unit lasts exactly as long as the app.
        let unit = crate::launch::launch_app_unit(&["gtk-launch".into(), "--".into(), id.clone()]).await?;
        if on_hyprland {
            crate::compositor::reset_hyprland_overlay(&state).await?;
        }
        unit
    };
    crate::emit(&app, "game:overlay", false);
    if !on_hyprland {
        // Boxes need Hyprland to place windows; elsewhere the app opens as usual.
        return crate::hide_window(&app, &state);
    }
    let icon = listed.icon.map(|path| {
        state.app_icons.0.lock().unwrap().insert(id.clone(), path);
        icon_url(&id)
    });
    crate::boxes::open(
        &app,
        unit,
        id,
        listed.name,
        icon,
        listed.wm_class,
        before,
        layout.unwrap_or_default(),
    )
    .await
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

#[cfg(test)]
mod tests {
    use super::*;

    fn cats(list: &str) -> Vec<String> {
        list.split(';').filter(|c| !c.is_empty()).map(String::from).collect()
    }

    #[test]
    fn groups_apps_by_category() {
        assert_eq!(group(&cats("Game;PackageManager;")), "games");
        assert_eq!(group(&cats("Network;WebBrowser;")), "internet");
        assert_eq!(group(&cats("GTK;Audio;AudioVideo;")), "media");
        assert_eq!(group(&cats("Graphics;2DGraphics;")), "creative");
        assert_eq!(group(&cats("Office;WordProcessor;")), "productivity");
        assert_eq!(group(&cats("System;Monitor;")), "utilities");
        assert_eq!(group(&[]), "utilities");
    }

    #[test]
    fn serves_only_listed_icons() {
        let tmp = tempfile::tempdir().unwrap();
        let svg = tmp.path().join("app.svg");
        std::fs::write(&svg, "<svg/>").unwrap();
        let icons = AppIcons::default();
        icons.0.lock().unwrap().insert("org.app.Id.desktop".into(), svg);
        let url = icon_url("org.app.Id.desktop");
        let path = url.strip_prefix("consoleplus-icon://localhost").unwrap();
        let found = icon_response(&icons, path);
        assert_eq!(found.status(), 200);
        assert_eq!(found.headers()["Content-Type"], "image/svg+xml");
        assert_eq!(found.body(), b"<svg/>");
        assert_eq!(icon_response(&icons, "/..%2F..%2Fetc%2Fpasswd").status(), 404);
        assert_eq!(icon_response(&icons, "/other.desktop").status(), 404);
    }
}
