use crate::{
    model::{DeckError, Result},
    system, AppState,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::State;
use zbus::{
    zvariant::{OwnedObjectPath, Value},
    Proxy,
};

fn error(message: impl Into<String>) -> DeckError {
    DeckError::new("device", message)
}

async fn read(tool: &str, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8_lossy(&system::output(tool, args).await?.stdout).into_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    id: u32,
    name: String,
    selected: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioState {
    outputs: Vec<AudioDevice>,
    inputs: Vec<AudioDevice>,
    mic_muted: Option<bool>,
}

async fn audio_devices(kind: &str) -> Result<Vec<AudioDevice>> {
    let list_args = ["list", "audio", kind];
    let (list, status) = tokio::try_join!(read("wpctl", &list_args), read("wpctl", &["status"]),)?;
    let mut devices: Vec<AudioDevice> = list
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t').map(str::trim);
            Some(AudioDevice {
                id: fields.next()?.parse().ok()?,
                name: fields.next()?.to_owned(),
                selected: fields.any(|field| field == "*"),
            })
        })
        .collect();
    let class = if kind == "sources" {
        "[Audio/Source]"
    } else {
        "[Audio/Sink]"
    };
    let heading = if kind == "sources" {
        "Sources:"
    } else {
        "Sinks:"
    };
    let mut section = "";
    for line in status.lines() {
        let line =
            line.trim_matches(|c: char| c.is_whitespace() || matches!(c, '│' | '├' | '└' | '─'));
        if line.ends_with(':') {
            section = line;
            continue;
        }
        let selected = line.starts_with('*');
        let Some((id, name)) = line.trim_start_matches('*').trim_start().split_once(". ") else {
            continue;
        };
        let Ok(id) = id.parse::<u32>() else {
            continue;
        };
        if section == heading {
            if let Some(device) = devices.iter_mut().find(|device| device.id == id) {
                device.name = name
                    .split(" [vol:")
                    .next()
                    .unwrap_or(name)
                    .trim()
                    .to_owned();
            }
        } else if section == "Filters:"
            && name.ends_with(class)
            && !devices.iter().any(|device| device.id == id)
        {
            devices.push(AudioDevice {
                id,
                name: name.trim_end_matches(class).trim().to_owned(),
                selected,
            });
        }
    }
    Ok(devices)
}

/// A device's PipeWire node name.
async fn node_name(id: u32) -> Option<String> {
    read("wpctl", &["inspect", &id.to_string()])
        .await
        .ok()?
        .lines()
        .find_map(|line| {
            let value = line
                .trim()
                .trim_start_matches('*')
                .trim()
                .strip_prefix("node.name = ")?;
            Some(value.trim_matches('"').to_owned())
        })
}

/// Outputs without the equaliser's own sink. While the equaliser runs, the device it plays
/// into is the one shown as selected.
async fn outputs(config_home: &std::path::Path) -> Result<Vec<AudioDevice>> {
    let mut outputs = audio_devices("sinks").await?;
    let equalizer_selected = outputs
        .iter()
        .any(|device| device.selected && is_equalizer(&device.name));
    outputs.retain(|device| !is_equalizer(&device.name));
    if equalizer_selected {
        if let Some(target) = crate::equalizer::active_target(config_home).await {
            for device in &mut outputs {
                device.selected = node_name(device.id).await.as_deref() == Some(target.as_str());
            }
        }
    }
    Ok(outputs)
}

fn is_equalizer(name: &str) -> bool {
    name == crate::equalizer::SINK || name == "Console+ Equalizer"
}

#[tauri::command]
pub async fn audio_state(state: State<'_, AppState>) -> Result<AudioState> {
    read_audio_state(&state.config_home).await
}

async fn read_audio_state(config_home: &std::path::Path) -> Result<AudioState> {
    let (outputs, inputs) = tokio::try_join!(outputs(config_home), audio_devices("sources"))?;
    let mic_muted = if inputs.iter().any(|device| device.selected) {
        Some(
            read("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"])
                .await?
                .contains("[MUTED]"),
        )
    } else {
        None
    };
    Ok(AudioState {
        outputs,
        inputs,
        mic_muted,
    })
}

