//! App boxes: desktop apps shown inside a Console+ frame instead of as loose windows.
//!
//! While a box is on screen the shell stays visible underneath it (floating at monitor size,
//! not fullscreen) and draws a dimmed Home with the frame; the app's window floats over the
//! frame's opening. The frontend measures each layout's opening and reports it, because only
//! it knows the layout. Home parks box windows on a special workspace, where they keep their
//! place until they are shown again.

use crate::{
    model::{DeckError, Result},
    platform::{
        tracking::{self, Tracking},
        windows::{self, Placement, Rect},
    },
    system, AppState,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
    time::Duration,
};
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Layout {
    #[default]
    Boxed,
    Full,
    Left,
    Right,
    /// An ordinary desktop window again (outside the Console+ session only).
    Desktop,
}

impl Layout {
    fn framed(self) -> bool {
        matches!(self, Self::Boxed | Self::Left | Self::Right)
    }

    fn opposite(self) -> Option<Self> {
        match self {
            Self::Left => Some(Self::Right),
            Self::Right => Some(Self::Left),
            _ => None,
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBox {
    pub unit: String,
    pub app_id: String,
    pub name: String,
    pub icon: Option<String>,
    /// The app's window, once it has opened one.
    pub address: Option<String>,
    pub layout: Layout,
}

/// Everything the frontend draws boxes from.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxesView {
    /// In the order they were opened.
    pub boxes: Vec<AppBox>,
    /// Units on screen, the active one first. Two when a pair is snapped side by side.
    pub shown: Vec<String>,
}

#[derive(Default)]
pub struct Boxes {
    list: Mutex<Vec<AppBox>>,
    shown: Mutex<Vec<String>>,
    /// The frame openings the frontend measured, per layout, in the shell's coordinates.
    frames: Mutex<HashMap<Layout, Rect>>,
}

impl Boxes {
    pub fn is_showing(&self) -> bool {
        !self.shown.lock().unwrap().is_empty()
    }

    pub fn view(&self) -> BoxesView {
        BoxesView {
            boxes: self.list.lock().unwrap().clone(),
            shown: self.shown.lock().unwrap().clone(),
        }
    }

    /// The window of the box in front (the first shown), once it has one.
    pub fn front_address(&self) -> Option<String> {
        let unit = self.shown.lock().unwrap().first().cloned()?;
        self.get(&unit).ok()?.address
    }

    fn get(&self, unit: &str) -> Result<AppBox> {
        self.list
            .lock()
            .unwrap()
            .iter()
            .find(|entry| entry.unit == unit)
            .cloned()
            .ok_or_else(closed)
    }

    fn set_layout(&self, unit: &str, layout: Layout) -> Result<()> {
        let mut list = self.list.lock().unwrap();
        let entry = list
            .iter_mut()
            .find(|entry| entry.unit == unit)
            .ok_or_else(closed)?;
        entry.layout = layout;
        Ok(())
    }

    /// `unit`, then the box snapped beside it if there is one.
    fn group(&self, unit: &str) -> Vec<String> {
        let list = self.list.lock().unwrap();
        let mut group = vec![unit.to_string()];
        if let Some(side) = list
            .iter()
            .find(|entry| entry.unit == unit)
            .and_then(|entry| entry.layout.opposite())
        {
            // The most recently opened box on the other side.
            if let Some(partner) = list
                .iter()
                .rev()
                .find(|entry| entry.unit != unit && entry.layout == side)
            {
                group.push(partner.unit.clone());
            }
        }
        group
    }
}

fn closed() -> DeckError {
    DeckError::new("appBox", "This app has closed.")
}

fn emit_view(app: &AppHandle) {
    let view = app.state::<AppState>().boxes.view();
    crate::emit(app, "apps:boxes", view);
}

/// What the frontend is told when a box goes away.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BoxClosed {
    name: String,
    /// False when the app never opened a window.
    opened: bool,
}

/// Starts following a desktop app launched in `unit` and shows it in a box.
/// `before` lists the windows that were open before the launch.
#[allow(clippy::too_many_arguments)]
pub async fn open(
    app: &AppHandle,
    unit: String,
    app_id: String,
    name: String,
    icon: Option<String>,
    wm_class: Option<String>,
    before: HashSet<String>,
    layout: Layout,
) -> Result<()> {
    let state = app.state::<AppState>();
    // Opened while one box is snapped to a side: take the other side.
    let layout = {
        let shown = state.boxes.shown.lock().unwrap();
        let list = state.boxes.list.lock().unwrap();
        let lone_side = match shown.as_slice() {
            [only] => list
                .iter()
                .find(|entry| &entry.unit == only)
                .and_then(|entry| entry.layout.opposite()),
            _ => None,
        };
        lone_side.unwrap_or(layout)
    };
    state.boxes.list.lock().unwrap().push(AppBox {
        unit: unit.clone(),
        app_id,
        name,
        icon,
        address: None,
        layout,
    });
    let handle = app.clone();
    let watched = unit.clone();
    tauri::async_runtime::spawn(async move { watch(handle, watched, wm_class, before).await });
    show(app, &unit).await
}

/// Puts `unit` on screen (with the box snapped beside it, if any) and gives it focus.
pub async fn show(app: &AppHandle, unit: &str) -> Result<()> {
    let state = app.state::<AppState>();
    if state.boxes.get(unit)?.layout == Layout::Desktop {
        state.boxes.set_layout(unit, Layout::Boxed)?;
    }
    let group = state.boxes.group(unit);
    let previous = std::mem::replace(&mut *state.boxes.shown.lock().unwrap(), group.clone());
    emit_view(app);

    for gone in previous.iter().filter(|unit| !group.contains(unit)) {
        if let Some(address) = state.boxes.get(gone).ok().and_then(|entry| entry.address) {
            windows::park(&address).await;
        }
    }

    // The shell becomes the floating, monitor-sized backdrop the boxes sit on.
    let window = crate::window(app)?;
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let _ = crate::compositor::reset_hyprland_overlay(&state).await;
    }
    let _ = window.set_fullscreen(false);
    let was_visible = state.is_window_visible();
    window.show().map_err(crate::window_error)?;
    state.activity(|activity| activity.visible = true);
    if !was_visible {
        crate::emit(app, "deck:shown", true);
    }

