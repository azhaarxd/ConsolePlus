//! Desktop mode, inside the Console+ session: the account's own Hyprland setup (binds, look,
//! bar, wallpaper and the rest of its startup apps) without leaving the session. Returning puts
//! the console back as it was.
//!
//! Entering writes a runtime marker and reloads Hyprland. session.lua sees the marker and runs
//! desktop-mode.lua, which loads the account's hyprland.lua with its startup commands held back:
//! `hl.exec_cmd` and `hyprland.start` handlers only record what they would run (and `hl.env`
//! what it sets), into a capture file. Console+ then starts the commands the user keeps on,
//! each in a scope under consoleplus-desktop.slice, so returning stops them all at once.
//!
//! Nothing in ~/.config/hypr is written.

use crate::{
    model::{DeckError, Result},
    AppState,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tauri::{AppHandle, Manager, State};
use tokio::sync::Mutex;

const SLICE: &str = "consoleplus-desktop.slice";
static BUSY: Mutex<()> = Mutex::const_new(());

/// Startup commands that the Console+ session already provides, or that would start Console+
/// a second time: off unless the user turns them on.
const OFF_BY_DEFAULT: [&str; 7] = [
    "consoleplus",
    "gnome-keyring",
    "hypridle",
    "dbus-update-activation-environment",
    "polkit",
    "xdg-desktop-portal",
    "hyprlock",
];

/// The script session.lua runs while the marker exists.
const SCRIPT: &str = r#"-- Written by Console+ for desktop mode; replaced each time desktop mode starts.
-- Loads this account's Hyprland config with its startup commands held back: Console+ starts
-- the ones kept on (Settings > Modes), so returning to the console can stop them.
local config = os.getenv("XDG_CONFIG_HOME") or ((os.getenv("HOME") or "") .. "/.config")
local hypr = config .. "/hypr"
local runtime = os.getenv("XDG_RUNTIME_DIR")
local lines = {}

local function escape(value)
    return (tostring(value):gsub("\\", "\\\\"):gsub("\n", "\\n"):gsub("\t", "\\t"))
end

local real = hl
local proxy = setmetatable({}, { __index = real })
proxy.exec_cmd = function(command)
    lines[#lines + 1] = "exec\t" .. escape(command)
end
proxy.env = function(name, value, ...)
    lines[#lines + 1] = "env\t" .. escape(name) .. "\t" .. escape(value)
    return real.env(name, value, ...)
end
proxy.on = function(event, handler, ...)
    if event == "hyprland.start" then
        local ok, err = pcall(handler)
        if not ok then lines[#lines + 1] = "error\t" .. escape(err) end
        return
    end
    return real.on(event, handler, ...)
end

local saved_path = package.path
package.path = hypr .. "/?.lua;" .. hypr .. "/?/init.lua;" .. package.path
local loaded_before = {}
for name in pairs(package.loaded) do loaded_before[name] = true end

hl = proxy
local ok, err = pcall(dofile, hypr .. "/hyprland.lua")
hl = real

-- Forget the account's modules, so the next load runs them again.
for name in pairs(package.loaded) do
    if not loaded_before[name] then package.loaded[name] = nil end
end
package.path = saved_path
if not ok then lines[#lines + 1] = "error\t" .. escape(err) end

if runtime then
    local file = io.open(runtime .. "/consoleplus/desktop-capture.txt", "w")
    if file then
        file:write(table.concat(lines, "\n"), "\n")
        file:close()
    end
end
"#;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    pub command: String,
    pub enabled: bool,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    #[serde(default)]
    components: Vec<Component>,
}

#[derive(Default, Debug, PartialEq)]
struct Capture {
    commands: Vec<String>,
    env: Vec<(String, String)>,
    errors: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopModeState {
    /// In the Console+ session, with a Lua Hyprland config to load.
    available: bool,
    active: bool,
    components: Vec<Component>,
    /// Why it isn't available, for Settings.
    reason: Option<String>,
}

fn runtime_dir() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    runtime.is_absolute().then(|| runtime.join("consoleplus"))
}

fn marker() -> Option<PathBuf> {
    runtime_dir().map(|dir| dir.join("desktop-mode"))
}

fn capture_path() -> Option<PathBuf> {
    runtime_dir().map(|dir| dir.join("desktop-capture.txt"))
}

/// Desktop mode is on (boxes then behave as on an ordinary desktop).
pub fn active() -> bool {
    marker().is_some_and(|path| path.exists())
}

fn user_config(config_home: &Path) -> PathBuf {
    config_home.join("hypr/hyprland.lua")
}

fn saved_path(config_home: &Path) -> PathBuf {
    config_home.join("consoleplus/desktop-mode.json")
}

async fn load(config_home: &Path) -> Saved {
    tokio::fs::read(saved_path(config_home))
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

async fn save(config_home: &Path, saved: &Saved) -> Result<()> {
    let path = saved_path(config_home);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let temporary = path.with_extension("json.tmp");
    tokio::fs::write(&temporary, serde_json::to_vec_pretty(saved)?).await?;
    tokio::fs::rename(temporary, path).await?;
    Ok(())
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn parse_capture(text: &str) -> Capture {
    let mut capture = Capture::default();
    for line in text.lines() {
        let mut fields = line.splitn(3, '\t');
        match (fields.next(), fields.next(), fields.next()) {
            (Some("exec"), Some(command), None) => {
                let command = unescape(command).trim().to_owned();
                if !command.is_empty() && !capture.commands.contains(&command) {
                    capture.commands.push(command);
                }
            }
            (Some("env"), Some(name), Some(value)) => {
                capture.env.push((unescape(name), unescape(value)));
            }
            (Some("error"), Some(message), rest) => {
                let message = match rest {
                    Some(more) => format!("{message}\t{more}"),
                    None => message.to_owned(),
                };
                capture.errors.push(unescape(&message));
            }
            _ => (),
        }
    }
    capture
}

fn off_by_default(command: &str) -> bool {
    OFF_BY_DEFAULT
        .iter()
        .any(|pattern| command.contains(pattern))
}

/// The saved list follows the config: commands it no longer has go, new ones arrive on
/// (unless the session already provides them), and the user's choices stay.
fn merge(saved: &[Component], found: &[String]) -> Vec<Component> {
    found
        .iter()
        .map(|command| {
            saved
                .iter()
                .find(|component| &component.command == command)
                .cloned()
                .unwrap_or_else(|| Component {
                    command: command.clone(),
                    enabled: !off_by_default(command),
                })
        })
        .collect()
}

/// The environment for desktop components: Console+'s own, as the user's desktop would have
/// it, plus what the config sets with `hl.env`.
fn component_environment(
    base: impl Iterator<Item = (String, String)>,
    captured: &[(String, String)],
) -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = base.collect();
    env.remove("CONSOLEPLUS_LOGIN_MODE");
    // The dark look session.lua gives boxed apps isn't the desktop's own.
    if env.remove("CONSOLEPLUS_SET_DARK").is_some() {
        env.remove("GTK_THEME");
        env.remove("ADW_DEBUG_COLOR_SCHEME");
    }
    env.insert("XDG_CURRENT_DESKTOP".into(), "Hyprland".into());
    for (name, value) in captured {
        env.insert(name.clone(), value.clone());
    }
    env
}

async fn run(program: &str, args: &[&str]) -> Result<String> {
    let out = tokio::time::timeout(
        Duration::from_secs(10),
        tokio::process::Command::new(program)
            .args(args)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| DeckError::new("desktopMode", format!("{program} didn't answer.")))??;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(DeckError::new(
            "desktopMode",
            format!(
                "{program} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ))
    }
}

fn start_component(command: &str, env: &BTreeMap<String, String>) {
    let spawned = tokio::process::Command::new("systemd-run")
        .args([
            "--user",
            "--scope",
            "--quiet",
            "--collect",
            &format!("--slice={SLICE}"),
            "--",
            "/bin/sh",
            "-c",
            command,
        ])
        .env_clear()
        .envs(env)
        .current_dir(env.get("HOME").map_or("/", String::as_str))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match spawned {
        // Reaped when it ends; stopping the slice ends it.
        Ok(mut child) => {
            tauri::async_runtime::spawn(async move {
                let _ = child.wait().await;
            });
        }
        Err(error) => eprintln!("Console+: desktop mode: starting {command}: {error}"),
    }
}

fn unavailable_reason(config_home: &Path) -> Option<String> {
    if !crate::is_console_session() {
        return Some("Desktop mode is part of the Console+ session.".into());
    }
    if !user_config(config_home).is_file() {
        return Some("Desktop mode loads ~/.config/hypr/hyprland.lua, which isn't there.".into());
    }
    None
}

#[tauri::command]
pub async fn desktop_mode_state(state: State<'_, AppState>) -> Result<DesktopModeState> {
    let reason = unavailable_reason(&state.config_home);
    Ok(DesktopModeState {
        available: reason.is_none(),
        active: active(),
        components: load(&state.config_home).await.components,
        reason,
    })
}

#[tauri::command]
pub async fn set_desktop_component(
    state: State<'_, AppState>,
    command: String,
    enabled: bool,
) -> Result<Vec<Component>> {
    crate::ensure_unlocked(&state)?;
    let _busy = BUSY.lock().await;
    let mut saved = load(&state.config_home).await;
    let component = saved
        .components
        .iter_mut()
        .find(|component| component.command == command)
        .ok_or_else(|| DeckError::new("desktopMode", "That startup app is no longer listed."))?;
    component.enabled = enabled;
    save(&state.config_home, &saved).await?;
    Ok(saved.components)
}

#[tauri::command]
pub async fn enter_desktop_mode(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    if let Some(reason) = unavailable_reason(&state.config_home) {
        return Err(DeckError::new("desktopMode", reason));
    }
    if state.running.lock().await.is_some() {
        return Err(DeckError::new(
            "gameRunning",
            "Close the game before switching to desktop mode.",
        ));
    }
    let _busy = BUSY.lock().await;
    let (Some(dir), Some(marker), Some(capture)) = (runtime_dir(), marker(), capture_path()) else {
        return Err(DeckError::new("desktopMode", "No runtime directory."));
    };
    let script = state.config_home.join("consoleplus/desktop-mode.lua");
    if let Some(parent) = script.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&script, SCRIPT).await?;
    tokio::fs::create_dir_all(&dir).await?;
    let _ = tokio::fs::remove_file(&capture).await;
    tokio::fs::write(&marker, b"").await?;

    let applied = async {
        run("hyprctl", &["reload"]).await?;
        for _ in 0..40 {
            if let Ok(text) = tokio::fs::read_to_string(&capture).await {
                return Ok(parse_capture(&text));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err(DeckError::new(
            "desktopMode",
            "Hyprland didn't load the desktop config. Is the Console+ session up to date?",
        ))
    }
    .await;
    let capture = match applied {
        Ok(capture) => capture,
        Err(error) => {
            let _ = tokio::fs::remove_file(&marker).await;
            let _ = run("hyprctl", &["reload"]).await;
            return Err(error);
        }
    };
    for message in &capture.errors {
        eprintln!("Console+: desktop mode: the Hyprland config reported: {message}");
    }

    let mut saved = load(&state.config_home).await;
    saved.components = merge(&saved.components, &capture.commands);
    save(&state.config_home, &saved).await?;
    let env = component_environment(std::env::vars(), &capture.env);
    for component in saved
        .components
        .iter()
        .filter(|component| component.enabled)
    {
        start_component(&component.command, &env);
    }

    crate::hide_window(&app, &state)?;
    crate::emit(&app, "desktop:mode", true);
    Ok(())
}

#[tauri::command]
pub async fn exit_desktop_mode(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    let _busy = BUSY.lock().await;
    leave(&app).await
}

async fn leave(app: &AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let _ = run("systemctl", &["--user", "stop", SLICE]).await;
    if let Some(marker) = marker() {
        let _ = tokio::fs::remove_file(marker).await;
    }
    if let Some(capture) = capture_path() {
        let _ = tokio::fs::remove_file(capture).await;
    }
    run("hyprctl", &["reload"]).await?;
    crate::show_window(app, &state, true).await?;
    crate::emit(app, "desktop:mode", false);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_capture() {
        let text = "env\tqsConfig\tend4-pC\nexec\tqs -c $qsConfig\nexec\thypridle\nexec\tqs -c $qsConfig\nexec\tsh -c 'a\\tb'\nerror\tcustom/x.lua:3: oops\n\n";
        let capture = parse_capture(text);
        assert_eq!(
            capture.commands,
            ["qs -c $qsConfig", "hypridle", "sh -c 'a\tb'"]
        );
        assert_eq!(capture.env, [("qsConfig".to_owned(), "end4-pC".to_owned())]);
        assert_eq!(capture.errors, ["custom/x.lua:3: oops"]);
        assert_eq!(unescape("a\\\\n\\n"), "a\\n\n");
    }

    #[test]
    fn merges_keeping_choices() {
        let saved = vec![
            Component {
                command: "qs -c $qsConfig".into(),
                enabled: false,
            },
            Component {
                command: "old-thing".into(),
                enabled: true,
            },
        ];
        let found = [
            "qs -c $qsConfig".to_owned(),
            "hypridle".to_owned(),
            "$HOME/.local/bin/consoleplus --background".to_owned(),
            "easyeffects --hide-window --service-mode".to_owned(),
        ];
        let merged = merge(&saved, &found);
        assert_eq!(
            merged
                .iter()
                .map(|c| (c.command.as_str(), c.enabled))
                .collect::<Vec<_>>(),
            [
                ("qs -c $qsConfig", false),
                ("hypridle", false),
                ("$HOME/.local/bin/consoleplus --background", false),
                ("easyeffects --hide-window --service-mode", true),
            ]
        );
    }

    #[test]
    fn component_environment_is_the_desktops() {
        let base = [
            ("HOME", "/home/u"),
            ("CONSOLEPLUS_LOGIN_MODE", "console"),
            ("CONSOLEPLUS_SET_DARK", "1"),
            ("GTK_THEME", "Adwaita:dark"),
            ("XDG_CURRENT_DESKTOP", "ConsolePlus:Hyprland"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()));
        let env = component_environment(base.into_iter(), &[("qsConfig".into(), "end4-pC".into())]);
        assert_eq!(env["XDG_CURRENT_DESKTOP"], "Hyprland");
        assert_eq!(env["qsConfig"], "end4-pC");
        assert!(!env.contains_key("GTK_THEME") && !env.contains_key("CONSOLEPLUS_LOGIN_MODE"));
        // A theme the account set itself (no marker) stays.
        let env = component_environment(
            [("GTK_THEME".to_owned(), "Nord".to_owned())].into_iter(),
            &[],
        );
        assert_eq!(env["GTK_THEME"], "Nord");
    }

    #[test]
    fn script_is_what_session_lua_runs() {
        assert!(SCRIPT.contains("pcall(dofile, hypr .. \"/hyprland.lua\")"));
        assert!(SCRIPT.contains("/consoleplus/desktop-capture.txt"));
    }
}
