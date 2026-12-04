mod achievements;
mod art;
mod boxes;
mod browser;
mod cloud;
mod compositor;
mod controller;
mod desktop;
mod desktop_mode;
mod devices;
mod drives;
mod emulators;
mod equalizer;
mod launch;
mod library;
mod lutris;
mod media_library;
mod media_remote;
mod model;
mod notifications;
mod osk;
mod paths;
mod perf;
mod platform;
mod polkit;
mod power;
mod reconnect;
mod remote;
mod stats;
mod steam;
mod storage;
mod store;
mod system;
mod system_settings;
mod themes;

use art::Artwork;
use model::{
    Art, Controller, DeckError, Game, MediaAction, MediaApp, NewGame, PowerAction, Result,
    Settings, SystemStatus,
};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::Mutex as SyncMutex,
    time::{Duration, Instant},
};
use storage::Store;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WebviewWindow,
};
use tokio::sync::{watch, Mutex, Notify};
use uuid::Uuid;

struct AppState {
    data_home: PathBuf,
    config_home: PathBuf,
    store: Store,
    store_service: store::StoreService,
    artwork: Artwork,
    buses: system::Buses,
    ready: SyncMutex<Activity>,
    active: watch::Sender<bool>,
    playing: watch::Sender<bool>,
    reconnect_mode: watch::Sender<reconnect::Mode>,
    link: watch::Sender<reconnect::Link>,
    game_window: SyncMutex<Option<String>>,
    game_fullscreen: SyncMutex<Option<i32>>,
    saved_focus_under_fs: SyncMutex<Option<i64>>,
    cursor_hidden: SyncMutex<bool>,
    controller: watch::Sender<Option<Controller>>,
    status: Mutex<SystemStatus>,
    refresh_status: Notify,
    refresh_media: Notify,
    running: Mutex<Option<launch::RunningSession>>,
    edit: Mutex<()>,
    notifications: notifications::NotificationState,
    display: Mutex<desktop::DisplayState>,
    network_write: Mutex<()>,
    bluetooth_write: Mutex<()>,
    pair_reply: devices::PairReply,
    volume_write: Mutex<()>,
    last_import: Mutex<Option<Instant>>,
    achievement_sync: Mutex<()>,
    app_icons: desktop::AppIcons,
    boxes: boxes::Boxes,
}

#[derive(Default)]
struct Activity {
    visible: bool,
    listening: bool,
    focused: bool,
    locked: bool,
    keyboard_game: bool,
    game_mapped: bool,
    playing: bool,
}