    // The partner first, so the active box ends up focused and on top.
    for unit in group.iter().rev() {
        if let Ok(entry) = state.boxes.get(unit) {
            apply(&state, &entry).await?;
        }
    }
    Ok(())
}

/// Places a shown box's window for its layout. Waits quietly until there is a window and,
/// for framed layouts, a measured frame.
async fn apply(state: &AppState, entry: &AppBox) -> Result<()> {
    let Some(address) = &entry.address else {
        return Ok(());
    };
    let Some(shell) = windows::shell().await else {
        return Ok(());
    };
    let placement = match entry.layout {
        Layout::Full => Placement::Fullscreen,
        Layout::Desktop => Placement::Released,
        layout => {
            let Some(frame) = state.boxes.frames.lock().unwrap().get(&layout).copied() else {
                return Ok(());
            };
            Placement::Frame(frame.offset(shell.origin.0, shell.origin.1))
        }
    };
    windows::place(address, &shell.workspace, placement).await
}

/// Takes every box off screen, keeping the apps open. The caller shows Home or hides the shell.
pub async fn park_all(app: &AppHandle) {
    // Nothing on screen to type into any more.
    if crate::osk::is_open() {
        crate::osk::close(app).await;
    }
    let state = app.state::<AppState>();
    let shown = std::mem::take(&mut *state.boxes.shown.lock().unwrap());
    if shown.is_empty() {
        return;
    }
    emit_view(app);
    for unit in shown {
        if let Some(address) = state.boxes.get(&unit).ok().and_then(|entry| entry.address) {
            windows::park(&address).await;
        }
    }
}

