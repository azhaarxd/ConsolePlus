//! Time zone and network time through systemd-timedated. Changing either asks polkit, so the
//! calls are interactive: the session's authentication agent prompts when it has to.

use crate::model::{DeckError, Result};
use serde::Serialize;
use zbus::{Connection, Proxy};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DateTime {
    pub timezone: String,
    /// Time set automatically from the network.
    pub ntp: bool,
    pub can_ntp: bool,
}

fn failed(what: &str) -> impl Fn(zbus::Error) -> DeckError + '_ {
    move |error| DeckError::new("dateTime", format!("{what}: {error}"))
}

async fn timedated() -> Result<Proxy<'static>> {
    let bus = Connection::system()
        .await
        .map_err(failed("Couldn't reach the system bus"))?;
    Proxy::new(
        &bus,
        "org.freedesktop.timedate1",
        "/org/freedesktop/timedate1",
        "org.freedesktop.timedate1",
    )
    .await
    .map_err(failed("Couldn't reach timedated"))
}

pub async fn state() -> Result<DateTime> {
    let proxy = timedated().await?;
    Ok(DateTime {
        timezone: proxy
            .get_property("Timezone")
            .await
            .map_err(failed("Couldn't read the time zone"))?,
        ntp: proxy.get_property("NTP").await.unwrap_or(false),
        can_ntp: proxy.get_property("CanNTP").await.unwrap_or(false),
    })
}

pub async fn timezones() -> Result<Vec<String>> {
    timedated()
        .await?
        .call("ListTimezones", &())
        .await
        .map_err(failed("Couldn't list time zones"))
}

pub async fn set_timezone(timezone: &str) -> Result<()> {
    if !timezones().await?.iter().any(|known| known == timezone) {
        return Err(DeckError::new("dateTime", "Unknown time zone."));
    }
    timedated()
        .await?
        .call::<_, _, ()>("SetTimezone", &(timezone, true))
        .await
        .map_err(failed("Couldn't change the time zone"))
}

pub async fn set_ntp(enabled: bool) -> Result<()> {
    timedated()
        .await?
        .call::<_, _, ()>("SetNTP", &(enabled, true))
        .await
        .map_err(failed("Couldn't change automatic time"))
}
