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