/// The shell is leaving the screen. In the Console+ session the boxes wait, parked; on an
/// ordinary desktop (and in desktop mode) they become ordinary windows, so nothing is left
/// where the user can't reach it.
pub async fn on_shell_hidden(app: &AppHandle) {
    // Desktop mode is an ordinary desktop too.
    if crate::is_console_session() && !crate::desktop_mode::active() {
        park_all(app).await;
        return;
    }
    let state = app.state::<AppState>();
    state.boxes.shown.lock().unwrap().clear();
    let entries = {
        let mut list = state.boxes.list.lock().unwrap();
        list.iter_mut()
            .for_each(|entry| entry.layout = Layout::Desktop);
        list.clone()
    };
    emit_view(app);
    let Some(workspace) = windows::active_workspace().await else {
        return;
    };
    for address in entries.into_iter().filter_map(|entry| entry.address) {
        let _ = windows::place(&address, &workspace, Placement::Released).await;
    }
}

/// PS pressed while a box has focus: raise the shell over it and open the box menu.
pub async fn open_menu(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some(unit) = state.boxes.shown.lock().unwrap().first().cloned() else {
        return;
    };
    if let Err(error) = windows::raise_shell().await {
        eprintln!("Console+: opening the box menu: {error}");
        return;
    }
    crate::emit(app, "apps:box-menu", unit);
}

/// PS held while a box is on screen: Home, with the apps kept open.
pub async fn go_home(app: &AppHandle) {
    park_all(app).await;
    let state = app.state::<AppState>();
    let fullscreen = state
        .store
        .run(|db| crate::storage::settings(db))
        .await
        .map(|settings| settings.start_fullscreen)
        .unwrap_or(true);
    if let Err(error) = crate::show_window(app, &state, fullscreen).await {
        eprintln!("Console+: going Home from a box: {error}");
    }
}

async fn unit_active(unit: &str) -> bool {
    system::output("systemctl", &["--user", "is-active", "--quiet", unit])
        .await
        .is_ok()
}

/// How long an app has to open its first window.
const WINDOW_WAIT: Duration = Duration::from_secs(30);

