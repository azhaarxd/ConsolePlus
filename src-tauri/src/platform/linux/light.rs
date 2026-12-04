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

// ---------------------------------------------------------------------------
// External monitors over DDC/CI (ddcutil). The user needs access to /dev/i2c-* (the i2c
// group); detection probes every bus, so it is remembered for a minute.
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalDisplay {
    pub bus: u32,
    pub name: String,
    /// None when the monitor didn't answer.
    pub percent: Option<u8>,
}

/// When the lights were last looked for, and what was found.
type Detected = (std::time::Instant, Vec<(u32, String)>);
static DETECTED: std::sync::Mutex<Option<Detected>> = std::sync::Mutex::new(None);

/// The buses and names of the monitors `ddcutil detect --terse` lists as usable.
fn parse_detect(text: &str) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    let mut usable = false;
    let mut bus = None;
    let mut finish = |usable: bool, bus: &mut Option<u32>, name: Option<String>| {
        if let (true, Some(number)) = (usable, bus.take()) {
            found.push((
                number,
                name.unwrap_or_else(|| format!("Display on bus {number}")),
            ));
        }
    };
    let mut name = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if !line.starts_with(char::is_whitespace) && !trimmed.is_empty() {
            finish(usable, &mut bus, name.take());
            usable = trimmed.starts_with("Display ");
            continue;
        }
        if let Some(path) = trimmed.strip_prefix("I2C bus:") {
            bus = path
                .trim()
                .strip_prefix("/dev/i2c-")
                .and_then(|n| n.parse().ok());
        } else if let Some(monitor) = trimmed.strip_prefix("Monitor:") {
            // MFG:model:serial
            let model = monitor.trim().split(':').nth(1).unwrap_or("").trim();
            if !model.is_empty() {
                name = Some(model.to_owned());
            }
        }
    }
    finish(usable, &mut bus, name.take());
    found
}

/// Current and maximum from `ddcutil getvcp 10 --terse`: "VCP 10 C 50 100".
fn parse_getvcp(text: &str) -> Option<(u32, u32)> {
    let line = text.lines().find(|line| line.starts_with("VCP 10 C "))?;
    let mut fields = line.split_whitespace().skip(3);
    let current = fields.next()?.parse().ok()?;
    let max = fields.next()?.parse().ok().filter(|max: &u32| *max > 0)?;
    Some((current, max))
}

async fn ddcutil(args: &[&str]) -> Option<String> {
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        tokio::process::Command::new("ddcutil")
            .args(args)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

async fn detected() -> Vec<(u32, String)> {
    if let Some((at, list)) = DETECTED.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if at.elapsed() < std::time::Duration::from_secs(60) {
            return list.clone();
        }
    }
    let list = parse_detect(&ddcutil(&["detect", "--terse"]).await.unwrap_or_default());
    *DETECTED.lock().unwrap_or_else(|e| e.into_inner()) =
        Some((std::time::Instant::now(), list.clone()));
    list
}

pub async fn external_displays() -> Vec<ExternalDisplay> {
    if !Path::new("/usr/bin/ddcutil").exists() {
        return Vec::new();
    }
    let mut displays = Vec::new();
    for (bus, name) in detected().await {
        let percent = ddcutil(&["--bus", &bus.to_string(), "getvcp", "10", "--terse"])
            .await
            .as_deref()
            .and_then(parse_getvcp)
            .map(|(current, max)| ((current * 100 + max / 2) / max).min(100) as u8);
        displays.push(ExternalDisplay { bus, name, percent });
    }
    displays
}

pub async fn set_external_brightness(bus: u32, percent: u8) -> Result<()> {
    if !detected().await.iter().any(|(known, _)| *known == bus) {
        return Err(DeckError::new(
            "brightness",
            "That monitor is no longer connected.",
        ));
    }
    let bus = bus.to_string();
    let max = ddcutil(&["--bus", &bus, "getvcp", "10", "--terse"])
        .await
        .as_deref()
        .and_then(parse_getvcp)
        .map_or(100, |(_, max)| max);
    let value = (u64::from(max) * u64::from(percent.min(100)) / 100).to_string();
    let out = tokio::process::Command::new("ddcutil")
        .args(["--bus", &bus, "setvcp", "10", &value])
        .kill_on_drop(true)
        .output()
        .await?;
    if out.status.success() {
        Ok(())
    } else {
        Err(DeckError::new(
            "brightness",
            "The monitor didn't accept the brightness. Check DDC/CI is on in its menu.",
        ))
    }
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

    #[test]
    fn reads_ddcutil_output() {
        let detect = "Invalid display\n   I2C bus:          /dev/i2c-9\n   DRM connector:    card1-eDP-1\n   Monitor:          CSW:MNG007QX2-2:\n\nDisplay 1\n   I2C bus:          /dev/i2c-5\n   DRM connector:    card0-DP-1\n   Monitor:          DEL:DELL U2415:7MT0\n\nDisplay 2\n   I2C bus:          /dev/i2c-6\n   Monitor:          ::\n";
        assert_eq!(
            parse_detect(detect),
            vec![
                (5, "DELL U2415".to_owned()),
                (6, "Display on bus 6".to_owned())
            ]
        );
        assert_eq!(parse_getvcp("VCP 10 C 50 100\n"), Some((50, 100)));
        assert_eq!(parse_getvcp("VCP 10 ERR\n"), None);
        assert_eq!(parse_getvcp("VCP 10 C 5 0\n"), None);
    }
}