impl AppState {
    fn new() -> Result<Self> {
        let home = home()?;
        let data_home = xdg("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let config_home = xdg("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let cache_home = xdg("XDG_CACHE_HOME").unwrap_or_else(|| home.join(".cache"));
        let bases = [
            data_home.as_path(),
            config_home.as_path(),
            cache_home.as_path(),
        ];
        if paths::legacy_data_present(&bases) {
            if paths::legacy_process_running() {
                return Err(DeckError::new(
                    "legacyRunning",
                    "PlayDeck is still running. Close it (pkill -x playdeck) so Console+ can move its data, then start Console+ again.",
                ));
            }
            for moved in paths::migrate(&data_home, &bases)
                .map_err(|error| DeckError::new("legacyMigration", error.to_string()))?
            {
                eprintln!("Console+: moved {moved}");
            }
        }
        Ok(Self {
            store: Store::new(data_home.join("consoleplus/consoleplus.sqlite3")),
            store_service: store::StoreService::new(
                cache_home.join("consoleplus/store"),
                data_home.join("consoleplus/wishlist.json"),
            )?,
            artwork: Artwork::new(
                cache_home.join("consoleplus/art"),
                cache_home.join("consoleplus/media"),
            )?,
            buses: system::Buses::new(),
            data_home,
            config_home,
            ready: SyncMutex::default(),
            active: watch::Sender::new(false),
            playing: watch::Sender::new(false),
            controller: watch::Sender::new(None),
            reconnect_mode: watch::Sender::new(reconnect::Mode::Hidden),
            link: watch::Sender::new(reconnect::Link::Idle),
            game_window: SyncMutex::new(None),
            game_fullscreen: SyncMutex::new(None),
            saved_focus_under_fs: SyncMutex::new(None),
            cursor_hidden: SyncMutex::new(false),
            status: Mutex::default(),
            refresh_status: Notify::new(),
            refresh_media: Notify::new(),
            running: Mutex::default(),
            edit: Mutex::default(),
            notifications: Default::default(),
            display: Mutex::default(),
            network_write: Mutex::default(),
            bluetooth_write: Mutex::default(),
            pair_reply: Default::default(),
            volume_write: Mutex::default(),
            last_import: Mutex::default(),
            achievement_sync: Mutex::default(),
            app_icons: desktop::AppIcons::default(),
            boxes: boxes::Boxes::default(),
        })
    }

    fn activity(&self, update: impl FnOnce(&mut Activity)) {
        let mut activity = self.ready.lock().unwrap_or_else(|error| error.into_inner());
        update(&mut activity);
        let overlay_open = activity.game_mapped && activity.visible;
        let is_playing = activity.playing && !overlay_open;
        let next = activity.visible
            && activity.listening
            && activity.focused
            && !activity.locked
            && !is_playing;
        use reconnect::Mode;
        let mode = if activity.playing {
            if activity.keyboard_game {
                Mode::Keyboard
            } else if activity.game_mapped && activity.visible {
                Mode::Overlay
            } else {
                Mode::Game
            }
        } else if activity.visible {
            Mode::Launcher
        } else {
            Mode::Hidden
        };
        self.reconnect_mode.send_if_modified(|current| {
            let changed = *current != mode;
            *current = mode;
            changed
        });
        self.active.send_if_modified(|current| {
            let changed = *current != next;
            *current = next;
            changed
        });
        self.playing.send_if_modified(|current| {
            let changed = *current != is_playing;
            *current = is_playing;
            changed
        });
    }

    pub(crate) fn is_ui_active(&self) -> bool {
        *self.active.borrow()
    }

    pub(crate) fn shell_has_focus(&self) -> bool {
        let activity = self.ready.lock().unwrap_or_else(|error| error.into_inner());
        activity.visible && activity.focused && !activity.locked
    }

    pub(crate) fn is_window_visible(&self) -> bool {
        self.ready
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .visible
    }

    fn set_playing(&self, playing: bool, keyboard_game: bool) {
        *self.game_fullscreen.lock().unwrap() = None;
        self.activity(|activity| {
            activity.playing = playing;
            activity.keyboard_game = keyboard_game;
            activity.game_mapped = false;
        });
    }

    pub(crate) fn game_urls(&self, mut game: Game) -> Game {
        game.data.art = self.artwork.urls(&game.id, game.data.art);
        game
    }
}

fn xdg(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

pub(crate) fn home() -> Result<PathBuf> {
    xdg("HOME").ok_or_else(|| DeckError::new("environment", "HOME must be an absolute path."))
}

pub(crate) fn emit<T: Serialize + Clone>(app: &AppHandle, event: &str, payload: T) {
    if let Err(error) = app.emit(event, payload) {
        eprintln!("Console+: sending {event}: {error}");
    }
}

#[tauri::command]
async fn get_games(state: State<'_, AppState>) -> Result<Vec<Game>> {
    state.activity(|activity| activity.listening = true);
    {
        let mut last_import = state.last_import.lock().await;
        if last_import.is_none_or(|last| last.elapsed() >= Duration::from_secs(30)) {
            if let Err(error) = library::import_all(&state).await {
                eprintln!("Console+: importing library sources: {error}");
            }
            *last_import = Some(Instant::now());
        }
    }
    let games = state.store.run(|db| storage::games(db)).await?;
    Ok(games
        .into_iter()
        .map(|game| state.game_urls(game))
        .collect())
}

#[tauri::command]
async fn get_game_stats(state: State<'_, AppState>, id: String) -> Result<model::GameStats> {
    state
        .store
        .run(move |db| storage::game_stats(db, &id))
        .await
}

#[tauri::command]
async fn get_activity_summary(state: State<'_, AppState>) -> Result<model::ActivitySummary> {
    state.store.run(storage::activity_summary).await
}

#[tauri::command]
async fn set_ra_game_id(
    state: State<'_, AppState>,
    id: String,
    ra_id: Option<u32>,
) -> Result<Game> {
    let _edit = state.edit.lock().await;
    let game = state
        .store
        .run(move |db| storage::set_ra_game_id(db, &id, ra_id))
        .await?;
    Ok(state.game_urls(game))
}

#[tauri::command]
async fn get_achievements(state: State<'_, AppState>) -> Result<Vec<model::Achievement>> {
    state.store.run(storage::achievements).await
}

#[tauri::command]
async fn add_game(state: State<'_, AppState>, mut game: NewGame) -> Result<Game> {
    game.validate()?;
    let _guard = state.edit.lock().await;
    (game.art, _) = state
        .artwork
        .overrides(None, game.art, &Art::default(), &Art::default())
        .await?;
    let id = Uuid::new_v4().to_string();
    let created = state
        .store
        .run(move |db| storage::add(db, &id, game))
        .await?;
    Ok(state.game_urls(created))
}

#[tauri::command]
async fn update_game(state: State<'_, AppState>, mut game: Game) -> Result<Game> {
    game.data.validate()?;
    let _guard = state.edit.lock().await;
    let id = game.id.clone();
    let (_, record) = state.store.run(move |db| storage::game(db, &id)).await?;
    let (custom, fetched) = state
        .artwork
        .overrides(
            Some(&game.id),
            game.data.art,
            &record.original_art,
            &record.fetched_art,
        )
        .await?;
    game.data.art = custom;
    let updated = state
        .store
        .run(move |db| storage::update(db, &game.id, game.data, fetched))
        .await?;
    Ok(state.game_urls(updated))
}

#[tauri::command]
async fn remove_game(state: State<'_, AppState>, id: String) -> Result<()> {
    let running = state.running.lock().await;
    if running.as_ref().is_some_and(|session| session.id == id) {
        return Err(DeckError::new(
            "gameRunning",
            "Close the game before removing it.",
        ));
    }
    let _guard = state.edit.lock().await;
    state.store.run(move |db| storage::remove(db, &id)).await
}

#[tauri::command]
async fn launch_game(app: AppHandle, id: String, keyboard: Option<bool>) -> Result<()> {
    launch::launch_game(&app, id, keyboard.unwrap_or(false)).await
}

#[tauri::command]
async fn close_game(state: State<'_, AppState>) -> Result<()> {
    launch::close_game(&state).await
}

#[tauri::command]
async fn fetch_art(state: State<'_, AppState>, id: String) -> Result<Game> {
    let game_id = id.clone();
    let ((game, record), settings) = state
        .store
        .run(move |db| Ok((storage::game(db, &game_id)?, storage::settings(db)?)))
        .await?;
    let key = settings.steam_grid_db_key.as_deref().ok_or_else(|| {
        DeckError::new(
            "artKey",
            "Enter a SteamGridDB API key in Settings → SteamGridDB.",
        )
    })?;
    let fetched = state
        .artwork
        .fetch(&game.data.title, key, &record.original_art)
        .await?;
    let _guard = state.edit.lock().await;
    let updated = state
        .store
        .run(move |db| storage::set_fetched(db, &id, &game.data.title, fetched))
        .await?;
    Ok(state.game_urls(updated))
}

#[tauri::command]
async fn get_store_featured(state: State<'_, AppState>) -> Result<serde_json::Value> {
    state.store_service.steam_featured().await
}

#[tauri::command]
async fn search_store_games(state: State<'_, AppState>, term: String) -> Result<serde_json::Value> {
    state.store_service.steam_search(&term).await
}

#[tauri::command]
async fn get_store_game_details(
    state: State<'_, AppState>,
    app_id: String,
) -> Result<serde_json::Value> {
    state.store_service.steam_details(&app_id).await
}

#[tauri::command]
async fn get_store_deals(state: State<'_, AppState>) -> Result<serde_json::Value> {
    state.store_service.cheapshark_deals().await
}

#[tauri::command]
async fn get_store_vendor_list(state: State<'_, AppState>) -> Result<serde_json::Value> {
    state.store_service.cheapshark_stores().await
}

#[tauri::command]
async fn get_store_price_comparison(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<serde_json::Value> {
    state.store_service.cheapshark_game(&game_id).await
}

#[tauri::command]
async fn cache_store_image(state: State<'_, AppState>, url: String) -> Result<String> {
    state.store_service.cache_image(&url).await
}

#[tauri::command]
async fn resolve_cached_store_images(
    state: State<'_, AppState>,
    urls: Vec<String>,
) -> Result<std::collections::HashMap<String, String>> {
    Ok(state.store_service.resolve_cached_images(&urls).await)
}

#[tauri::command]
async fn get_store_wishlist(state: State<'_, AppState>) -> Result<Vec<String>> {
    state.store_service.wishlist().await
}

#[tauri::command]
async fn toggle_store_wishlist(state: State<'_, AppState>, app_id: String) -> Result<Vec<String>> {
    state.store_service.toggle_wishlist(&app_id).await
}

#[tauri::command]
async fn open_store_url(state: State<'_, AppState>, url: String) -> Result<()> {
    state.store_service.open_store_url(&url).await
}

#[tauri::command]
async fn get_media_apps(state: State<'_, AppState>) -> Result<Vec<MediaApp>> {
    launch::media_apps(&state.config_home, &state.data_home).await
}

#[tauri::command]
async fn launch_media_app(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    let running = state.running.lock().await;
    if running.is_some() {
        return Err(DeckError::new(
            "gameRunning",
            "Close the game before launching a media app.",
        ));
    }
    launch::launch_media(&app, &state, &id).await
}

#[tauri::command]
async fn get_system_status(state: State<'_, AppState>) -> Result<SystemStatus> {
    Ok(system::status(&state).await)
}

/// Colours from a game's art (its cached hero or grid URL), for the background behind it.
#[tauri::command]
async fn art_palette(state: State<'_, AppState>, url: String) -> Result<Option<art::Palette>> {
    let app_state = state.inner();
    // Decoding a large image takes a moment: keep it off the async workers.
    Ok(tokio::task::block_in_place(|| {
        app_state.artwork.palette_for(&url)
    }))
}

#[tauri::command]
async fn set_volume(state: State<'_, AppState>, value: u8) -> Result<()> {
    ensure_unlocked(&state)?;
    let _guard = state.volume_write.lock().await;
    system::set_volume(value).await?;
    state.refresh_status.notify_one();
    Ok(())
}

#[tauri::command]
async fn media_seek(state: State<'_, AppState>, offset_ms: i64) -> Result<()> {
    system::media_seek(&state.buses, offset_ms).await?;
    state.refresh_media.notify_one();
    Ok(())
}

#[tauri::command]
async fn media_players(state: State<'_, AppState>) -> Result<Vec<system::PlayerInfo>> {
    system::media_players(&state.buses).await
}

/// Chooses which player the media controls drive (none: whichever is playing).
#[tauri::command]
async fn set_media_player(state: State<'_, AppState>, name: Option<String>) -> Result<()> {
    if name
        .as_deref()
        .is_some_and(|name| !name.starts_with("org.mpris.MediaPlayer2."))
    {
        return Err(DeckError::new("mpris", "That isn't a media player."));
    }
    system::set_preferred_player(name);
    state.refresh_media.notify_one();
    Ok(())
}

#[tauri::command]
async fn media_control(state: State<'_, AppState>, action: MediaAction) -> Result<()> {
    system::media_control(&state.buses, action).await?;
    state.refresh_media.notify_one();
    Ok(())
}

#[tauri::command]
fn is_console_session() -> bool {
    ["CONSOLEPLUS_LOGIN_MODE", "PLAYDECK_LOGIN_MODE"]
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|mode| mode == "console"))
}

#[tauri::command]
fn is_window_shown(state: State<'_, AppState>) -> bool {
    state.is_window_visible()
}

#[tauri::command]
fn set_cursor_hidden(app: AppHandle, state: State<'_, AppState>, hidden: bool) -> Result<()> {
    *state
        .cursor_hidden
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = hidden;
    if let Ok(win) = window(&app) {
        let _ = win.set_cursor_visible(!hidden);
    }
    Ok(())
}

pub(crate) fn sync_controller_presence(state: &AppState, connected: bool) {
    *state
        .cursor_hidden
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = connected;
}

#[tauri::command]
async fn power_action(
    app: AppHandle,
    state: State<'_, AppState>,
    action: PowerAction,
) -> Result<()> {
    ensure_unlocked(&state)?;
    let subcommand = match action {
        PowerAction::Sleep => "suspend",
        PowerAction::Restart => "reboot",
        PowerAction::Shutdown => "poweroff",
        PowerAction::ExitToDesktop => {
            let running = state.running.lock().await;
            if is_console_session() {
                if running.is_some() {
                    return Err(DeckError::new(
                        "gameRunning",
                        "Close the game before signing out.",
                    ));
                }
                system::output("hyprctl", &["dispatch", "hl.dsp.exit()"]).await?;
                return Ok(());
            }
            // Over a running game, leaving hands the screen back to the game properly.
            if let Some(session) = running.as_ref() {
                if state.is_window_visible() && state.ready.lock().unwrap().game_mapped {
                    return hide_game_overlay(&app, &state, Some(session)).await;
                }
            }
            return hide_window(&app, &state);
        }
    };
    system::output("systemctl", &["--no-wall", "--no-block", subcommand]).await?;
    Ok(())
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<Settings> {
    state.store.run(|db| storage::settings(db)).await
}

#[tauri::command]
async fn save_settings(state: State<'_, AppState>, mut s: Settings) -> Result<()> {
    s.sound_volume = s.sound_volume.min(100);
    s.text_scale = s.text_scale.clamp(100, 150);
    s.normalize_control_center();
    s.normalize_library();
    s.normalize_themes();
    s.steam_grid_db_key = s
        .steam_grid_db_key
        .map(|key| key.trim().to_owned())
        .filter(|key| !key.is_empty());
    let lightweight = s.lightweight;
    state
        .store
        .run(move |db| storage::save_settings(db, s))
        .await?;
    if let Some(marker) = lightweight_marker() {
        let present = marker.exists();
        if lightweight && !present {
            if let Some(parent) = marker.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::write(&marker, b"").await?;
        } else if !lightweight && present {
            tokio::fs::remove_file(&marker).await?;
        }
    }
    Ok(())
}

/// Present while lightweight mode is on; read at startup, before WebKit starts.
pub fn lightweight_marker() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(config.join("consoleplus/lightweight"))
}

pub(crate) fn window(app: &AppHandle) -> Result<WebviewWindow> {
    app.get_webview_window("main")
        .ok_or_else(|| DeckError::missing("Window", "main"))
}

pub(crate) fn window_error(error: tauri::Error) -> DeckError {
    DeckError::new("window", error.to_string())
}

pub(crate) fn hide_window(app: &AppHandle, state: &AppState) -> Result<()> {
    let window = window(app)?;
    if !state.boxes.view().boxes.is_empty() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { boxes::on_shell_hidden(&app).await });
    }
    // Leaving fullscreen before hiding keeps the next Hyprland window interactive.
    let _ = window.set_fullscreen(false);
    if let Err(error) = window.hide() {
        window.minimize().map_err(|_| window_error(error))?;
    }
    state.activity(|activity| activity.visible = false);
    emit(app, "deck:shown", false);
    Ok(())
}

