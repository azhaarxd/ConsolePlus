//! Placing app windows with Hyprland: the boxes Console+ shows desktop apps in.
//!
//! In Hyprland's Lua API `float` and `pin` take `on`/`off`; any other action, `set` and
//! `unset` included, is silently a toggle. `fullscreen` takes `set`/`unset`.

use crate::{
    compositor::valid_hypr_address,
    model::{DeckError, Result},
    system,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A rectangle in Hyprland's global layout coordinates (logical pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn offset(self, x: i32, y: i32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            ..self
        }
    }

    pub fn is_usable(self) -> bool {
        self.width >= 120 && self.height >= 80
    }
}

/// Where box windows wait while Home is on screen: a special workspace is never shown
/// unless toggled, and windows keep their floating size and position there.
const PARKING: &str = "special:consoleplus";

pub enum Placement {
    /// Floating, exactly over the frame's opening.
    Frame(Rect),
    Fullscreen,
    /// Back to the compositor's normal layout, as if Console+ had never placed it.
    Released,
}

#[derive(Deserialize, Default)]
struct Workspace {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct Client {
    address: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    workspace: Workspace,
    #[serde(default)]
    pid: i64,
    #[serde(default)]
    at: [i32; 2],
    #[serde(default)]
    class: String,
    #[serde(default, rename = "initialClass")]
    initial_class: String,
    #[serde(default)]
    mapped: bool,
}

async fn clients() -> Result<Vec<Client>> {
    let out = system::output("hyprctl", &["-j", "clients"]).await?;
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// Addresses of every mapped window, to tell later which windows are new.
pub async fn addresses() -> HashSet<String> {
    clients()
        .await
        .map(|list| {
            list.into_iter()
                .filter(|c| c.mapped)
                .map(|c| c.address)
                .collect()
        })
        .unwrap_or_default()
}

/// Whether a window is still open.
pub async fn exists(address: &str) -> bool {
    clients()
        .await
        .is_ok_and(|list| list.iter().any(|client| client.address == address))
}

/// The Console+ window's top-left corner, so positions inside it can be made global, and the
/// workspace it is on, where boxes are shown.
pub struct Shell {
    pub address: String,
    pub origin: (i32, i32),
    pub workspace: String,
}

pub async fn shell() -> Option<Shell> {
    let me = i64::from(std::process::id());
    clients()
        .await
        .ok()?
        .into_iter()
        .find(|client| client.pid == me && client.mapped && client.title != OSK_TITLE)
        .map(|client| Shell {
            address: client.address,
            origin: (client.at[0], client.at[1]),
            workspace: client.workspace.name,
        })
}

/// Raises the shell over every box and gives it keyboard focus, for menus drawn over a box.
pub async fn raise_shell() -> Result<()> {
    let Some(shell) = shell().await else {
        return Err(DeckError::new("window", "The Console+ window is not open."));
    };
    let sel = format!("address:{}", shell.address);
    eval_or(
        &format!(
            r#"(function() hl.dispatch(hl.dsp.focus({{ window = "{sel}" }})); hl.dispatch(hl.dsp.window.alter_zorder({{ mode = "top", window = "{sel}" }})) end)()"#
        ),
        &[vec!["focuswindow".into(), sel.clone()], vec!["alterzorder".into(), format!("top,{sel}")]],
    )
    .await;
    Ok(())
}

/// Moves a box window out of sight, keeping its size and position for when it comes back.
pub async fn park(address: &str) {
    if !valid_hypr_address(address) {
        return;
    }
    let sel = format!("address:{address}");
    eval_or(
        &format!(r#"hl.dispatch(hl.dsp.window.move({{ workspace = "{PARKING}", silent = true, window = "{sel}" }}))"#),
        &[vec!["movetoworkspacesilent".into(), format!("{PARKING},{sel}")]],
    )
    .await;
}

/// Returns windows parked by an earlier run of Console+ to the visible workspace as ordinary
/// windows. A new run has no boxes, so anything still parked would be out of reach.
pub async fn release_parked() {
    let Ok(list) = clients().await else {
        return;
    };
    let parked: Vec<String> = list
        .into_iter()
        .filter(|client| client.workspace.name == PARKING)
        .map(|client| client.address)
        .collect();
    if parked.is_empty() {
        return;
    }
    let Some(workspace) = active_workspace().await else {
        return;
    };
    for address in parked {
        let _ = place(&address, &workspace, Placement::Released).await;
    }
}

/// The name of the workspace the user is looking at.
pub async fn active_workspace() -> Option<String> {
    let out = system::output("hyprctl", &["-j", "activeworkspace"])
        .await
        .ok()?;
    serde_json::from_slice::<Workspace>(&out.stdout)
        .ok()
        .map(|workspace| workspace.name)
}

/// Runs Lua through `hyprctl eval`, or, on a hyprlang configuration, the legacy dispatches.
async fn eval_or(lua: &str, fallback: &[Vec<String>]) {
    let out = system::output("hyprctl", &["eval", lua]).await;
    if out.is_ok_and(|out| String::from_utf8_lossy(&out.stdout).trim() == "ok") {
        return;
    }
    for args in fallback {
        let mut argv = vec!["dispatch"];
        argv.extend(args.iter().map(String::as_str));
        let _ = system::output("hyprctl", &argv).await;
    }
}

/// The on-screen keyboard's window title. Console+'s windows share its pid and class, so
/// this is what tells the keyboard from the shell.
pub const OSK_TITLE: &str = "Console+ Keyboard";

#[derive(Deserialize)]
struct Monitor {
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    width: i32,
    height: i32,
    #[serde(default = "one")]
    scale: f64,
    #[serde(default)]
    transform: i32,
    #[serde(default)]
    focused: bool,
}

fn one() -> f64 {
    1.0
}

/// The focused monitor's area in layout (logical) pixels.
pub async fn focused_monitor() -> Option<Rect> {
    let out = system::output("hyprctl", &["monitors", "-j"]).await.ok()?;
    let monitors: Vec<Monitor> = serde_json::from_slice(&out.stdout).ok()?;
    let monitor = monitors.iter().find(|m| m.focused).or(monitors.first())?;
    let scale = if monitor.scale > 0.0 { monitor.scale } else { 1.0 };
    let (width, height) = if monitor.transform % 2 == 1 {
        (monitor.height, monitor.width)
    } else {
        (monitor.width, monitor.height)
    };
    Some(Rect {
        x: monitor.x,
        y: monitor.y,
        width: (f64::from(width) / scale).round() as i32,
        height: (f64::from(height) / scale).round() as i32,
    })
}

/// This process's mapped window titled `title`, waiting up to `wait` for it to appear.
pub async fn own_window_titled(title: &str, wait: std::time::Duration) -> Option<String> {
    let me = i64::from(std::process::id());
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        if let Ok(clients) = clients().await {
            if let Some(client) = clients
                .into_iter()
                .find(|client| client.pid == me && client.mapped && client.title == title)
            {
                return Some(client.address);
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return None;
        }
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    }
}

/// Adds the keyboard's window rule once per compositor config: float and pinned, and never
/// focused, so the app in the box keeps the keyboard focus that typing goes to. A config
/// reload drops the rule and the Lua flag together.
pub async fn ensure_keyboard_rule() {
    let lua = format!(
        concat!(
            "(function() if consoleplus_osk_rule then return end; ",
            "hl.window_rule({{ name = \"consoleplus-osk\", ",
            "match = {{ class = \"^consoleplus$\", title = \"^{}$\" }}, ",
            "float = true, pin = true, no_initial_focus = true, no_focus = true, ",
            "border_size = 0, decorate = false, no_shadow = true, no_dim = true }}); ",
            "consoleplus_osk_rule = true end)()"
        ),
        lua_escape(&OSK_TITLE.replace('+', "\\+"))
    );
    eval_or(&lua, &[]).await;
}

/// Puts the keyboard window at `rect`, above everything, without focusing it.
pub async fn place_keyboard(address: &str, rect: Rect) {
    let sel = format!("address:{address}");
    let lua = format!(
        concat!(
            "(function() ",
            "hl.dispatch(hl.dsp.window.float({{ action = \"on\", window = \"{sel}\" }})); ",
            "hl.dispatch(hl.dsp.window.resize({{ x = {w}, y = {h}, relative = false, window = \"{sel}\" }})); ",
            "hl.dispatch(hl.dsp.window.move({{ x = {x}, y = {y}, relative = false, window = \"{sel}\" }})); ",
            "hl.dispatch(hl.dsp.window.pin({{ action = \"on\", window = \"{sel}\" }})); ",
            "hl.dispatch(hl.dsp.window.alter_zorder({{ mode = \"top\", window = \"{sel}\" }})) ",
            "end)()"
        ),
        sel = sel,
        w = rect.width,
        h = rect.height,
        x = rect.x,
        y = rect.y,
    );
    eval_or(
        &lua,
        &[
            vec!["setfloating".into(), sel.clone()],
            vec!["resizewindowpixel".into(), format!("exact {} {},{sel}", rect.width, rect.height)],
            vec!["movewindowpixel".into(), format!("exact {} {},{sel}", rect.x, rect.y)],
            vec!["pin".into(), sel.clone()],
        ],
    )
    .await;
}

/// Gives keyboard focus to `address`.
pub async fn focus(address: &str) {
    let sel = format!("address:{address}");
    eval_or(
        &format!(r#"hl.dispatch(hl.dsp.focus({{ window = "{sel}" }}))"#),
        &[vec!["focuswindow".into(), sel.clone()]],
    )
    .await;
}

/// A window that appeared after `before` was taken and whose class matches `class`. Covers
/// apps that hand the launch to an instance already running, so their window is not in the
/// app's own unit.
pub async fn new_window_of_class(before: &HashSet<String>, class: &str) -> Option<String> {
    clients().await.ok()?.into_iter().find_map(|client| {
        let matches = client.class.eq_ignore_ascii_case(class)
            || client.initial_class.eq_ignore_ascii_case(class);
        (client.mapped && matches && !before.contains(&client.address)).then_some(client.address)
    })
}

/// The Lua that brings the window `address` to `workspace`, applies `placement`, then focuses
/// and raises it.
fn placement_lua(address: &str, workspace: &str, placement: &Placement) -> String {
    let sel = format!("address:{address}");
    let mut steps = vec![format!(
        r#"hl.dsp.window.move({{ workspace = "{}", silent = true, window = "{sel}" }})"#,
        lua_escape(workspace)
    )];
    match placement {
        Placement::Frame(rect) => {
            steps.push(format!(r#"hl.dsp.window.fullscreen({{ mode = "fullscreen", action = "unset", window = "{sel}" }})"#));
            steps.push(format!(
                r#"hl.dsp.window.float({{ action = "on", window = "{sel}" }})"#
            ));
            steps.push(format!(
                r#"hl.dsp.window.resize({{ x = {}, y = {}, relative = false, window = "{sel}" }})"#,
                rect.width, rect.height
            ));
            steps.push(format!(
                r#"hl.dsp.window.move({{ x = {}, y = {}, relative = false, window = "{sel}" }})"#,
                rect.x, rect.y
            ));
        }
        Placement::Fullscreen => {
            steps.push(format!(r#"hl.dsp.window.fullscreen({{ mode = "fullscreen", action = "set", window = "{sel}" }})"#));
        }
        Placement::Released => {
            steps.push(format!(r#"hl.dsp.window.fullscreen({{ mode = "fullscreen", action = "unset", window = "{sel}" }})"#));
            steps.push(format!(
                r#"hl.dsp.window.float({{ action = "off", window = "{sel}" }})"#
            ));
        }
    }
    steps.push(format!(r#"hl.dsp.focus({{ window = "{sel}" }})"#));
    steps.push(format!(
        r#"hl.dsp.window.alter_zorder({{ mode = "top", window = "{sel}" }})"#
    ));
    let body: Vec<String> = steps
        .into_iter()
        .map(|step| format!("hl.dispatch({step})"))
        .collect();
    format!("(function() {} end)()", body.join("; "))
}

/// Workspace names come from Hyprland, but are quoted into Lua, so keep them inert.
fn lua_escape(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '"' | '\\' | '\n' | '\r'))
        .collect()
}

/// Shows the window `address` on `workspace`, placed as `placement`, focused and on top.
pub async fn place(address: &str, workspace: &str, placement: Placement) -> Result<()> {
    if !valid_hypr_address(address) {
        return Err(DeckError::new("window", "Invalid window address."));
    }
    let sel = format!("address:{address}");
    let mut fallback: Vec<Vec<String>> = vec![vec![
        "movetoworkspacesilent".into(),
        format!("{},{sel}", lua_escape(workspace)),
    ]];
    match &placement {
        Placement::Frame(rect) => {
            fallback.push(vec!["fullscreenstate".into(), format!("0 0,{sel}")]);
            fallback.push(vec!["setfloating".into(), sel.clone()]);
            fallback.push(vec![
                "resizewindowpixel".into(),
                format!("exact {} {},{sel}", rect.width, rect.height),
            ]);
            fallback.push(vec![
                "movewindowpixel".into(),
                format!("exact {} {},{sel}", rect.x, rect.y),
            ]);
        }
        Placement::Fullscreen => {
            fallback.push(vec!["fullscreenstate".into(), format!("2 2,{sel}")])
        }
        Placement::Released => {
            fallback.push(vec!["fullscreenstate".into(), format!("0 0,{sel}")]);
            fallback.push(vec!["settiled".into(), sel.clone()]);
        }
    }
    fallback.push(vec!["focuswindow".into(), sel.clone()]);
    fallback.push(vec!["alterzorder".into(), format!("top,{sel}")]);
    eval_or(&placement_lua(address, workspace, &placement), &fallback).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_placement_lua() {
        let lua = placement_lua(
            "0xabc",
            "3",
            &Placement::Frame(Rect {
                x: 10,
                y: 20,
                width: 800,
                height: 600,
            }),
        );
        assert!(lua.starts_with(r#"(function() hl.dispatch(hl.dsp.window.move({ workspace = "3", silent = true, window = "address:0xabc" })); hl.dispatch(hl.dsp.window.fullscreen({ mode = "fullscreen", action = "unset""#));
        assert!(lua.contains(r#"hl.dsp.window.resize({ x = 800, y = 600, relative = false, window = "address:0xabc" })"#));
        assert!(lua.contains(
            r#"hl.dsp.window.move({ x = 10, y = 20, relative = false, window = "address:0xabc" })"#
        ));
        assert!(lua.ends_with(r#"hl.dispatch(hl.dsp.window.alter_zorder({ mode = "top", window = "address:0xabc" })) end)()"#));
        let full = placement_lua("0xabc", "3", &Placement::Fullscreen);
        assert!(full.contains(r#"action = "set""#) && !full.contains("resize"));
        let released = placement_lua("0xabc", "3", &Placement::Released);
        assert!(released.contains(r#"hl.dsp.window.float({ action = "off""#));
        let odd = placement_lua("0xabc", "name:\"); os.exit()", &Placement::Fullscreen);
        assert!(odd.contains(r#"workspace = "name:); os.exit()""#));
    }

    #[test]
    fn rects_offset_and_reject_tiny_frames() {
        let rect = Rect {
            x: 5,
            y: 6,
            width: 800,
            height: 600,
        };
        assert_eq!(
            rect.offset(100, 50),
            Rect {
                x: 105,
                y: 56,
                width: 800,
                height: 600
            }
        );
        assert!(rect.is_usable());
        assert!(!Rect { width: 40, ..rect }.is_usable());
    }
}
