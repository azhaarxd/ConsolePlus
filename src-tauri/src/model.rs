use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt};

pub type Result<T> = std::result::Result<T, DeckError>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckError {
    pub code: &'static str,
    pub message: String,
}

impl DeckError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn missing(kind: &str, id: &str) -> Self {
        Self::new("notFound", format!("{kind} {id} was not found."))
    }
}

impl fmt::Display for DeckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<std::io::Error> for DeckError {
    fn from(error: std::io::Error) -> Self {
        Self::new("io", error.to_string())
    }
}

impl From<rusqlite::Error> for DeckError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new("database", error.to_string())
    }
}

impl From<serde_json::Error> for DeckError {
    fn from(error: serde_json::Error) -> Self {
        Self::new("invalidData", error.to_string())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Custom,
    Lutris,
    Drive,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Art {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hero: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<String>,
}

impl Art {
    pub fn overlay(&self, fallback: &Self) -> Self {
        Self {
            grid: self.grid.clone().or_else(|| fallback.grid.clone()),
            hero: self.hero.clone().or_else(|| fallback.hero.clone()),
            logo: self.logo.clone().or_else(|| fallback.logo.clone()),
            music: self.music.clone().or_else(|| fallback.music.clone()),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGame {
    pub title: String,
    pub source: Source,
    pub launch_cmd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<BTreeMap<String, String>>,
    pub use_gamescope: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamescope_args: Option<String>,
    pub art: Art,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    #[serde(flatten)]
    pub data: NewGame,
    pub playtime_minutes: u64,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Effects {
    #[default]
    System,
    Full,
    Reduced,
    Off,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WakeTheme {
    #[default]
    Cobalt,
    Aurora,
    Violet,
    Ember,
}

/// What Console+ is set up for: which tab Home opens on, Do Not Disturb, the power profile and
/// how apps open. The frontend applies these when the mode changes.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Gaming,
    Entertainment,
    Productivity,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub accent_color: String,
    pub sound_volume: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steam_grid_db_key: Option<String>,
    pub start_fullscreen: bool,
    #[serde(default = "default_true")]
    pub home_music: bool,
    #[serde(default)]
    pub effects: Effects,
    #[serde(default)]
    pub wake_theme: WakeTheme,
    #[serde(default)]
    pub mode: Mode,
    /// Whose button labels prompts show; automatic follows the connected pad.
    #[serde(default)]
    pub button_prompts: ButtonPrompts,
    #[serde(default)]
    pub confirm_button: ConfirmButton,
    /// Text size in percent, 100 to 150.
    #[serde(default = "default_text_scale")]
    pub text_scale: u16,
    #[serde(default)]
    pub high_contrast: bool,
    /// Fewer effects and less memory, for older computers.
    #[serde(default)]
    pub lightweight: bool,
    /// MangoHud over games, and per game where it differs.
    #[serde(default)]
    pub perf_overlay: crate::perf::OverlayPreset,
    #[serde(default)]
    pub perf_overlay_games: std::collections::BTreeMap<String, crate::perf::OverlayPreset>,
    /// Control Center layout, in order; None means the default.
    #[serde(default)]
    pub cc_dock: Option<Vec<String>>,
    #[serde(default)]
    pub cc_cards: Option<Vec<String>>,
}

/// The Control Center's dock items and cards. Home and Power are always in the dock.
pub const CC_DOCK_ITEMS: [&str; 15] = [
    "home",
    "switcher",
    "notifications",
    "gamebase",
    "music",
    "sound",
    "mic",
    "network",
    "display",
    "battery",
    "performance",
    "accessories",
    "profile",
    "mode",
    "power",
];
pub const CC_CARDS: [&str; 5] = ["game", "trophies", "music", "status", "performance"];

impl Settings {
    /// Keeps the Control Center layout to known, unique entries, with Home first and Power
    /// last in the dock.
    pub fn normalize_control_center(&mut self) {
        fn known(list: &mut Vec<String>, allowed: &[&str]) {
            let mut seen = std::collections::HashSet::new();
            list.retain(|id| allowed.contains(&id.as_str()) && seen.insert(id.clone()));
        }
        if let Some(dock) = &mut self.cc_dock {
            known(dock, &CC_DOCK_ITEMS);
            dock.retain(|id| id != "home" && id != "power");
            dock.insert(0, "home".into());
            dock.push("power".into());
        }
        if let Some(cards) = &mut self.cc_cards {
            known(cards, &CC_CARDS);
        }
    }
}

fn default_text_scale() -> u16 {
    100
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ButtonPrompts {
    #[default]
    Auto,
    Playstation,
    Xbox,
    Nintendo,
    Generic,
}

/// Which face button confirms. Automatic is the right one on Nintendo pads, else the bottom.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ConfirmButton {
    #[default]
    Auto,
    South,
    East,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            accent_color: "#0070d1".into(),
            sound_volume: 75,
            steam_grid_db_key: None,
            start_fullscreen: true,
            home_music: true,
            effects: Effects::System,
            wake_theme: WakeTheme::Cobalt,
            mode: Mode::Gaming,
            button_prompts: ButtonPrompts::Auto,
            confirm_button: ConfirmButton::Auto,
            text_scale: default_text_scale(),
            high_contrast: false,
            lightweight: false,
            perf_overlay: Default::default(),
            perf_overlay_games: Default::default(),
            cc_dock: None,
            cc_cards: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Settings, WakeTheme};

    #[test]
    fn older_settings_default_to_the_cobalt_wake_theme() {
        let settings: Settings = serde_json::from_str(
            r##"{"accentColor":"#0070d1","soundVolume":75,"startFullscreen":true,"homeMusic":true}"##,
        )
        .unwrap();
        assert!(matches!(settings.wake_theme, WakeTheme::Cobalt));
        assert_eq!(settings.text_scale, 100);
        assert!(!settings.lightweight);
    }

    #[test]
    fn control_center_layout_keeps_home_and_power() {
        let mut settings = Settings {
            cc_dock: Some(
                ["power", "sound", "bogus", "sound", "home", "display"]
                    .map(String::from)
                    .to_vec(),
            ),
            cc_cards: Some(["status", "nope", "game", "status"].map(String::from).to_vec()),
            ..Settings::default()
        };
        settings.normalize_control_center();
        assert_eq!(
            settings.cc_dock.unwrap(),
            ["home", "sound", "display", "power"]
        );
        assert_eq!(settings.cc_cards.unwrap(), ["status", "game"]);
        let mut defaults = Settings::default();
        defaults.normalize_control_center();
        assert!(defaults.cc_dock.is_none() && defaults.cc_cards.is_none());
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaApp {
    pub id: String,
    pub name: String,
    pub launch_cmd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    pub volume: u8,
    pub muted: bool,
    pub wifi: Wifi,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery: Option<Battery>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controller: Option<Controller>,
}

#[derive(Clone, Default, PartialEq, Serialize)]
pub struct Wifi {
    pub connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ssid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strength: Option<u8>,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct Controller {
    pub connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery: Option<u8>,
    pub name: String,
    /// Whose button labels the pad has, for prompts.
    pub family: ControllerFamily,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ControllerFamily {
    #[default]
    Playstation,
    Xbox,
    Nintendo,
    Generic,
}

/// A gamepad SDL has no button layout for, until it's set up in Settings.
#[derive(Clone, PartialEq, Serialize)]
pub struct UnmappedPad {
    pub id: u32,
    pub name: String,
    pub guid: String,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct Track {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub art: Option<String>,
    pub playing: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundGame {
    pub title: String,
    pub path: String,
    pub suggested_cmd: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameEvent {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_minutes: Option<u64>,
}

#[derive(Clone, Serialize)]
pub struct InputEvent {
    pub button: &'static str,
    pub pressed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaAction {
    Play,
    Pause,
    Next,
    Prev,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PowerAction {
    Sleep,
    Restart,
    Shutdown,
    ExitToDesktop,
}

impl NewGame {
    pub fn validate(&self) -> Result<()> {
        if self.title.trim().is_empty() || self.launch_cmd.trim().is_empty() {
            return Err(DeckError::new(
                "invalidGame",
                "Enter a title and launch command.",
            ));
        }
        if let Some(date) = &self.last_played {
            chrono::DateTime::parse_from_rfc3339(date)
                .map_err(|_| DeckError::new("invalidGame", "Last played must be an ISO date."))?;
        }
        Ok(())
    }
}