async fn watch(app: AppHandle, unit: String, wm_class: Option<String>, before: HashSet<String>) {
    let state = app.state::<AppState>();
    let started = std::time::Instant::now();
    let mut address = None;
    while started.elapsed() < WINDOW_WAIT && state.boxes.get(&unit).is_ok() {
        address = tracking::find_window(&unit, &Tracking::Cgroup).await;
        if address.is_none() {
            if let Some(class) = &wm_class {
                // Apps that hand the launch to a copy already running open their window there.
                address = windows::new_window_of_class(&before, class).await;
            }
        }
        if address.is_some() {
            break;
        }
        // Gone without a window, and no window class to look for one by.
        if wm_class.is_none()
            && started.elapsed() > Duration::from_secs(3)
            && !unit_active(&unit).await
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    let opened = address.is_some();
    if let Some(address) = address {
        let entry = {
            let mut list = state.boxes.list.lock().unwrap();
            list.iter_mut()
                .find(|entry| entry.unit == unit)
                .map(|entry| {
                    entry.address = Some(address.clone());
                    entry.clone()
                })
        };
        if let Some(entry) = entry {
            emit_view(&app);
            let shown = state.boxes.shown.lock().unwrap().contains(&unit);
            let placed = if shown {
                apply(&state, &entry).await
            } else {
                // Home was opened while the app was starting.
                windows::park(&address).await;
                Ok(())
            };
            if let Err(error) = placed {
                eprintln!("Console+: placing {}: {error}", entry.name);
            }
        }
        // The window is what the box shows, so the box lasts as long as it does. This also
        // covers apps whose window belongs to a copy outside the unit.
        while windows::exists(&address).await {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }

    let name = {
        let mut list = state.boxes.list.lock().unwrap();
        let name = list
            .iter()
            .find(|entry| entry.unit == unit)
            .map(|entry| entry.name.clone());
        list.retain(|entry| entry.unit != unit);
        name
    };
    let (was_shown, remaining) = {
        let mut shown = state.boxes.shown.lock().unwrap();
        let was_shown = shown.contains(&unit);
        shown.retain(|entry| entry != &unit);
        (was_shown, shown.first().cloned())
    };
    emit_view(&app);
    if let Some(name) = name {
        crate::emit(&app, "apps:box-closed", BoxClosed { name, opened });
    }
    if !was_shown {
        return;
    }
    match remaining {
        // The other half of a pair fills the screen again.
        Some(partner) => {
            let _ = state.boxes.set_layout(&partner, Layout::Boxed);
            if let Err(error) = show(&app, &partner).await {
                eprintln!("Console+: showing the remaining box: {error}");
            }
        }
        None => go_home(&app).await,
    }
}

#[tauri::command]
pub fn app_boxes(state: State<'_, AppState>) -> BoxesView {
    state.boxes.view()
}

/// The frontend measured the frame opening for `layout`; boxes shown with it move there.
#[tauri::command]
pub async fn set_app_box_frame(
    state: State<'_, AppState>,
    layout: Layout,
    frame: Rect,
) -> Result<()> {
    if !layout.framed() || !frame.is_usable() {
        return Err(DeckError::new("appBox", "The app frame is too small."));
    }
    if state.boxes.frames.lock().unwrap().insert(layout, frame) == Some(frame) {
        return Ok(());
    }
    let shown = state.boxes.shown.lock().unwrap().clone();
    // The active box last, so it stays focused.
    for unit in shown.iter().rev() {
        if let Ok(entry) = state.boxes.get(unit) {
            if entry.layout == layout {
                apply(&state, &entry).await?;
            }
        }
    }
    Ok(())
}

/// Full screen, back into a box, snapped to a side, or (outside the session) a desktop window.
#[tauri::command]
pub async fn set_app_box_layout(
    app: AppHandle,
    state: State<'_, AppState>,
    unit: String,
    layout: Layout,
) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    if layout == Layout::Desktop {
        if crate::is_console_session() {
            return Err(DeckError::new(
                "appBox",
                "There is no desktop in the Console+ session.",
            ));
        }
        state.boxes.set_layout(&unit, layout)?;
        // Hiding the shell turns every box into a desktop window, this one included.
        return crate::hide_window(&app, &state);
    }
    // Leaving a pair: the partner goes back into a box of its own, out of sight.
    if let Some(partner) = state.boxes.group(&unit).get(1) {
        if layout.opposite().is_none() {
            state.boxes.set_layout(partner, Layout::Boxed)?;
        }
    }
    state.boxes.set_layout(&unit, layout)?;
    show(&app, &unit).await
}

/// Brings a box on screen, from Open Now or the box menu; also returns focus to the app
/// after the menu closes.
#[tauri::command]
pub async fn show_app_box(app: AppHandle, state: State<'_, AppState>, unit: String) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    show(&app, &unit).await
}

/// Home, keeping every app open.
#[tauri::command]
pub async fn app_boxes_home(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    go_home(&app).await;
    Ok(())
}

/// Raises the shell over the active box for the box menu (the frame's menu button).
#[tauri::command]
pub async fn open_app_box_menu(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    open_menu(&app).await;
    Ok(())
}

/// Asks the app to close, as its own close button would; if it has no window yet, stops it.
#[tauri::command]
pub async fn close_app_box(state: State<'_, AppState>, unit: String) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    let entry = state.boxes.get(&unit)?;
    match &entry.address {
        Some(address) if windows::exists(address).await => {
            crate::compositor::close_window(address).await
        }
        _ => {
            let _ = system::output("systemctl", &["--user", "stop", &unit]).await;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(unit: &str, layout: Layout) -> AppBox {
        AppBox {
            unit: unit.into(),
            app_id: format!("{unit}.desktop"),
            name: unit.into(),
            icon: None,
            address: None,
            layout,
        }
    }

    #[test]
    fn pairs_the_latest_box_on_the_other_side() {
        let boxes = Boxes::default();
        boxes.list.lock().unwrap().extend([
            entry("a", Layout::Left),
            entry("b", Layout::Right),
            entry("c", Layout::Boxed),
            entry("d", Layout::Right),
        ]);
        assert_eq!(boxes.group("a"), ["a", "d"]);
        assert_eq!(boxes.group("b"), ["b", "a"]);
        assert_eq!(boxes.group("c"), ["c"]);
        boxes.set_layout("a", Layout::Full).unwrap();
        assert_eq!(boxes.group("d"), ["d"]);
        assert!(boxes.set_layout("gone", Layout::Full).is_err());
    }
}