pub(crate) async fn show_window(app: &AppHandle, state: &AppState, fullscreen: bool) -> Result<()> {
    // Home covers the screen, so boxes wait out of sight.
    boxes::park_all(app).await;
    let window = window(app)?;
    let hide_cursor = *state
        .cursor_hidden
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _ = window.set_cursor_visible(!hide_cursor);
    window.show().map_err(window_error)?;
    let _ = window.unminimize();
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let _ = compositor::reset_hyprland_overlay(state).await;
    }
    window
        .set_fullscreen(fullscreen || is_console_session())
        .map_err(window_error)?;
    let _ = window.set_focus();
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let _ = compositor::focus_hyprland().await;
    }
    state.activity(|activity| activity.visible = true);
    emit(app, "deck:shown", true);
    Ok(())
}

async fn show_game_overlay(app: &AppHandle, state: &AppState) -> Result<()> {
    let on_hyprland = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
    let window = window(app)?;
    let mut prior_game_fs = 0;
    if on_hyprland {
        let observed = compositor::query_game_fullscreen_mode(state).await;
        prior_game_fs = *state
            .game_fullscreen
            .lock()
            .unwrap()
            .get_or_insert(observed);
        compositor::suppress_hyprland_unfullscreen(state).await;
    }
    emit(app, "game:overlay", true);
    let hide_cursor = *state
        .cursor_hidden
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _ = window.set_cursor_visible(!hide_cursor);
    let _ = window.set_fullscreen(false);
    let presented = async {
        window.show().map_err(window_error)?;
        let _ = window.unminimize();
        let _ = window.set_focus();
        if on_hyprland {
            compositor::present_hyprland_overlay(state, prior_game_fs).await?;
        }
        Ok(())
    }
    .await;
    if let Err(error) = presented {
        let _ = hide_game_overlay(app, state, None).await;
        return Err(error);
    }
    state.activity(|activity| {
        activity.visible = true;
        activity.game_mapped = true;
    });
    emit(app, "deck:shown", true);
    Ok(())
}