#[tauri::command]
pub async fn select_audio(state: State<'_, AppState>, id: u32, input: bool) -> Result<AudioState> {
    crate::ensure_unlocked(&state)?;
    let _guard = state.volume_write.lock().await;
    let kind = if input { "sources" } else { "sinks" };
    if !audio_devices(kind)
        .await?
        .iter()
        .any(|device| device.id == id)
    {
        return Err(error("That audio device is no longer available."));
    }
    // With the equaliser on, the equaliser moves to the new output and stays the default.
    let retargeted = if input {
        false
    } else if let Some(name) = node_name(id).await {
        crate::equalizer::retarget(&state.config_home, &name).await?
    } else {
        false
    };
    if !retargeted {
        read("wpctl", &["set-default", &id.to_string()]).await?;
    }
    for _ in 0..10 {
        let state = read_audio_state(&state.config_home).await?;
        let devices = if input { &state.inputs } else { &state.outputs };
        if devices
            .iter()
            .any(|device| device.id == id && device.selected)
        {
            return Ok(state);
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(error("WirePlumber did not apply the requested default."))
}

#[tauri::command]
pub async fn mute_microphone(state: State<'_, AppState>, muted: bool) -> Result<AudioState> {
    crate::ensure_unlocked(&state)?;
    let _guard = state.volume_write.lock().await;
    if read_audio_state(&state.config_home)
        .await?
        .mic_muted
        .is_none()
    {
        return Err(error("No default microphone is available."));
    }
    read(
        "wpctl",
        &[
            "set-mute",
            "@DEFAULT_AUDIO_SOURCE@",
            if muted { "1" } else { "0" },
        ],
    )
    .await?;
    let state = read_audio_state(&state.config_home).await?;
    if state.mic_muted != Some(muted) {
        return Err(error("The microphone mute state could not be verified."));
    }
    Ok(state)
}

// nmcli's terse format escapes literal colons and backslashes.
fn fields(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut escaped = false;
    for ch in line.chars() {
        if !escaped && ch == '\\' {
            escaped = true;
            continue;
        }
        if !escaped && ch == ':' {
            fields.push(String::new());
        } else {
            fields.last_mut().unwrap().push(ch);
        }
        escaped = false;
    }
    fields
}

#[derive(Serialize)]
pub struct AccessPoint {
    ssid: String,
    bssid: String,
    security: String,
    signal: u8,
    active: bool,
}

#[derive(Serialize)]
pub struct SavedNetwork {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkState {
    access_points: Vec<AccessPoint>,
    saved: Vec<SavedNetwork>,
}

#[tauri::command]
pub async fn network_state(scan: bool) -> Result<NetworkState> {
    let devices = read("nmcli", &["-t", "-f", "TYPE,STATE", "device"]).await?;
    if !devices.lines().any(|line| {
        line.starts_with("wifi:")
            && !line.ends_with(":unavailable")
            && !line.ends_with(":unmanaged")
    }) {
        return Err(error(
            "No managed Wi-Fi adapter is available. Check airplane mode and NetworkManager.",
        ));
    }
    let ap = read(
        "nmcli",
        &[
            "-t",
            "-f",
            "IN-USE,SSID,BSSID,SECURITY,SIGNAL",
            "device",
            "wifi",
            "list",
            "--rescan",
            if scan { "yes" } else { "no" },
        ],
    )
    .await?;
    let profiles = read(
        "nmcli",
        &["-t", "-f", "UUID,TYPE,NAME", "connection", "show"],
    )
    .await?;
    Ok(NetworkState {
        access_points: ap
            .lines()
            .filter_map(|line| {
                let [active, ssid, bssid, security, signal] = fields(line).try_into().ok()?;
                if ssid.is_empty() {
                    return None;
                }
                Some(AccessPoint {
                    ssid,
                    bssid,
                    security,
                    signal: signal.parse().ok()?,
                    active: active == "*",
                })
            })
            .collect(),
        saved: profiles
            .lines()
            .filter_map(|line| {
                let [id, kind, name] = fields(line).try_into().ok()?;
                (kind == "802-11-wireless").then_some(SavedNetwork { id, name })
            })
            .collect(),
    })
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NetworkConnection {
    Saved { id: String },
    Personal { bssid: String, password: String },
}

#[tauri::command]
pub async fn connect_network(
    state: State<'_, AppState>,
    connection: NetworkConnection,
) -> Result<NetworkState> {
    crate::ensure_unlocked(&state)?;
    let _guard = state.network_write.lock().await;
    let before = network_state(false).await?;
    let bus = state
        .buses
        .system()
        .await
        .map_err(|e| error(e.to_string()))?;
    const NM: &str = "org.freedesktop.NetworkManager";
    let proxy = Proxy::new(bus, NM, "/org/freedesktop/NetworkManager", NM)
        .await
        .map_err(|e| error(e.to_string()))?;
    let root = OwnedObjectPath::try_from("/").unwrap();
    let (active, expected_id) = match connection {
        NetworkConnection::Saved { id } => {
            if !before.saved.iter().any(|network| network.id == id) {
                return Err(error("Saved Wi-Fi profile unavailable."));
            }
            let settings = Proxy::new(
                bus,
                NM,
                "/org/freedesktop/NetworkManager/Settings",
                "org.freedesktop.NetworkManager.Settings",
            )
            .await
            .map_err(|e| error(e.to_string()))?;
            let profile: OwnedObjectPath = settings
                .call("GetConnectionByUuid", &(&id,))
                .await
                .map_err(|e| error(e.to_string()))?;
            let active = proxy
                .call("ActivateConnection", &(profile, &root, &root))
                .await
                .map_err(|e| error(e.to_string()))?;
            (active, id)
        }
        NetworkConnection::Personal { bssid, password } => {
            let ap = before
                .access_points
                .iter()
                .find(|ap| ap.bssid == bssid)
                .ok_or_else(|| error("This access point is no longer visible."))?;
            let psk = ap
                .security
                .split_whitespace()
                .any(|kind| matches!(kind, "WPA1" | "WPA2"));
            let sae = ap.security.split_whitespace().any(|kind| kind == "WPA3");
            if (!psk && !sae) || ap.security.contains("802.1X") {
                return Err(error("Select a WPA-Personal network."));
            }
            let key_management = if sae && !psk { "sae" } else { "wpa-psk" };
            let length = password.len();
            if password.is_empty() {
                return Err(error("Enter the Wi-Fi passphrase."));
            }
            if key_management == "wpa-psk"
                && !(8..=63).contains(&length)
                && !(length == 64 && password.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Err(error(
                    "Enter an 8–63 byte passphrase or a 64-digit hexadecimal key.",
                ));
            }
            let id = uuid::Uuid::new_v4().to_string();
            let settings = HashMap::from([
                (
                    "connection",
                    HashMap::from([
                        ("id", Value::from(ap.ssid.as_str())),
                        ("uuid", Value::from(id.as_str())),
                        ("type", Value::from("802-11-wireless")),
                        ("autoconnect", Value::from(false)),
                    ]),
                ),
                (
                    "802-11-wireless",
                    HashMap::from([("ssid", Value::from(ap.ssid.as_bytes().to_vec()))]),
                ),
                (
                    "802-11-wireless-security",
                    HashMap::from([
                        ("key-mgmt", Value::from(key_management)),
                        ("psk", Value::from(password.as_str())),
                    ]),
                ),
            ]);
            let mut target = None;
            let devices: Vec<OwnedObjectPath> = proxy
                .call("GetDevices", &())
                .await
                .map_err(|e| error(e.to_string()))?;
            for device in devices {
                let wireless = Proxy::new(
                    bus,
                    NM,
                    device.clone(),
                    "org.freedesktop.NetworkManager.Device.Wireless",
                )
                .await
                .map_err(|e| error(e.to_string()))?;
                let Ok(points) = wireless
                    .call::<_, _, Vec<OwnedObjectPath>>("GetAccessPoints", &())
                    .await
                else {
                    continue;
                };
                for point in points {
                    let proxy = Proxy::new(
                        bus,
                        NM,
                        point.clone(),
                        "org.freedesktop.NetworkManager.AccessPoint",
                    )
                    .await
                    .map_err(|e| error(e.to_string()))?;
                    if proxy
                        .get_property::<String>("HwAddress")
                        .await
                        .is_ok_and(|value| value.eq_ignore_ascii_case(&bssid))
                    {
                        target = Some((device.clone(), point));
                        break;
                    }
                }
                if target.is_some() {
                    break;
                }
            }
            let (device, point) = target.ok_or_else(|| error("The access point disappeared."))?;
            let (_, active, _): (OwnedObjectPath, OwnedObjectPath, HashMap<String, zbus::zvariant::OwnedValue>) =
                proxy.call("AddAndActivateConnection2", &(settings, &device, &point, HashMap::from([("persist", Value::from("volatile"))])))
                    .await.map_err(|e| {
                        if matches!(&e, zbus::Error::MethodError(name, _, _) if name.as_str().ends_with("PermissionDenied")) {
                            error("NetworkManager denied permission to join Wi-Fi.")
                        } else {
                            error("NetworkManager could not start the WPA-Personal connection.")
                        }
                    })?;
            (active, id)
        }
    };
    let active_proxy = Proxy::new(
        bus,
        NM,
        active.clone(),
        "org.freedesktop.NetworkManager.Connection.Active",
    )
    .await
    .map_err(|e| error(e.to_string()))?;
    for _ in 0..60 {
        match active_proxy.get_property::<u32>("State").await {
            Ok(2)
                if active_proxy
                    .get_property::<String>("Uuid")
                    .await
                    .ok()
                    .as_deref()
                    == Some(expected_id.as_str()) =>
            {
                return network_state(false).await
            }
            Ok(1) => tokio::time::sleep(std::time::Duration::from_millis(500)).await,
            _ => break,
        }
    }
    let _: zbus::Result<()> = proxy.call("DeactivateConnection", &(active,)).await;
    Err(error(
        "Wi-Fi activation failed. Check the password and signal, then try again.",
    ))
}

const BLUEZ: &str = "org.bluez";
const AGENT_PATH: &str = "/org/consoleplus/BluetoothAgent";
const HID: &str = "00001124-0000-1000-8000-00805f9b34fb";
const HOG: &str = "00001812-0000-1000-8000-00805f9b34fb";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BluetoothDevice {
    path: String,
    name: String,
    /// controller, audio, keyboard, mouse, phone, computer or other.
    kind: &'static str,
    paired: bool,
    connected: bool,
    wake_allowed: bool,
}

/// What a device is, from BlueZ's freedesktop icon name and, for controllers that report a
/// plain HID icon, the name.
fn bluetooth_kind(icon: Option<&str>, hid: bool, name: &str) -> &'static str {
    let name = name.to_ascii_lowercase();
    let pad_name = ["controller", "gamepad", "joy-con", "dualsense", "dualshock"]
        .iter()
        .any(|word| name.contains(word));
    match icon {
        Some("input-gaming" | "input-joystick") => "controller",
        _ if hid && pad_name => "controller",
        Some(icon) if icon.starts_with("audio-") => "audio",
        Some("input-keyboard") => "keyboard",
        Some("input-mouse" | "input-tablet") => "mouse",
        Some("phone") => "phone",
        Some("computer") => "computer",
        _ => "other",
    }
}

async fn bluetooth_devices(
    bus: &zbus::Connection,
) -> Result<(Vec<OwnedObjectPath>, Vec<BluetoothDevice>)> {
    let manager = zbus::fdo::ObjectManagerProxy::builder(bus)
        .destination(BLUEZ)
        .map_err(|e| error(e.to_string()))?
        .path("/")
        .map_err(|e| error(e.to_string()))?
        .build()
        .await
        .map_err(|e| error(e.to_string()))?;
    let objects = manager
        .get_managed_objects()
        .await
        .map_err(|e| error(format!("BlueZ unavailable: {e}")))?;
    let mut adapters = Vec::new();
    let mut devices = Vec::new();
    for (path, interfaces) in objects {
        if let Some(adapter) = interfaces.get("org.bluez.Adapter1") {
            if adapter.get("Powered").and_then(|v| bool::try_from(v).ok()) == Some(true) {
                adapters.push(path.clone());
            }
        }
        let Some(properties) = interfaces.get("org.bluez.Device1") else {
            continue;
        };
        let text = |key| properties.get(key).and_then(|v| <&str>::try_from(v).ok());
        let flag = |key| {
            properties
                .get(key)
                .and_then(|v| bool::try_from(v).ok())
                .unwrap_or(false)
        };
        let controller_type = matches!(text("Icon"), Some("input-gaming" | "input-joystick"));
        let hid = properties
            .get("UUIDs")
            .and_then(|v| v.try_clone().ok())
            .and_then(|v| Vec::<String>::try_from(v).ok())
            .is_some_and(|uuids| uuids.iter().any(|uuid| uuid == HID || uuid == HOG));
        let alias = text("Alias").unwrap_or("Bluetooth device");
        let kind = if controller_type {
            "controller"
        } else {
            bluetooth_kind(text("Icon"), hid, alias)
        };
        // Nameless devices nearby only add noise; BlueZ shows their address as the alias.
        if text("Name").is_none() && !flag("Paired") {
            continue;
        }
        devices.push(BluetoothDevice {
            path: path.to_string(),
            name: alias.to_owned(),
            kind,
            paired: flag("Paired"),
            connected: flag("Connected"),
            wake_allowed: flag("WakeAllowed"),
        });
    }
    if adapters.is_empty() {
        return Err(error("No powered Bluetooth adapter is available."));
    }
    // Connected first, then paired, then by name.
    devices.sort_by(|a, b| {
        (!a.connected, !a.paired, &a.name).cmp(&(!b.connected, !b.paired, &b.name))
    });
    Ok((adapters, devices))
}

#[tauri::command]
pub async fn bluetooth_state(
    state: State<'_, AppState>,
    scan: bool,
) -> Result<Vec<BluetoothDevice>> {
    crate::ensure_unlocked(&state)?;
    let _guard = state.bluetooth_write.lock().await;
    let bus = state
        .buses
        .system()
        .await
        .map_err(|e| error(e.to_string()))?;
    let (adapters, devices) = bluetooth_devices(bus).await?;
    if !scan {
        return Ok(devices);
    }
    // Discovery is scoped to the caller's connection and released even if the scan is cancelled.
    let scan_bus = zbus::Connection::system()
        .await
        .map_err(|e| error(e.to_string()))?;
    let mut active = Vec::new();
    for adapter in adapters {
        let proxy = Proxy::new(&scan_bus, BLUEZ, adapter, "org.bluez.Adapter1")
            .await
            .map_err(|e| error(e.to_string()))?;
        proxy
            .call::<_, _, ()>("StartDiscovery", &())
            .await
            .map_err(|e| error(e.to_string()))?;
        active.push(proxy);
    }
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    let found = bluetooth_devices(bus).await;
    for proxy in active {
        let _: zbus::Result<()> = proxy.call("StopDiscovery", &()).await;
    }
    found.map(|(_, devices)| devices)
}

pub type PairReply = std::sync::Arc<std::sync::Mutex<Option<tokio::sync::oneshot::Sender<bool>>>>;

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.bluez.Error")]
enum AgentError {
    Rejected(String),
}

struct PairAgent {
    path: OwnedObjectPath,
    app: tauri::AppHandle,
    reply: PairReply,
}

impl PairAgent {
    async fn confirm(
        &self,
        device: OwnedObjectPath,
        passkey: Option<u32>,
    ) -> std::result::Result<(), AgentError> {
        if device != self.path {
            return Err(AgentError::Rejected(
                "Another device requested pairing.".into(),
            ));
        }
        let (send, receive) = tokio::sync::oneshot::channel();
        {
            let mut reply = self.reply.lock().unwrap();
            if reply.is_some() {
                return Err(AgentError::Rejected("Confirmation is already open.".into()));
            }
            *reply = Some(send);
        }
        crate::emit(
            &self.app,
            "bluetooth:confirm",
            passkey.map_or_else(
                || "Pair this Bluetooth device?".into(),
                |key| format!("Confirm that the other device displays {key:06}."),
            ),
        );
        let accepted = tokio::time::timeout(std::time::Duration::from_secs(25), receive).await;
        self.reply.lock().unwrap().take();
        if matches!(accepted, Ok(Ok(true))) {
            Ok(())
        } else {
            Err(AgentError::Rejected(
                "Pairing declined or timed out.".into(),
            ))
        }
    }
}

#[zbus::interface(name = "org.bluez.Agent1")]
impl PairAgent {
    async fn request_confirmation(
        &self,
        device: OwnedObjectPath,
        passkey: u32,
    ) -> std::result::Result<(), AgentError> {
        self.confirm(device, Some(passkey)).await
    }

    async fn request_authorization(
        &self,
        device: OwnedObjectPath,
    ) -> std::result::Result<(), AgentError> {
        self.confirm(device, None).await
    }

    fn authorize_service(
        &self,
        device: OwnedObjectPath,
        uuid: &str,
    ) -> std::result::Result<(), AgentError> {
        if device == self.path && matches!(uuid, HID | HOG) {
            Ok(())
        } else {
            Err(AgentError::Rejected("Unexpected Bluetooth service.".into()))
        }
    }

    fn cancel(&self) {
        self.reply.lock().unwrap().take();
    }
    fn release(&self) {
        self.cancel();
    }
}

#[tauri::command]
pub fn confirm_bluetooth(state: State<'_, AppState>, allow: bool) -> Result<()> {
    if allow {
        crate::ensure_unlocked(&state)?;
    }
    let reply = state
        .pair_reply
        .lock()
        .unwrap()
        .take()
        .ok_or_else(|| error("No Bluetooth confirmation is pending."))?;
    reply
        .send(allow)
        .map_err(|_| error("Bluetooth confirmation expired."))
}

#[tauri::command]
pub async fn connect_bluetooth(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<BluetoothDevice>> {
    crate::ensure_unlocked(&state)?;
    let _guard = state.bluetooth_write.lock().await;
    let bus = state
        .buses
        .system()
        .await
        .map_err(|e| error(e.to_string()))?;
    let (_, devices) = bluetooth_devices(bus).await?;
    let device = devices
        .iter()
        .find(|device| device.path == path)
        .ok_or_else(|| error("Bluetooth device unavailable."))?;
    let is_controller = device.kind == "controller";
    let path = OwnedObjectPath::try_from(path).map_err(|e| error(e.to_string()))?;
    if !device.paired {
        let pair_bus = zbus::connection::Builder::system()
            .map_err(|e| error(e.to_string()))?
            .serve_at(
                AGENT_PATH,
                PairAgent {
                    path: path.clone(),
                    app,
                    reply: state.pair_reply.clone(),
                },
            )
            .map_err(|e| error(e.to_string()))?
            .method_timeout(std::time::Duration::from_secs(45))
            .build()
            .await
            .map_err(|e| error(e.to_string()))?;
        let agent = Proxy::new(&pair_bus, BLUEZ, "/org/bluez", "org.bluez.AgentManager1")
            .await
            .map_err(|e| error(e.to_string()))?;
        let agent_path = OwnedObjectPath::try_from(AGENT_PATH).unwrap();
        agent
            .call::<_, _, ()>("RegisterAgent", &(&agent_path, "DisplayYesNo"))
            .await
            .map_err(|e| error(e.to_string()))?;
        let proxy = Proxy::new(&pair_bus, BLUEZ, path.clone(), "org.bluez.Device1")
            .await
            .map_err(|e| error(e.to_string()))?;
        let paired = proxy.call::<_, _, ()>("Pair", &()).await;
        let _: zbus::Result<()> = agent.call("UnregisterAgent", &(agent_path,)).await;
        state.pair_reply.lock().unwrap().take();
        paired.map_err(|e| error(format!("Pairing failed: {e}")))?;
    }
    let proxy = Proxy::new(bus, BLUEZ, path.clone(), "org.bluez.Device1")
        .await
        .map_err(|e| error(e.to_string()))?;
    if !proxy
        .get_property::<bool>("Connected")
        .await
        .unwrap_or(false)
    {
        proxy
            .call::<_, _, ()>("Connect", &())
            .await
            .map_err(|e| error(format!("Bluetooth connect failed: {e}")))?;
    }
    if !proxy.get_property::<bool>("Trusted").await.unwrap_or(false) {
        proxy.set_property("Trusted", true).await.map_err(|e| {
            error(format!(
                "Connected, but BlueZ denied automatic reconnect: {e}"
            ))
        })?;
        if !proxy.get_property::<bool>("Trusted").await.unwrap_or(false) {
            return Err(error(
                "Connected, but the automatic reconnect setting could not be verified.",
            ));
        }
    }
    if !is_controller {
        return bluetooth_devices(bus).await.map(|(_, devices)| devices);
    }
    if matches!(proxy.get_property::<bool>("WakeAllowed").await, Ok(false)) {
        proxy.set_property("WakeAllowed", true).await.map_err(|e| {
            error(format!(
                "Controller connected, but BlueZ denied wake from suspend: {e}"
            ))
        })?;
    }
    let (_, devices) = bluetooth_devices(bus).await?;
    if !devices
        .iter()
        .any(|device| device.path == path.as_str() && device.paired && device.connected)
    {
        return Err(error("BlueZ could not verify the controller connection."));
    }
    let address: String = proxy
        .get_property("Address")
        .await
        .map_err(|e| error(e.to_string()))?;
    if address.len() != 17
        || !address
            .split(':')
            .all(|part| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err(error("BlueZ returned an invalid controller address."));
    }
    let config = state.config_home.join("consoleplus");
    tokio::fs::create_dir_all(&config).await?;
    let temporary = config.join("controller-address.tmp");
    tokio::fs::write(&temporary, format!("{address}\n")).await?;
    tokio::fs::rename(temporary, config.join("controller-address")).await?;
    Ok(devices)
}

#[tauri::command]
pub async fn disconnect_bluetooth(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<BluetoothDevice>> {
    crate::ensure_unlocked(&state)?;
    let _guard = state.bluetooth_write.lock().await;
    let bus = state
        .buses
        .system()
        .await
        .map_err(|e| error(e.to_string()))?;
    let (_, devices) = bluetooth_devices(bus).await?;
    if !devices.iter().any(|device| device.path == path) {
        return Err(error("Bluetooth device unavailable."));
    }
    let path = OwnedObjectPath::try_from(path).map_err(|e| error(e.to_string()))?;
    Proxy::new(bus, BLUEZ, path, "org.bluez.Device1")
        .await
        .map_err(|e| error(e.to_string()))?
        .call::<_, _, ()>("Disconnect", &())
        .await
        .map_err(|e| error(format!("Bluetooth disconnect failed: {e}")))?;
    bluetooth_devices(bus).await.map(|(_, devices)| devices)
}

/// Unpairs a device: BlueZ forgets its keys, so it has to pair again to reconnect.
#[tauri::command]
pub async fn forget_bluetooth(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<BluetoothDevice>> {
    crate::ensure_unlocked(&state)?;
    let _guard = state.bluetooth_write.lock().await;
    let bus = state
        .buses
        .system()
        .await
        .map_err(|e| error(e.to_string()))?;
    let (adapters, devices) = bluetooth_devices(bus).await?;
    if !devices.iter().any(|device| device.path == path) {
        return Err(error("Bluetooth device unavailable."));
    }
    // A device's object lives under its adapter's.
    let adapter = adapters
        .into_iter()
        .find(|adapter| path.starts_with(&format!("{}/", adapter.as_str())))
        .ok_or_else(|| error("The device's Bluetooth adapter is off."))?;
    let device = OwnedObjectPath::try_from(path).map_err(|e| error(e.to_string()))?;
    Proxy::new(bus, BLUEZ, adapter, "org.bluez.Adapter1")
        .await
        .map_err(|e| error(e.to_string()))?
        .call::<_, _, ()>("RemoveDevice", &(&device,))
        .await
        .map_err(|e| error(format!("Couldn't forget the device: {e}")))?;
    bluetooth_devices(bus).await.map(|(_, devices)| devices)
}

#[cfg(test)]
mod bluetooth_tests {
    use super::bluetooth_kind;

    #[test]
    fn sorts_devices_into_kinds() {
        assert_eq!(
            bluetooth_kind(Some("input-gaming"), false, "Pad"),
            "controller"
        );
        assert_eq!(
            bluetooth_kind(
                Some("input-keyboard"),
                true,
                "DualSense Wireless Controller"
            ),
            "controller"
        );
        assert_eq!(
            bluetooth_kind(Some("input-keyboard"), true, "MX Keys"),
            "keyboard"
        );
        assert_eq!(
            bluetooth_kind(Some("audio-headset"), false, "WH-1000XM4"),
            "audio"
        );
        assert_eq!(bluetooth_kind(Some("phone"), false, "Pixel"), "phone");
        assert_eq!(bluetooth_kind(None, false, "Thing"), "other");
    }
}

// ---------------------------------------------------------------------------
// Radios, for the Control Center: Wi-Fi on or off and disconnect, Bluetooth power.
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Radios {
    /// Absent without a Wi-Fi adapter NetworkManager manages.
    wifi: Option<bool>,
    /// The connected Wi-Fi network.
    wifi_network: Option<String>,
    /// Absent without a Bluetooth adapter.
    bluetooth: Option<bool>,
}

/// The first Wi-Fi device and its state, from `nmcli -t -f DEVICE,TYPE,STATE,CONNECTION device`.
fn wifi_device(devices: &str) -> Option<(&str, &str, &str)> {
    devices.lines().find_map(|line| {
        let mut fields = line.splitn(4, ':');
        let (device, kind, state, connection) = (
            fields.next()?,
            fields.next()?,
            fields.next()?,
            fields.next().unwrap_or(""),
        );
        (kind == "wifi" && state != "unmanaged").then_some((device, state, connection))
    })
}

async fn adapter_power(bus: &zbus::Connection) -> Option<(OwnedObjectPath, bool)> {
    let manager = zbus::fdo::ObjectManagerProxy::builder(bus)
        .destination(BLUEZ)
        .ok()?
        .path("/")
        .ok()?
        .build()
        .await
        .ok()?;
    let objects = manager.get_managed_objects().await.ok()?;
    let mut adapters = objects
        .into_iter()
        .filter_map(|(path, interfaces)| {
            let powered = interfaces
                .get("org.bluez.Adapter1")?
                .get("Powered")
                .and_then(|value| bool::try_from(value).ok())
                .unwrap_or(false);
            Some((path, powered))
        })
        .collect::<Vec<_>>();
    adapters.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
    adapters.into_iter().next()
}

#[tauri::command]
pub async fn radios(state: State<'_, AppState>) -> Result<Radios> {
    let devices = read(
        "nmcli",
        &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"],
    )
    .await
    .unwrap_or_default();
    let device = wifi_device(&devices);
    let wifi = match device {
        Some(_) => read("nmcli", &["radio", "wifi"])
            .await
            .ok()
            .map(|radio| radio.trim() == "enabled"),
        None => None,
    };
    let wifi_network = device
        .filter(|(_, state, connection)| *state == "connected" && !connection.is_empty())
        .map(|(_, _, connection)| connection.replace("\\:", ":"));
    let bluetooth = match state.buses.system().await {
        Ok(bus) => adapter_power(bus).await.map(|(_, powered)| powered),
        Err(_) => None,
    };
    Ok(Radios {
        wifi,
        wifi_network,
        bluetooth,
    })
}

#[tauri::command]
pub async fn set_wifi_radio(state: State<'_, AppState>, enabled: bool) -> Result<Radios> {
    crate::ensure_unlocked(&state)?;
    {
        let _guard = state.network_write.lock().await;
        read(
            "nmcli",
            &["radio", "wifi", if enabled { "on" } else { "off" }],
        )
        .await?;
    }
    radios(state).await
}

#[tauri::command]
pub async fn disconnect_wifi(state: State<'_, AppState>) -> Result<Radios> {
    crate::ensure_unlocked(&state)?;
    {
        let _guard = state.network_write.lock().await;
        let devices = read(
            "nmcli",
            &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"],
        )
        .await?;
        let Some((device, ..)) = wifi_device(&devices) else {
            return Err(error("No Wi-Fi adapter is available."));
        };
        read("nmcli", &["device", "disconnect", device]).await?;
    }
    radios(state).await
}

#[tauri::command]
pub async fn set_bluetooth_power(state: State<'_, AppState>, on: bool) -> Result<Radios> {
    crate::ensure_unlocked(&state)?;
    {
        let _guard = state.bluetooth_write.lock().await;
        let bus = state
            .buses
            .system()
            .await
            .map_err(|e| error(e.to_string()))?;
        let (adapter, _) = adapter_power(bus)
            .await
            .ok_or_else(|| error("No Bluetooth adapter is available."))?;
        Proxy::new(bus, BLUEZ, adapter, "org.freedesktop.DBus.Properties")
            .await
            .map_err(|e| error(e.to_string()))?
            .call::<_, _, ()>(
                "Set",
                &(
                    "org.bluez.Adapter1",
                    "Powered",
                    zbus::zvariant::Value::from(on),
                ),
            )
            .await
            .map_err(|e| {
                if e.to_string().contains("Blocked") {
                    error("Bluetooth is blocked by airplane mode or a hardware switch.")
                } else {
                    error(format!(
                        "Bluetooth didn't turn {}: {e}",
                        if on { "on" } else { "off" }
                    ))
                }
            })?;
    }
    radios(state).await
}

#[cfg(test)]
mod radio_tests {
    use super::wifi_device;

    #[test]
    fn finds_the_wifi_device() {
        let devices = "p2p-dev-wlan0:wifi-p2p:disconnected:\nwlan0:wifi:connected:Home\\: 5G\nlo:loopback:connected (externally):lo\n";
        assert_eq!(
            wifi_device(devices),
            Some(("wlan0", "connected", "Home\\: 5G"))
        );
        assert_eq!(wifi_device("eth0:ethernet:connected:Wired\n"), None);
        assert_eq!(wifi_device("wlan0:wifi:unmanaged:\n"), None);
    }
}
