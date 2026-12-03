use crate::{
    model::{DeckError, Result},
    system, AppState,
};
use std::time::Duration;

#[derive(serde::Deserialize)]
struct HyprIntOption {
    int: Option<i64>,
}

#[derive(serde::Deserialize)]
struct HyprClient {
    address: String,
    pid: i64,
    #[serde(default)]
    floating: bool,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    fullscreen: i32,
    #[serde(default)]
    monitor: i64,
}

#[derive(serde::Deserialize)]
struct HyprMonitor {
    id: i64,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    #[serde(default = "default_scale")]
    scale: f64,
    #[serde(default)]
    focused: bool,
}

fn default_scale() -> f64 {
    1.0
}

pub(crate) fn valid_hypr_address(address: &str) -> bool {
    address
        .strip_prefix("0x")
        .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

async fn hypr_dispatch(lua: &str, fallback_cmd: &str, fallback_arg: &str) {
    let response = system::output("hyprctl", &["dispatch", lua]).await;
    if !response.is_ok_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "ok") {
        let _ = system::output("hyprctl", &["dispatch", fallback_cmd, fallback_arg]).await;
    }
}

pub(crate) async fn suppress_hyprland_unfullscreen(state: &AppState) {
    let already_saved = state
        .saved_focus_under_fs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some();
    if !already_saved {
        if let Ok(out) = system::output(
            "hyprctl",
            &["-j", "getoption", "misc:on_focus_under_fullscreen"],
        )
        .await
        {
            if let Ok(parsed) = serde_json::from_slice::<HyprIntOption>(&out.stdout) {
                if let Some(val) = parsed.int {
                    *state
                        .saved_focus_under_fs
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = Some(val);
                }
            }
        }
    }
    if state.saved_focus_under_fs.lock().unwrap().is_some() {
        set_focus_under_fullscreen(0).await;
    }
}

async fn set_focus_under_fullscreen(value: i64) {
    let lua = format!("hl.config({{ misc = {{ on_focus_under_fullscreen = {value} }} }})");
    let output = system::output("hyprctl", &["eval", &lua]).await;
    if !output.is_ok_and(|output| output.stdout.trim_ascii() == b"ok") {
        let _ = system::output(
            "hyprctl",
            &[
                "keyword",
                "misc:on_focus_under_fullscreen",
                &value.to_string(),
            ],
        )
        .await;
    }
}

pub(crate) async fn restore_hyprland_unfullscreen(state: &AppState) {
    let saved = state
        .saved_focus_under_fs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(val) = saved {
        set_focus_under_fullscreen(val).await;
    }
}

pub(crate) async fn query_game_fullscreen_mode(state: &AppState) -> i32 {
    let Some(game_addr) = state.game_window.lock().unwrap().clone() else {
        return 0;
    };
    let Ok(raw) = system::output("hyprctl", &["-j", "clients"]).await else {
        return 0;
    };
    let Ok(clients) = serde_json::from_slice::<Vec<HyprClient>>(&raw.stdout) else {
        return 0;
    };
    clients
        .into_iter()
        .find(|c| c.address == game_addr)
        .map(|c| c.fullscreen)
        .unwrap_or(0)
}

async fn find_consoleplus_client() -> Result<Option<(HyprClient, Vec<HyprClient>)>> {
    for _ in 0..6 {
        let raw = system::output("hyprctl", &["-j", "clients"]).await?;
        let clients: Vec<HyprClient> = serde_json::from_slice(&raw.stdout)?;
        if let Some(pos) = clients
            .iter()
            .position(|c| c.pid == i64::from(std::process::id()) && valid_hypr_address(&c.address))
        {
            let mut rest = clients;
            let me = rest.swap_remove(pos);
            return Ok(Some((me, rest)));
        }
        tokio::time::sleep(Duration::from_millis(35)).await;
    }
    Ok(None)
}