pub(crate) fn ensure_unlocked(state: &AppState) -> Result<()> {
    if state.ready.lock().unwrap().locked {
        return Err(DeckError::new(
            "locked",
            "Unlock the Linux session to use Console+.",
        ));
    }
    Ok(())
}

async fn watch_session_lock(app: AppHandle) {
    use futures_util::StreamExt;
    use zbus::{zvariant::OwnedObjectPath, Proxy};
    async fn watch(app: &AppHandle, state: &AppState) -> zbus::Result<()> {
        let bus = state.buses.system().await?;
        let manager = Proxy::new(
            bus,
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
        )
        .await?;
        let path: OwnedObjectPath = if let Ok(id) = std::env::var("XDG_SESSION_ID") {
            manager.call("GetSession", &(id,)).await?
        } else {
            manager
                .call("GetSessionByPID", &(std::process::id(),))
                .await?
        };
        let session = Proxy::new(
            bus,
            "org.freedesktop.login1",
            path,
            "org.freedesktop.login1.Session",
        )
        .await?;
        let mut hints = session.receive_property_changed::<bool>("LockedHint").await;
        let publish = |locked| {
            state.activity(|activity| activity.locked = locked);
            emit(app, "session:locked", locked);
        };
        publish(session.get_property::<bool>("LockedHint").await?);
        while let Some(hint) = hints.next().await {
            publish(hint.get().await?);
        }
        Ok(())
    }
    let state = app.state::<AppState>();
    if let Err(error) = watch(&app, &state).await {
        eprintln!("Console+: session lock status: {error}");
    }
}

