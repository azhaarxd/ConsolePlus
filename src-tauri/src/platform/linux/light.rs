//! Screen brightness (backlight) and night light (hyprsunset).

use crate::{
    model::{DeckError, Result},
    system,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use zbus::{Connection, Proxy};

const BACKLIGHT: &str = "/sys/class/backlight";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Brightness {
    pub device: String,
    pub percent: u8,
}

async fn read_number(path: PathBuf) -> Option<u32> {
    tokio::fs::read_to_string(path)
        .await
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The backlight that drives the panel: firmware interfaces first, then platform, then raw
/// GPU ones, as the kernel documents.
async fn backlight_device(root: &Path) -> Option<String> {
    let mut entries = tokio::fs::read_dir(root).await.ok()?;
    let mut best: Option<(u8, String)> = None;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rank = match tokio::fs::read_to_string(entry.path().join("type"))
            .await
            .as_deref()
            .map(str::trim)
        {
            Ok("firmware") => 0,
            Ok("platform") => 1,
            _ => 2,
        };
        if best.as_ref().is_none_or(|(best_rank, _)| rank < *best_rank) {
            best = Some((rank, name));
        }
    }
    best.map(|(_, name)| name)
}

pub async fn brightness() -> Option<Brightness> {
    let root = Path::new(BACKLIGHT);
    let device = backlight_device(root).await?;
    let current = read_number(root.join(&device).join("brightness")).await?;
    let max = read_number(root.join(&device).join("max_brightness"))
        .await
        .filter(|max| *max > 0)?;
    let percent = ((u64::from(current) * 100 + u64::from(max) / 2) / u64::from(max)).min(100) as u8;
    Some(Brightness { device, percent })
}

pub async fn set_brightness(percent: u8) -> Result<()> {
    let root = Path::new(BACKLIGHT);
    let device = backlight_device(root).await.ok_or_else(|| {
        DeckError::new(
            "brightness",
            "This display's brightness can't be changed here.",
        )
    })?;
    let max = read_number(root.join(&device).join("max_brightness"))
        .await
        .filter(|max| *max > 0)
        .ok_or_else(|| DeckError::new("brightness", "The backlight didn't report its range."))?;
    // Never fully dark: a 0 backlight looks like a dead screen.
    let value = (u64::from(max) * u64::from(percent.clamp(1, 100)) / 100).max(1) as u32;
    // logind lets the active session's user set the backlight without root.
    let via_logind = async {
        let bus = Connection::system().await.ok()?;
        let session = Proxy::new(
            &bus,
            "org.freedesktop.login1",
            "/org/freedesktop/login1/session/auto",
            "org.freedesktop.login1.Session",
        )
        .await
        .ok()?;
        session
            .call::<_, _, ()>("SetBrightness", &("backlight", device.as_str(), value))
            .await
            .ok()
    };
    if via_logind.await.is_some() {
        return Ok(());
    }
    system::output(
        "brightnessctl",
        &["--device", &device, "set", &value.to_string()],
    )
    .await
    .map(|_| ())
    .map_err(|error| {
        DeckError::new(
            "brightness",
            format!("Couldn't change the brightness: {error}"),
        )
    })
}

/// Night light through hyprsunset's IPC. Only `temperature` is queried, because the other
/// commands act even when given no value.
pub async fn night_light() -> Option<u32> {
    let out = system::output("hyprctl", &["hyprsunset", "temperature"])
        .await
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Warms the screen to `kelvin`, or, given None, removes the tint.
pub async fn set_night_light(kelvin: Option<u32>) -> Result<()> {
    if night_light().await.is_none() {
        return Err(DeckError::new(
            "nightLight",
            "Night light needs hyprsunset running.",
        ));
    }
    let out = match kelvin {
        Some(kelvin) => {
            let kelvin = kelvin.clamp(1000, 6500).to_string();
            system::output("hyprctl", &["hyprsunset", "temperature", &kelvin]).await
        }
        None => system::output("hyprctl", &["hyprsunset", "identity"]).await,
    };
    out.map(|_| ()).map_err(|error| {
        DeckError::new(
            "nightLight",
            format!("Couldn't change night light: {error}"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_firmware_backlights() {
        let root = tempfile::tempdir().unwrap();
        for (name, kind) in [
            ("intel_backlight", "raw"),
            ("acpi_video0", "firmware"),
            ("nvidia_0", "raw"),
        ] {
            std::fs::create_dir(root.path().join(name)).unwrap();
            std::fs::write(root.path().join(name).join("type"), format!("{kind}\n")).unwrap();
        }
        let found = tauri::async_runtime::block_on(backlight_device(root.path()));
        assert_eq!(found.as_deref(), Some("acpi_video0"));
    }
}
