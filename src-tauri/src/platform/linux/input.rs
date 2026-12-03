//! Keyboard, mouse and touchpad settings for the Console+ session. They're kept in
//! `consoleplus/session-input.json` and written out as `session-input.lua`, which the
//! session's Hyprland config loads at start; inside the session they also apply at once.
//! An ordinary desktop's own input config is never touched.

use crate::{
    model::{DeckError, Result},
    system,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InputSettings {
    pub kb_layout: String,
    pub kb_variant: String,
    /// Repeats per second.
    pub repeat_rate: u32,
    /// Milliseconds before a held key repeats.
    pub repeat_delay: u32,
    /// Pointer speed, -1 to 1.
    pub sensitivity: f32,
    pub natural_scroll: bool,
    pub touchpad_natural_scroll: bool,
    pub tap_to_click: bool,
    pub disable_while_typing: bool,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            kb_layout: "us".into(),
            kb_variant: String::new(),
            repeat_rate: 25,
            repeat_delay: 600,
            sensitivity: 0.0,
            natural_scroll: false,
            touchpad_natural_scroll: true,
            tap_to_click: true,
            disable_while_typing: true,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub id: String,
    pub name: String,
}

const XKB_RULES: &str = "/usr/share/X11/xkb/rules/base.lst";

/// Layouts from the "! layout" section of xkeyboard-config's rules list.
fn parse_layouts(text: &str) -> Vec<Layout> {
    text.lines()
        .skip_while(|line| line.trim() != "! layout")
        .skip(1)
        .take_while(|line| !line.starts_with('!'))
        .filter_map(|line| {
            let (id, name) = line.trim().split_once(char::is_whitespace)?;
            Some(Layout {
                id: id.to_string(),
                name: name.trim().to_string(),
            })
        })
        .collect()
}

pub async fn layouts() -> Vec<Layout> {
    let text = tokio::fs::read_to_string(XKB_RULES)
        .await
        .unwrap_or_default();
    let mut layouts = parse_layouts(&text);
    layouts.sort_by(|a, b| a.name.cmp(&b.name));
    layouts
}

fn plain(text: &str) -> bool {
    text.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

impl InputSettings {
    fn validate(&self, layouts: &[Layout]) -> Result<()> {
        if !layouts.iter().any(|layout| layout.id == self.kb_layout) {
            return Err(DeckError::new("input", "Unknown keyboard layout."));
        }
        if !plain(&self.kb_variant) {
            return Err(DeckError::new("input", "Invalid keyboard variant."));
        }
        if !(1..=100).contains(&self.repeat_rate) || !(100..=2000).contains(&self.repeat_delay) {
            return Err(DeckError::new("input", "Key repeat is out of range."));
        }
        if !(-1.0..=1.0).contains(&self.sensitivity) {
            return Err(DeckError::new("input", "Pointer speed is out of range."));
        }
        Ok(())
    }

    /// The Hyprland Lua that applies these settings. Values are validated first, so the
    /// strings are plain identifiers.
    fn lua(&self) -> String {
        format!(
            concat!(
                "hl.config({{ input = {{ kb_layout = \"{}\", kb_variant = \"{}\", repeat_rate = {}, repeat_delay = {}, ",
                "sensitivity = {:.2}, natural_scroll = {}, touchpad = {{ natural_scroll = {}, tap_to_click = {}, ",
                "disable_while_typing = {} }} }} }})"
            ),
            self.kb_layout,
            self.kb_variant,
            self.repeat_rate,
            self.repeat_delay,
            self.sensitivity,
            self.natural_scroll,
            self.touchpad_natural_scroll,
            self.tap_to_click,
            self.disable_while_typing,
        )
    }
}

fn json_path(config: &Path) -> PathBuf {
    config.join("consoleplus/session-input.json")
}

pub async fn load(config: &Path) -> InputSettings {
    tokio::fs::read(json_path(config))
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

async fn write_atomically(path: &Path, contents: &str) -> Result<()> {
    let temporary = path.with_extension("tmp");
    tokio::fs::write(&temporary, contents).await?;
    tokio::fs::rename(&temporary, path).await?;
    Ok(())
}

/// Saves the settings and, when `live` (inside the Console+ session), applies them now.
pub async fn save(config: &Path, settings: &InputSettings, live: bool) -> Result<()> {
    settings.validate(&layouts().await)?;
    let dir = config.join("consoleplus");
    tokio::fs::create_dir_all(&dir).await?;
    write_atomically(&json_path(config), &serde_json::to_string_pretty(settings)?).await?;
    let lua = settings.lua();
    write_atomically(
        &dir.join("session-input.lua"),
        &format!("-- Written by Console+ (Settings > Keyboard, Mouse and Touchpad).\n{lua}\n"),
    )
    .await?;
    if live {
        let out = system::output("hyprctl", &["eval", &lua]).await?;
        let reply = String::from_utf8_lossy(&out.stdout);
        if reply.trim() != "ok" {
            return Err(DeckError::new(
                "input",
                format!("Hyprland refused the input settings: {}", reply.trim()),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_xkb_layouts() {
        let text = "! model\n  pc105  Generic 105-key PC\n\n! layout\n  us              English (US)\n  de              German\n\n! variant\n  intl  us: English (intl)\n";
        let layouts = parse_layouts(text);
        assert_eq!(
            layouts.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(),
            ["us", "de"]
        );
        assert_eq!(layouts[0].name, "English (US)");
    }

    #[test]
    fn validates_then_writes_lua() {
        let layouts = vec![Layout {
            id: "us".into(),
            name: "English (US)".into(),
        }];
        let settings = InputSettings::default();
        settings.validate(&layouts).unwrap();
        assert_eq!(
            settings.lua(),
            "hl.config({ input = { kb_layout = \"us\", kb_variant = \"\", repeat_rate = 25, repeat_delay = 600, sensitivity = 0.00, natural_scroll = false, touchpad = { natural_scroll = true, tap_to_click = true, disable_while_typing = true } } })"
        );
        let evil = InputSettings {
            kb_variant: "\" }) os.exit() --".into(),
            ..settings.clone()
        };
        assert!(evil.validate(&layouts).is_err());
        let fast = InputSettings {
            repeat_rate: 0,
            ..settings
        };
        assert!(fast.validate(&layouts).is_err());
    }
}