pub(crate) async fn present_hyprland_overlay(state: &AppState, prior_game_fs: i32) -> Result<()> {
    let Some((me, others)) = find_consoleplus_client().await? else {
        return Err(DeckError::new(
            "window",
            "The Console+ overlay did not map.",
        ));
    };
    let selector = format!("address:{}", me.address);
    let game_addr = state
        .game_window
        .lock()
        .unwrap()
        .clone()
        .filter(|a| valid_hypr_address(a));
    let game_mon = game_addr
        .as_deref()
        .and_then(|addr| others.iter().find(|c| c.address == addr).map(|c| c.monitor));

    let monitors_raw = system::output("hyprctl", &["-j", "monitors"]).await?;
    let monitors: Vec<HyprMonitor> = serde_json::from_slice(&monitors_raw.stdout)?;
    let target_mon = game_mon
        .and_then(|id| monitors.iter().find(|m| m.id == id))
        .or_else(|| monitors.iter().find(|m| m.focused))
        .or_else(|| monitors.first());

    let (mx, my, mw, mh) = if let Some(mon) = target_mon {
        let scale = if mon.scale > 0.1 { mon.scale } else { 1.0 };
        let w = ((mon.width as f64) / scale).round().max(640.0) as i32;
        let h = ((mon.height as f64) / scale).round().max(480.0) as i32;
        (mon.x, mon.y, w, h)
    } else {
        (0, 0, 1920, 1080)
    };

    let game_addr_lua = game_addr.as_deref().unwrap_or("");
    let my_pid = std::process::id();
    let atomic_lua = format!(
        concat!(
            "function() ",
            "local me, game = nil, nil; ",
            "for _, w in ipairs(hl.get_windows()) do ",
            "if w.pid == {my_pid} then me = w end; ",
            "if \"{game_addr_lua}\" ~= \"\" and w.address == \"{game_addr_lua}\" then game = w end; ",
            "end; ",
            "if not me then return end; ",
            "local sel = \"address:\" .. me.address; ",
            "hl.dispatch(hl.dsp.window.float({{ action = \"set\", window = sel }})); ",
            "hl.dispatch(hl.dsp.window.resize({{ x = {mw}, y = {mh}, relative = false, window = sel }})); ",
            "hl.dispatch(hl.dsp.window.move({{ x = {mx}, y = {my}, relative = false, window = sel }})); ",
            "hl.dispatch(hl.dsp.window.pin({{ action = \"set\", window = sel }})); ",
            "if game and {prior_game_fs} > 0 and (game.fullscreen or 0) == 0 then ",
            "local mode = ({prior_game_fs} == 1) and \"maximized\" or \"fullscreen\"; ",
            "hl.dispatch(hl.dsp.window.fullscreen({{ mode = mode, action = \"set\", window = \"address:\" .. game.address }})); ",
            "end; ",
            "hl.dispatch(hl.dsp.focus({{ window = sel }})); ",
            "hl.dispatch(hl.dsp.window.alter_zorder({{ mode = \"top\", window = sel }})); ",
            "end"
        ),
        my_pid = my_pid,
        game_addr_lua = game_addr_lua,
        mw = mw,
        mh = mh,
        mx = mx,
        my = my,
        prior_game_fs = prior_game_fs,
    );

    let command = format!("({atomic_lua})()");
    let res = system::output("hyprctl", &["eval", &command]).await;
    if !res.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "ok") {
        // Fallback for hyprlang (non-Lua) Hyprland configurations
        if !me.floating {
            let _ = system::output("hyprctl", &["dispatch", "setfloating", &selector]).await;
        }
        let resize_arg = format!("exact {mw} {mh},{selector}");
        let move_arg = format!("exact {mx} {my},{selector}");
        let _ = system::output("hyprctl", &["dispatch", "resizewindowpixel", &resize_arg]).await;
        let _ = system::output("hyprctl", &["dispatch", "movewindowpixel", &move_arg]).await;
        if !me.pinned {
            let _ = system::output("hyprctl", &["dispatch", "pin", &selector]).await;
        }
        let _ = system::output("hyprctl", &["dispatch", "focuswindow", &selector]).await;
        let top_arg = format!("top,{selector}");
        let _ = system::output("hyprctl", &["dispatch", "alterzorder", &top_arg]).await;
    }
    focus_client(&me.address).await
}

pub(crate) async fn unpin_shell() -> Result<()> {
    if let Some((me, _)) = find_consoleplus_client().await? {
        if me.pinned {
            let selector = format!("address:{}", me.address);
            let lua =
                format!(r#"hl.dsp.window.pin({{ action = "unset", window = "{selector}" }})"#);
            hypr_dispatch(&lua, "pin", &selector).await;
        }
    }
    Ok(())
}

pub(crate) async fn reset_hyprland_overlay(state: &AppState) -> Result<()> {
    let unpin = unpin_shell().await;
    restore_hyprland_unfullscreen(state).await;
    unpin
}

pub(crate) async fn focus_client(address: &str) -> Result<()> {
    if !valid_hypr_address(address) {
        return Err(DeckError::new("window", "Invalid window address."));
    }
    let selector = format!("address:{address}");
    let lua = format!(r#"hl.dsp.focus({{ window = "{selector}" }})"#);
    hypr_dispatch(&lua, "focuswindow", &selector).await;
    let output = system::output("hyprctl", &["-j", "activewindow"]).await?;
    let active: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    if active["address"].as_str() != Some(address) {
        return Err(DeckError::new(
            "window",
            "Hyprland could not focus the requested window.",
        ));
    }
    Ok(())
}

pub(crate) async fn resume_game_window(state: &AppState, address: &str) -> Result<()> {
    focus_client(address).await?;
    let saved = state.game_fullscreen.lock().unwrap().take();
    if let Some(mode) = saved {
        let observed = query_game_fullscreen_mode(state).await;
        if mode != observed {
            let selector = format!("address:{address}");
            let action = if mode == 0 { "unset" } else { "set" };
            let mode_name = if mode == 1 { "maximized" } else { "fullscreen" };
            let lua = format!(
                r#"hl.dsp.window.fullscreen({{ mode = "{mode_name}", action = "{action}", window = "{selector}" }})"#
            );
            let fallback = format!("{mode} -1,{selector}");
            hypr_dispatch(&lua, "fullscreenstate", &fallback).await;
            if query_game_fullscreen_mode(state).await != mode {
                return Err(DeckError::new(
                    "window",
                    "The game's fullscreen mode could not be restored.",
                ));
            }
        }
    }
    Ok(())
}

pub(crate) async fn focus_hyprland() -> Result<()> {
    if let Some((client, _)) = find_consoleplus_client().await? {
        focus_client(&client.address).await?;
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct LaunchHyprClient {
    address: String,
    #[serde(default)]
    mapped: bool,
    #[serde(default)]
    pid: i64,
}

pub(crate) async fn game_window(unit: &str) -> Option<String> {
    let out = system::output("hyprctl", &["-j", "clients"]).await.ok()?;
    let clients: Vec<LaunchHyprClient> = serde_json::from_slice(&out.stdout).ok()?;
    for client in clients
        .into_iter()
        .filter(|client| client.mapped && client.pid > 0)
    {
        if !valid_hypr_address(&client.address) {
            continue;
        }
        let path = format!("/proc/{}/cgroup", client.pid);
        let belongs_to_game = tokio::fs::read_to_string(path).await.is_ok_and(|groups| {
            groups
                .lines()
                .any(|line| line.split('/').any(|part| part == unit))
        });
        if belongs_to_game {
            return Some(client.address);
        }
    }
    None
}