#[tauri::command]
fn get_controller_link(state: State<'_, AppState>) -> reconnect::Link {
    *state.link.borrow()
}

async fn resolve_active_game_window(
    state: &AppState,
    session: Option<&launch::RunningSession>,
) -> Option<String> {
    if let Some(session) = session {
        if let Some(live) = platform::tracking::find_window(&session.unit, &session.tracking).await
        {
            *state.game_window.lock().unwrap() = Some(live.clone());
            return Some(live);
        }
    }
    state.game_window.lock().unwrap().clone()
}

async fn hide_game_overlay(
    app: &AppHandle,
    state: &AppState,
    session: Option<&launch::RunningSession>,
) -> Result<()> {
    let on_hyprland = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
    if on_hyprland {
        compositor::unpin_shell().await?;
    }
    hide_window(app, state)?;
    emit(app, "game:overlay", false);
    let focus = if let Some(address) = resolve_active_game_window(state, session).await {
        compositor::resume_game_window(state, &address).await
    } else {
        Ok(())
    };
    if on_hyprland {
        compositor::restore_hyprland_unfullscreen(state).await;
    }
    focus
}

#[tauri::command]
async fn resume_game(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    ensure_unlocked(&state)?;
    let running = state.running.lock().await;
    if let Some(session) = running.as_ref() {
        if state.is_window_visible() && state.ready.lock().unwrap().game_mapped {
            hide_game_overlay(&app, &state, Some(session)).await?;
        }
    }
    Ok(())
}

