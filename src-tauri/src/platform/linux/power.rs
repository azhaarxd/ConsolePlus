//! Power profiles through power-profiles-daemon (also tuned-ppd, which offers the same API).

use crate::model::{DeckError, Result};
use serde::Serialize;
use std::collections::HashMap;
use zbus::{zvariant::OwnedValue, Connection, Proxy};

/// The current name of the service, then the name older daemons use.
const SERVICES: [(&str, &str); 2] = [
    (
        "org.freedesktop.UPower.PowerProfiles",
        "/org/freedesktop/UPower/PowerProfiles",
    ),
    ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles"),
];

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerProfiles {
    /// `power-saver`, `balanced` or `performance`.
    pub active: String,
    pub available: Vec<String>,
}

async fn proxy() -> Option<Proxy<'static>> {
    let bus = Connection::system().await.ok()?;
    for (service, path) in SERVICES {
        let Ok(proxy) = Proxy::new(&bus, service, path, service).await else {
            continue;
        };
        if proxy.get_property::<String>("ActiveProfile").await.is_ok() {
            return Some(proxy);
        }
    }
    None
}

fn profile_names(profiles: Vec<HashMap<String, OwnedValue>>) -> Vec<String> {
    profiles
        .into_iter()
        .filter_map(|profile| String::try_from(profile.get("Profile")?.try_clone().ok()?).ok())
        .collect()
}

/// None when no profile daemon is running.
pub async fn profiles() -> Option<PowerProfiles> {
    let proxy = proxy().await?;
    let active = proxy.get_property::<String>("ActiveProfile").await.ok()?;
    let available = proxy
        .get_property::<Vec<HashMap<String, OwnedValue>>>("Profiles")
        .await
        .map(profile_names)
        .unwrap_or_default();
    Some(PowerProfiles { active, available })
}

pub async fn set_profile(name: &str) -> Result<()> {
    let proxy = proxy().await.ok_or_else(|| {
        DeckError::new("power", "Power profiles aren't available on this system.")
    })?;
    proxy
        .set_property("ActiveProfile", name)
        .await
        .map_err(|error| {
            DeckError::new(
                "power",
                format!("Couldn't change the power profile: {error}"),
            )
        })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub percent: u8,
    /// charging, discharging, full or other.
    pub state: &'static str,
    /// Seconds until empty (discharging) or full (charging), when UPower estimates it.
    pub seconds_left: Option<i64>,
}

/// The battery as UPower combines it (all batteries together). None on desktops.
pub async fn battery() -> Option<Battery> {
    let bus = Connection::system().await.ok()?;
    let device = Proxy::new(
        &bus,
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower/devices/DisplayDevice",
        "org.freedesktop.UPower.Device",
    )
    .await
    .ok()?;
    if !device
        .get_property::<bool>("IsPresent")
        .await
        .unwrap_or(false)
    {
        return None;
    }
    let percent = device
        .get_property::<f64>("Percentage")
        .await
        .ok()?
        .round()
        .clamp(0.0, 100.0) as u8;
    let state = match device.get_property::<u32>("State").await.unwrap_or(0) {
        1 | 5 => "charging",
        2 | 6 => "discharging",
        4 => "full",
        _ => "other",
    };
    let seconds = match state {
        "charging" => device.get_property::<i64>("TimeToFull").await.ok(),
        "discharging" => device.get_property::<i64>("TimeToEmpty").await.ok(),
        _ => None,
    };
    Some(Battery {
        percent,
        state,
        seconds_left: seconds.filter(|seconds| *seconds > 0),
    })
}
