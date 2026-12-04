//! Settings pages for the system itself: About, Storage, Power and Battery, Brightness and
//! Night Light, Date and Time, Keyboard/Mouse/Touchpad and Default Apps.

use crate::{
    model::Result,
    platform::{
        datetime::{self, DateTime},
        defaults::{self, Role},
        input::{self, InputSettings, Layout},
        light::{self, Brightness},
        power::{self, Battery},
        sysinfo::{self, About, Volume},
    },
    AppState,
};
use serde::Serialize;
use tauri::State;

#[tauri::command]
pub async fn about_system() -> About {
    sysinfo::about().await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Storage {
    pub volumes: Vec<Volume>,
    /// Artwork, the library database and caches Console+ keeps.
    pub consoleplus_bytes: u64,
}

#[tauri::command]
pub async fn storage_usage(state: State<'_, AppState>) -> Result<Storage> {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| home.join(".cache"));
    let data = state.data_home.join("consoleplus");
    let webview = state.data_home.join("com.consoleplus.launcher");
    let cache = cache.join("consoleplus");
    Ok(Storage {
        volumes: sysinfo::volumes(&home).await,
        consoleplus_bytes: sysinfo::usage(&[&data, &webview, &cache]).await,
    })
}

#[tauri::command]
pub async fn battery_state() -> Option<Battery> {
    power::battery().await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LightState {
    pub brightness: Option<Brightness>,
    /// The night light's colour temperature; 6500 K or more means off. None without
    /// hyprsunset.
    pub night_light: Option<u32>,
}

#[tauri::command]
pub async fn light_state() -> LightState {
    LightState {
        brightness: light::brightness().await,
        night_light: light::night_light().await,
    }
}

/// External monitors whose brightness DDC/CI controls. Slow the first time (each bus is
/// probed), so the display sheet asks for it separately.
#[tauri::command]
pub async fn external_displays() -> Vec<light::ExternalDisplay> {
    light::external_displays().await
}

#[tauri::command]
pub async fn set_external_brightness(
    state: State<'_, AppState>,
    bus: u32,
    percent: u8,
) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    light::set_external_brightness(bus, percent).await
}

#[tauri::command]
pub async fn set_brightness(state: State<'_, AppState>, percent: u8) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    light::set_brightness(percent).await
}

#[tauri::command]
pub async fn set_night_light(state: State<'_, AppState>, kelvin: Option<u32>) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    light::set_night_light(kelvin).await
}

#[tauri::command]
pub async fn date_time() -> Result<DateTime> {
    datetime::state().await
}

#[tauri::command]
pub async fn timezones() -> Result<Vec<String>> {
    datetime::timezones().await
}

#[tauri::command]
pub async fn set_timezone(state: State<'_, AppState>, timezone: String) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    datetime::set_timezone(&timezone).await
}

#[tauri::command]
pub async fn set_ntp(state: State<'_, AppState>, enabled: bool) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    datetime::set_ntp(enabled).await
}

#[tauri::command]
pub async fn default_apps() -> Result<Vec<Role>> {
    defaults::roles().await
}

#[tauri::command]
pub async fn set_default_app(state: State<'_, AppState>, role: String, app: String) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    defaults::set(&role, &app).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputState {
    pub settings: InputSettings,
    pub layouts: Vec<Layout>,
    /// Inside the Console+ session changes apply at once; elsewhere they wait for it.
    pub live: bool,
}

#[tauri::command]
pub async fn input_settings(state: State<'_, AppState>) -> Result<InputState> {
    Ok(InputState {
        settings: input::load(&state.config_home).await,
        layouts: input::layouts().await,
        live: crate::is_console_session(),
    })
}

#[tauri::command]
pub async fn save_input_settings(
    state: State<'_, AppState>,
    settings: InputSettings,
) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    input::save(&state.config_home, &settings, crate::is_console_session()).await
}