async fn toggle(app: AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    ensure_unlocked(&state)?;
    let running = state.running.lock().await;
    if let Some(session) = running.as_ref() {
        if state.ready.lock().unwrap().game_mapped {
            if state.is_window_visible() {
                return hide_game_overlay(&app, &state, Some(session)).await;
            }
            let _ = resolve_active_game_window(&state, Some(session)).await;
            return show_game_overlay(&app, &state).await;
        }
        return show_window(&app, &state, true).await;
    }
    if state.is_window_visible() {
        hide_window(&app, &state)
    } else {
        let settings = state.store.run(|db| storage::settings(db)).await?;
        show_window(&app, &state, settings.start_fullscreen).await
    }
}

pub(crate) fn wake_from_controller(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if ensure_unlocked(&state).is_err() {
            return;
        }
        // PS over the app keyboard puts it away first.
        if osk::is_open() {
            osk::close(&app).await;
            return;
        }
        if state.boxes.is_showing() && !state.shell_has_focus() {
            boxes::open_menu(&app).await;
            return;
        }
        let running = state.running.lock().await;
        if let Some(session) = running.as_ref() {
            if !state.ready.lock().unwrap().game_mapped {
                if !state.shell_has_focus() {
                    let _ = show_window(&app, &state, true).await;
                }
            } else if !state.shell_has_focus() {
                let _ = resolve_active_game_window(&state, Some(session)).await;
                if let Err(error) = show_game_overlay(&app, &state).await {
                    eprintln!("Console+: opening in-game overlay from PS button: {error}");
                }
            }
            return;
        }
        if state.shell_has_focus() {
            return;
        }
        let settings = state
            .store
            .run(|db| storage::settings(db))
            .await
            .unwrap_or_default();
        if let Err(error) = show_window(&app, &state, settings.start_fullscreen).await {
            eprintln!("Console+: waking from PS button: {error}");
        }
    });
}

