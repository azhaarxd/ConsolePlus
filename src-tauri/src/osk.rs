//! The on-screen keyboard for apps in boxes: a small Console+ window, pinned above the box
//! and never focused, so the app keeps keyboard focus. Keys reach the app through the
//! Wayland virtual keyboard (`wtype`), which types any character whatever the layout.
//! The console's own text fields use the in-page keyboard instead.

use crate::{
    model::{DeckError, Result},
    platform::windows::{self, Rect, OSK_TITLE},
    AppState,
};
use serde::Deserialize;
use std::{
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tokio::{io::AsyncWriteExt, process::Command};

const LABEL: &str = "osk";
const WIDTH: i32 = 1040;
const HEIGHT: i32 = 420;
const MARGIN: i32 = 32;

static OPEN: AtomicBool = AtomicBool::new(false);

pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

/// Keys that aren't text.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Key {
    Backspace,
    Enter,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Escape,
}

impl Key {
    fn keysym(self) -> &'static str {
        match self {
            Key::Backspace => "BackSpace",
            Key::Enter => "Return",
            Key::Tab => "Tab",
            Key::Left => "Left",
            Key::Right => "Right",
            Key::Up => "Up",
            Key::Down => "Down",
            Key::Escape => "Escape",
        }
    }
}

/// Bottom centre of the monitor, inside a margin.
fn keyboard_rect(monitor: Rect) -> Rect {
    let width = WIDTH.min(monitor.width - 2 * MARGIN).max(320);
    let height = HEIGHT.min(monitor.height / 2);
    Rect {
        x: monitor.x + (monitor.width - width) / 2,
        y: monitor.y + monitor.height - height - MARGIN,
        width,
        height,
    }
}

#[tauri::command]
pub async fn open_osk(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return Err(DeckError::new(
            "keyboard",
            "The keyboard for apps needs Hyprland.",
        ));
    }
    let Some(target) = state.boxes.front_address() else {
        return Err(DeckError::new("keyboard", "Open an app first."));
    };
    windows::ensure_keyboard_rule().await;
    let window = match app.get_webview_window(LABEL) {
        Some(window) => window,
        None => WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("osk.html".into()))
            .title(OSK_TITLE)
            .decorations(false)
            .focused(false)
            .visible(false)
            .resizable(false)
            .skip_taskbar(true)
            .inner_size(f64::from(WIDTH), f64::from(HEIGHT))
            .build()
            .map_err(crate::window_error)?,
    };
    window.show().map_err(crate::window_error)?;
    let Some(address) = windows::own_window_titled(OSK_TITLE, Duration::from_secs(3)).await else {
        let _ = window.hide();
        return Err(DeckError::new("keyboard", "The keyboard didn't appear."));
    };
    if let Some(monitor) = windows::focused_monitor().await {
        windows::place_keyboard(&address, keyboard_rect(monitor)).await;
    }
    // Typing goes to the focused window: make sure that's the app.
    windows::focus(&target).await;
    OPEN.store(true, Ordering::SeqCst);
    crate::emit(&app, "osk:visible", true);
    Ok(())
}

pub async fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
    OPEN.store(false, Ordering::SeqCst);
    crate::emit(app, "osk:visible", false);
    if let Some(target) = app.state::<AppState>().boxes.front_address() {
        windows::focus(&target).await;
    }
}

#[tauri::command]
pub async fn close_osk(app: AppHandle) {
    close(&app).await;
}

async fn wtype(args: &[&str], input: Option<&str>) -> Result<()> {
    let failed =
        |error: std::io::Error| DeckError::new("keyboard", format!("Couldn't type: {error}"));
    let mut child = Command::new("wtype")
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(failed)?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(text.as_bytes()).await.map_err(failed)?;
    }
    let out = child.wait_with_output().await.map_err(failed)?;
    if out.status.success() {
        Ok(())
    } else {
        Err(DeckError::new(
            "keyboard",
            format!(
                "Couldn't type: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ))
    }
}

/// Types text into the focused window (the phone remote uses this).
pub(crate) async fn type_text(text: &str) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    wtype(&["-"], Some(text)).await
}

/// Presses one key (an X keysym name) in the focused window.
pub(crate) async fn press_key(keysym: &str) -> Result<()> {
    wtype(&["-k", keysym], None).await
}

#[tauri::command]
pub async fn osk_type(text: String) -> Result<()> {
    if !is_open() || text.is_empty() {
        return Ok(());
    }
    // From stdin, so text starting with "-" isn't read as an option.
    wtype(&["-"], Some(&text)).await
}

#[tauri::command]
pub async fn osk_key(key: Key) -> Result<()> {
    if !is_open() {
        return Ok(());
    }
    wtype(&["-k", key.keysym()], None).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sits_at_the_bottom_centre() {
        let rect = keyboard_rect(Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1200,
        });
        assert_eq!(
            (rect.x, rect.y, rect.width, rect.height),
            (440, 748, 1040, 420)
        );
        // A second monitor to the right, and a small screen.
        let rect = keyboard_rect(Rect {
            x: 1920,
            y: 0,
            width: 1280,
            height: 720,
        });
        assert_eq!((rect.x, rect.width, rect.height), (1920 + 120, 1040, 360));
        assert!(
            keyboard_rect(Rect {
                x: 0,
                y: 0,
                width: 800,
                height: 600
            })
            .width
                <= 800 - 2 * MARGIN
        );
    }
}
