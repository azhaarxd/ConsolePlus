use crate::{
    art::Artwork,
    model::{Battery, DeckError, MediaAction, Result, SystemStatus, Track, Wifi},
    AppState,
};
use futures_util::StreamExt;
use std::{collections::HashMap, path::Path, process::Output, time::Duration};
use tauri::{AppHandle, Manager};
use tokio::{process::Command, sync::OnceCell};
use zbus::{
    fdo::DBusProxy,
    zvariant::{OwnedObjectPath, OwnedValue},
    Connection, MatchRule, MessageStream, Proxy,
};

const NM: &str = "org.freedesktop.NetworkManager";
const UPOWER: &str = "org.freedesktop.UPower";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PLAYER_PATH: &str = "/org/mpris/MediaPlayer2";

pub async fn output(program: &str, args: &[&str]) -> Result<Output> {
    checked(program, Command::new(program).args(args)).await
}

pub async fn checked(program: &str, command: &mut Command) -> Result<Output> {
    let output = tokio::time::timeout(
        Duration::from_secs(8),
        command.env("LC_ALL", "C").kill_on_drop(true).output(),
    )
    .await
    .map_err(|_| DeckError::new("timeout", format!("{program} timed out.")))?
    .map_err(|error| DeckError::new("command", format!("Could not run {program}: {error}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail: String = stderr.trim().chars().take(450).collect();
        return Err(DeckError::new(
            "command",
            format!("{program} failed ({}). {detail}", output.status),
        ));
    }
    Ok(output)
}

pub struct Buses {
    system: OnceCell<Connection>,
    session: OnceCell<Connection>,
}

impl Buses {
    pub fn new() -> Self {
        Self {
            system: OnceCell::new(),
            session: OnceCell::new(),
        }
    }

    pub async fn system(&self) -> zbus::Result<&Connection> {
        self.system.get_or_try_init(Connection::system).await
    }

    pub async fn session(&self) -> zbus::Result<&Connection> {
        self.session.get_or_try_init(Connection::session).await
    }
}

async fn volume() -> Result<(u8, bool)> {
    let output = output("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).await?;
    let response = String::from_utf8_lossy(&output.stdout);
    let value = response
        .split_whitespace()
        .nth(1)
        .and_then(|word| word.parse::<f64>().ok())
        .ok_or_else(|| DeckError::new("audio", "Could not read the PipeWire volume."))?;
    Ok((percent(value * 100.0), response.contains("[MUTED]")))
}

pub async fn set_volume(value: u8) -> Result<()> {
    let sink = "@DEFAULT_AUDIO_SINK@";
    let requested = format!("{}%", value.min(100));
    output("wpctl", &["set-volume", sink, &requested]).await?;
    output(
        "wpctl",
        &["set-mute", sink, if value == 0 { "1" } else { "0" }],
    )
    .await?;
    if volume().await? != (value.min(100), value == 0) {
        return Err(DeckError::new(
            "audio",
            "The requested output volume could not be verified.",
        ));
    }
    Ok(())
}

pub async fn status(state: &AppState) -> SystemStatus {
    let (volume, wifi, battery) = tokio::join!(
        tokio::time::timeout(Duration::from_millis(450), volume()),
        tokio::time::timeout(Duration::from_millis(450), wifi(&state.buses)),
        tokio::time::timeout(Duration::from_millis(450), battery(&state.buses)),
    );
    let mut current = state.status.lock().await;
    if let Ok(Ok((volume, muted))) = volume {
        current.volume = volume;
        current.muted = muted;
    }
    if let Ok(Ok(wifi)) = wifi {
        current.wifi = wifi;
    }
    if let Ok(Ok(battery)) = battery {
        current.battery = battery;
    }
    current.controller = state.controller.borrow().clone();
    current.clone()
}

pub async fn watch_status(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut active = state.active.subscribe();
    let mut controller = state.controller.subscribe();
    loop {
        if !*active.borrow_and_update() {
            if active.changed().await.is_err() {
                return;
            }
            continue;
        }
        let snapshot = status(&state).await;
        if *active.borrow() {
            crate::emit(&app, "system:status", snapshot);
        }
        tokio::select! {
            _ = active.changed() => (),
            _ = controller.changed() => (),
            _ = state.refresh_status.notified() => (),
            _ = tokio::time::sleep(status_interval()) => (),
        }
    }
}

/// How often status is read without an event asking for it: less often in lightweight mode.
fn status_interval() -> Duration {
    let lightweight = crate::lightweight_marker().is_some_and(|marker| marker.exists());
    Duration::from_secs(if lightweight { 10 } else { 5 })
}

async fn wifi(buses: &Buses) -> zbus::Result<Wifi> {
    let connection = buses.system().await?;
    let manager = Proxy::new(connection, NM, "/org/freedesktop/NetworkManager", NM).await?;
    let devices: Vec<OwnedObjectPath> = manager.call("GetDevices", &()).await?;
    for path in devices {
        let device = Proxy::new(
            connection,
            NM,
            &path,
            "org.freedesktop.NetworkManager.Device",
        )
        .await?;
        if device.get_property::<u32>("DeviceType").await? != 2
            || device.get_property::<u32>("State").await? != 100
        {
            continue;
        }
        let wireless = Proxy::new(
            connection,
            NM,
            &path,
            "org.freedesktop.NetworkManager.Device.Wireless",
        )
        .await?;
        let ap_path: OwnedObjectPath = wireless.get_property("ActiveAccessPoint").await?;
        if ap_path.as_str() == "/" {
            continue;
        }
        let ap = Proxy::new(
            connection,
            NM,
            ap_path,
            "org.freedesktop.NetworkManager.AccessPoint",
        )
        .await?;
        let ssid = ap
            .get_property::<Vec<u8>>("Ssid")
            .await
            .ok()
            .map(|ssid| String::from_utf8_lossy(&ssid).into_owned());
        let strength = ap
            .get_property::<u8>("Strength")
            .await
            .ok()
            .map(|value| value.min(100));
        return Ok(Wifi {
            connected: true,
            ssid,
            strength,
        });
    }
    Ok(Wifi::default())
}

async fn battery(buses: &Buses) -> zbus::Result<Option<Battery>> {
    let connection = buses.system().await?;
    let power = Proxy::new(
        connection,
        UPOWER,
        "/org/freedesktop/UPower/devices/DisplayDevice",
        "org.freedesktop.UPower.Device",
    )
    .await?;
    if !power.get_property::<bool>("IsPresent").await? {
        return Ok(None);
    }
    let (percentage, state) = tokio::try_join!(
        power.get_property::<f64>("Percentage"),
        power.get_property::<u32>("State"),
    )?;
    Ok(Some(Battery {
        percent: percent(percentage),
        charging: matches!(state, 1 | 5),
    }))
}

pub fn percent(value: f64) -> u8 {
    value.round().clamp(0.0, 100.0) as u8
}

struct Player<'a> {
    proxy: Proxy<'a>,
    playing: bool,
    metadata: HashMap<String, OwnedValue>,
}

async fn player(buses: &Buses) -> zbus::Result<Option<Player<'_>>> {
    let conn = buses.session().await?;
    let mut names = DBusProxy::new(conn).await?.list_names().await?;
    names.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    let mut fallback = None;
    for name in names
        .into_iter()
        .filter(|name| name.as_str().starts_with("org.mpris.MediaPlayer2."))
    {
        let proxy = Proxy::new(conn, name, PLAYER_PATH, PLAYER).await?;
        let (Ok(status), Ok(metadata)) = tokio::join!(
            proxy.get_property::<String>("PlaybackStatus"),
            proxy.get_property::<HashMap<String, OwnedValue>>("Metadata"),
        ) else {
            continue;
        };
        if !metadata.contains_key("xesam:title") && !metadata.contains_key("mpris:trackid") {
            continue;
        }
        let playing = status == "Playing";
        let player = Player {
            proxy,
            playing,
            metadata,
        };
        if playing {
            return Ok(Some(player));
        }
        if fallback.is_none() || status == "Paused" {
            fallback = Some(player);
        }
    }
    Ok(fallback)
}

pub async fn media_control(buses: &Buses, action: MediaAction) -> Result<()> {
    let player = tokio::time::timeout(Duration::from_secs(3), player(buses))
        .await
        .map_err(|_| DeckError::new("mpris", "No media player responded."))?
        .map_err(mpris_error)?
        .ok_or_else(|| DeckError::new("mpris", "No MPRIS media player is available."))?;
    let method = match action {
        MediaAction::Play => "Play",
        MediaAction::Pause => "Pause",
        MediaAction::Next => "Next",
        MediaAction::Prev => "Previous",
    };
    tokio::time::timeout(
        Duration::from_secs(3),
        player.proxy.call::<_, _, ()>(method, &()),
    )
    .await
    .map_err(|_| DeckError::new("mpris", "The media player did not respond."))?
    .map_err(mpris_error)
}

fn mpris_error(error: zbus::Error) -> DeckError {
    DeckError::new(
        "mpris",
        format!("Could not access the media player: {error}"),
    )
}

async fn track(
    buses: &Buses,
    artwork: &Artwork,
    previous_art: &mut Option<(String, Option<String>)>,
) -> zbus::Result<Option<Track>> {
    let Some(player) = player(buses).await? else {
        return Ok(None);
    };
    let text = |key| {
        player
            .metadata
            .get(key)
            .and_then(|value| <&str>::try_from(value).ok())
    };
    let Some(title) = text("xesam:title").filter(|title| !title.is_empty()) else {
        return Ok(None);
    };
    let artist = player
        .metadata
        .get("xesam:artist")
        .and_then(|value| value.try_clone().ok())
        .and_then(|value| Vec::<String>::try_from(value).ok())
        .filter(|artists| !artists.is_empty())
        .map(|artists| artists.join(", "));
    let art = if let Some(raw) = text("mpris:artUrl") {
        if previous_art.as_ref().is_some_and(|(known, _)| known == raw) {
            previous_art.as_ref().and_then(|(_, art)| art.clone())
        } else {
            let value = match url::Url::parse(raw) {
                Ok(url) if url.scheme() == "https" => Some(url.to_string()),
                Ok(url) if url.scheme() == "file" => match url.to_file_path() {
                    Ok(path) => artwork
                        .copy_image(Path::new(&path))
                        .await
                        .ok()
                        .map(|name| artwork.url(&name)),
                    Err(()) => None,
                },
                _ => None,
            };
            *previous_art = Some((raw.to_owned(), value.clone()));
            value
        }
    } else {
        None
    };
    Ok(Some(Track {
        title: title.into(),
        artist,
        art,
        playing: player.playing,
    }))
}

async fn media_signals(conn: &Connection) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.freedesktop.DBus.Properties")?
        .member("PropertiesChanged")?
        .path(PLAYER_PATH)?
        .add_arg(PLAYER)?
        .build();
    MessageStream::for_match_rule(rule, conn, Some(16)).await
}

pub async fn watch_media(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut active = state.active.subscribe();
    let mut previous_art = None;
    loop {
        if !*active.borrow_and_update() {
            if active.changed().await.is_err() {
                return;
            }
            continue;
        }
        let mut signals = match state.buses.session().await {
            Ok(conn) => media_signals(conn).await.ok(),
            Err(_) => None,
        };
        let mut previous = None;
        while *active.borrow() {
            if let Ok(Ok(snapshot)) = tokio::time::timeout(
                Duration::from_secs(2),
                track(&state.buses, &state.artwork, &mut previous_art),
            )
            .await
            {
                if previous.as_ref() != Some(&snapshot) && *active.borrow() {
                    crate::emit(&app, "media:nowPlaying", snapshot.clone());
                    previous = Some(snapshot);
                }
            }
            tokio::select! {
                _ = active.changed() => break,
                _ = state.refresh_media.notified() => (),
                message = async {
                    match &mut signals {
                        Some(stream) => stream.next().await,
                        None => std::future::pending().await,
                    }
                } => {
                    if !matches!(message, Some(Ok(_))) {
                        signals = None;
                    }
                }
                _ = tokio::time::sleep(Duration::from_secs(5)) => (),
            }
        }
    }
}