pub(crate) fn go_home_from_controller(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if ensure_unlocked(&state).is_err() {
            return;
        }
        if state.boxes.is_showing() {
            boxes::go_home(&app).await;
            return;
        }
        let running = state.running.lock().await;
        if let Some(session) = running.as_ref() {
            if !state.is_window_visible() {
                let _ = resolve_active_game_window(&state, Some(session)).await;
                if let Err(error) = show_game_overlay(&app, &state).await {
                    eprintln!("Console+: opening Home over game from PS button: {error}");
                    return;
                }
            }
            emit(&app, "game:home", true);
        }
    });
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(
        app,
        "tray_toggle",
        "Show / Hide Console+",
        true,
        None::<&str>,
    )?;
    let hide_item = MenuItem::with_id(app, "tray_hide", "Hide to Background", true, None::<&str>)?;
    let kill_game_item = MenuItem::with_id(
        app,
        "tray_kill_game",
        "Kill Running Game",
        true,
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "tray_quit", "Close Console+", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&show_item, &hide_item, &kill_game_item, &sep, &quit_item],
    )?;

    let mut builder = TrayIconBuilder::with_id("consoleplus-ps")
        .menu(&menu)
        .tooltip("Console+")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let app = app.clone();
            match event.id().as_ref() {
                "tray_toggle" => {
                    tauri::async_runtime::spawn(async move {
                        if let Err(error) = toggle(app).await {
                            eprintln!("Console+: tray toggle: {error}");
                        }
                    });
                }
                "tray_hide" => {
                    tauri::async_runtime::spawn(async move {
                        let state = app.state::<AppState>();
                        let running = state.running.lock().await;
                        if let Some(session) = running.as_ref() {
                            let _ = hide_game_overlay(&app, &state, Some(session)).await;
                        } else {
                            let _ = hide_window(&app, &state);
                        }
                    });
                }
                "tray_kill_game" => {
                    tauri::async_runtime::spawn(async move {
                        let state = app.state::<AppState>();
                        if let Err(error) = launch::close_game(&state).await {
                            eprintln!("Console+: tray kill game: {error}");
                        }
                    });
                }
                "tray_quit" => {
                    tauri::async_runtime::spawn(async move {
                        let state = app.state::<AppState>();
                        let _ = launch::close_game(&state).await;
                        app.exit(0);
                    });
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = toggle(app).await {
                        eprintln!("Console+: tray click: {error}");
                    }
                });
            }
        });

    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-ps.png"))
        .ok()
        .or_else(|| app.default_window_icon().cloned());
    if let Some(icon) = icon {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

pub fn run() {
    let start_hidden = std::env::args().any(|arg| arg == "--background");
    let state = AppState::new().unwrap_or_else(|error| {
        eprintln!("Console+: {error}");
        std::process::exit(1);
    });
    tauri::Builder::default()
        // Theme and plugin files, for the app and their sandboxed frames (themes.rs).
        .register_asynchronous_uri_scheme_protocol(themes::SCHEME, |context, request, responder| {
            let data_home = context.app_handle().state::<AppState>().data_home.clone();
            let path = request.uri().path().to_owned();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(themes::respond(&data_home, &path));
            });
        })
        .register_uri_scheme_protocol("consoleplus-icon", |context, request| {
            let state = context.app_handle().state::<AppState>();
            desktop::icon_response(&state.app_icons, request.uri().path())
        })
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if args.iter().any(|arg| arg == "--background") {
                    return;
                }
                let result = if args.iter().any(|arg| arg == "--toggle") {
                    toggle(app).await
                } else {
                    let state = app.state::<AppState>();
                    if state.boxes.is_showing() && !state.shell_has_focus() {
                        boxes::open_menu(&app).await;
                        return;
                    }
                    let running = state.running.lock().await;
                    if running.is_some() {
                        drop(running);
                        if let Err(error) = toggle(app.clone()).await {
                            eprintln!("Console+: {error}");
                        }
                        return;
                    }
                    let settings = state
                        .store
                        .run(|db| storage::settings(db))
                        .await
                        .unwrap_or_default();
                    show_window(&app, &state, settings.start_fullscreen).await
                };
                if let Err(error) = result {
                    eprintln!("Console+: {error}");
                }
            });
        }))
        .manage(state)
        .on_window_event(|win, event| {
            if let tauri::WindowEvent::Focused(focused) = event {
                win.state::<AppState>()
                    .activity(|activity| activity.focused = *focused);
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Keep the background PS-button standby daemon alive when closed via Super+Q / Alt+F4
                api.prevent_close();
                let app = win.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<AppState>();
                    let running = state.running.lock().await;
                    if let Some(session) = running.as_ref() {
                        let _ = hide_game_overlay(&app, &state, Some(session)).await;
                    } else {
                        let _ = hide_window(&app, &state);
                    }
                });
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            let _ = std::fs::create_dir_all(state.artwork.directory());
            let _ = std::fs::create_dir_all(state.artwork.media_directory());
            let _ = std::fs::create_dir_all(state.store_service.image_directory());
            app.asset_protocol_scope()
                .allow_directory(state.artwork.directory(), true)?;
            app.asset_protocol_scope()
                .allow_directory(state.artwork.media_directory(), true)?;
            app.asset_protocol_scope()
                .allow_directory(state.store_service.image_directory(), true)?;

            if let Err(error) = setup_tray(app) {
                eprintln!("Console+: tray setup: {error}");
            }

            // Boxes left parked by an earlier run (a crash or restart) would be out of reach.
            if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
                tauri::async_runtime::spawn(platform::windows::release_parked());
            }

            // Password prompts from polkit, inside the console UI (Console+ session only).
            polkit::start(app.handle());
            media_remote::start(app.handle().clone());
            tauri::async_runtime::spawn(remote::restore(app.handle().clone()));
            tauri::async_runtime::spawn(equalizer::restore(
                app.state::<AppState>().config_home.clone(),
            ));

            if !start_hidden {
                tauri::async_runtime::spawn(async move {
                    let state = handle.state::<AppState>();
                    if let Err(error) = desktop::recover_display_preview().await {
                        eprintln!("Console+: display preview recovery: {error}");
                    }
                    if launch::recover_game(&handle).await {
                        if let Ok(Some(game)) =
                            launch::running_game(handle.state::<AppState>()).await
                        {
                            emit(&handle, "game:recovered", game);
                        }
                        if state.ready.lock().unwrap().game_mapped {
                            return;
                        }
                    }
                    let settings = match state.store.run(|db| storage::settings(db)).await {
                        Ok(settings) => settings,
                        Err(error) => {
                            eprintln!("Console+: settings: {error}");
                            Settings::default()
                        }
                    };
                    let _guard = state.running.lock().await;
                    if state.ready.lock().unwrap().game_mapped {
                        return;
                    }
                    if let Err(error) =
                        show_window(&handle, &state, settings.start_fullscreen).await
                    {
                        eprintln!("Console+: showing main window: {error}");
                    }
                });
            }
            if is_console_session() {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    match notifications::serve(handle).await {
                        Ok(connection) => {
                            std::future::pending::<()>().await;
                            drop(connection);
                        }
                        Err(error) => eprintln!("Console+: notification service: {error}"),
                    }
                });
            }
            tauri::async_runtime::spawn(watch_session_lock(app.handle().clone()));
            tauri::async_runtime::spawn(reconnect::watch(app.handle().clone()));
            tauri::async_runtime::spawn(system::watch_status(app.handle().clone()));
            tauri::async_runtime::spawn(system::watch_media(app.handle().clone()));
            tauri::async_runtime::spawn(drives::watch_mounts(app.handle().clone()));
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("consoleplus-controller".into())
                .spawn(move || controller::run(handle))?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_games,
            get_game_stats,
            get_activity_summary,
            get_achievements,
            set_ra_game_id,
            achievements::sync_achievements,
            add_game,
            update_game,
            remove_game,
            launch_game,
            launch::running_game,
            drives::game_drive,
            close_game,
            get_controller_link,
            resume_game,
            fetch_art,
            get_store_featured,
            search_store_games,
            get_store_game_details,
            get_store_deals,
            get_store_vendor_list,
            get_store_price_comparison,
            cache_store_image,
            resolve_cached_store_images,
            get_store_wishlist,
            toggle_store_wishlist,
            open_store_url,
            get_media_apps,
            launch_media_app,
            get_system_status,
            notifications::desktop_notifications,
            desktop::desktop_apps,
            desktop::launch_desktop_app,
            boxes::app_boxes,
            power::power_profiles,
            power::set_power_profile,
            polkit::polkit_respond,
            osk::open_osk,
            osk::close_osk,
            osk::osk_type,
            osk::osk_key,
            controller::unmapped_controllers,
            controller::controller_capture,
            controller::save_controller_mapping,
            perf::perf_snapshot,
            perf::perf_overlay_state,
            perf::set_perf_overlay_live,
            equalizer::equalizer_state,
            equalizer::set_equalizer,
            equalizer::set_equalizer_preset,
            equalizer::set_equalizer_gains,
            devices::radios,
            devices::set_wifi_radio,
            devices::disconnect_wifi,
            devices::set_bluetooth_power,
            system_settings::external_displays,
            system_settings::set_external_brightness,
            desktop_mode::desktop_mode_state,
            desktop_mode::set_desktop_component,
            desktop_mode::enter_desktop_mode,
            desktop_mode::exit_desktop_mode,
            library::library_sources,
            library::grant_emulator_access,
            library::rescan_library,
            library::apply_emulator_choices,
            cloud::cloud_services,
            cloud::open_cloud_service,
            cloud::add_cloud_game,
            media_library::media_library,
            media_library::play_video,
            media_library::music_url,
            remote::remote_state,
            remote::set_phone_remote,
            remote::start_remote_pairing,
            remote::remove_remote_device,
            themes::packages,
            themes::theme_style,
            themes::marketplace,
            themes::install_from_catalog,
            themes::install_package_file,
            themes::remove_package,
            art_palette,
            polkit::polkit_cancel,
            system_settings::about_system,
            system_settings::storage_usage,
            system_settings::battery_state,
            system_settings::light_state,
            system_settings::set_brightness,
            system_settings::set_night_light,
            system_settings::date_time,
            system_settings::timezones,
            system_settings::set_timezone,
            system_settings::set_ntp,
            system_settings::default_apps,
            system_settings::set_default_app,
            system_settings::input_settings,
            system_settings::save_input_settings,
            boxes::set_app_box_frame,
            boxes::set_app_box_layout,
            boxes::show_app_box,
            boxes::app_boxes_home,
            boxes::open_app_box_menu,
            boxes::close_app_box,
            desktop::desktop_windows,
            desktop::switch_desktop_window,
            desktop::displays,
            desktop::preview_display,
            desktop::finish_display,
            devices::audio_state,
            devices::select_audio,
            devices::mute_microphone,
            devices::network_state,
            devices::connect_network,
            devices::bluetooth_state,
            devices::connect_bluetooth,
            devices::disconnect_bluetooth,
            devices::forget_bluetooth,
            devices::confirm_bluetooth,
            set_volume,
            media_control,
            media_seek,
            media_players,
            set_media_player,
            is_console_session,
            is_window_shown,
            set_cursor_hidden,
            power_action,
            get_settings,
            save_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Console+");
}
