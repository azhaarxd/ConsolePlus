//! The phone remote: a small web page on the local network, off until the user turns it on.
//!
//! - **Pairing.** Settings shows the page's address as a QR code, and a six-digit PIN that is
//!   valid for five minutes and five tries. A phone that enters it gets a token of its own,
//!   kept only as a SHA-256 hash in `~/.config/consoleplus/remote.json`. Removing the phone
//!   in Settings ends its connection.
//! - **Who can connect.** Only addresses on the local network (private, link-local and
//!   loopback ranges), and only by IP address or `localhost`, so a web page elsewhere can't
//!   reach it by DNS rebinding. WebSockets must come from the page itself.
//! - **What it does.** Buttons go where a controller's would: to Console+ when it is shown,
//!   else to a focused media app (remote mode). Text and keys are typed into the focused
//!   window, but never while the session is locked. Media keys and volume control the system.
//!
//! The connection is plain HTTP on the local network, like most TV remotes.

use crate::{
    model::{DeckError, Result},
    storage, AppState,
};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        ConnectInfo, Query, State as Shared,
    },
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State};
use tokio::sync::{oneshot, watch};

pub const PORT: u16 = 8787;
const PAIRING_TIME: Duration = Duration::from_secs(5 * 60);
const PAIRING_TRIES: u32 = 5;
/// Messages a phone may send per second; more are dropped.
const MESSAGES_PER_SECOND: u32 = 60;
const MAX_TEXT: usize = 500;

const BUTTONS: &[&str] = &[
    "up", "down", "left", "right", "cross", "circle", "square", "triangle", "l1", "r1", "l2", "r2",
    "options", "create", "ps",
];
const KEYS: &[&str] = &["BackSpace", "Return", "Tab", "Escape"];
const MEDIA: &[&str] = &["play", "pause", "toggle", "next", "prev"];

/// What a phone asks for.
#[derive(Debug, PartialEq)]
pub enum Command {
    Button(&'static str, bool),
    Home,
    Text(String),
    Key(&'static str),
    /// play, pause, toggle, next or prev.
    Media(&'static str),
    Volume(i32),
}

/// Reads one message from a phone: `{"t":"button","b":"cross","p":true}`, `{"t":"text",
/// "s":"…"}`, `{"t":"key","k":"BackSpace"}`, `{"t":"media","a":"next"}`, `{"t":"volume",
/// "d":5}` or `{"t":"home"}`.
pub fn parse(text: &str) -> Option<Command> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let field = |name| value.get(name);
    match field("t")?.as_str()? {
        "button" => {
            let name = field("b")?.as_str()?;
            let button = BUTTONS.iter().find(|known| **known == name)?;
            Some(Command::Button(button, field("p")?.as_bool()?))
        }
        "home" => Some(Command::Home),
        "text" => {
            let text = field("s")?.as_str()?;
            (!text.is_empty()
                && text.chars().count() <= MAX_TEXT
                && !text.chars().any(|c| c.is_control()))
            .then(|| Command::Text(text.to_owned()))
        }
        "key" => {
            let name = field("k")?.as_str()?;
            KEYS.iter()
                .find(|known| **known == name)
                .map(|key| Command::Key(key))
        }
        "media" => {
            let name = field("a")?.as_str()?;
            MEDIA
                .iter()
                .find(|known| **known == name)
                .map(|action| Command::Media(action))
        }
        "volume" => {
            let delta = field("d")?.as_i64()?;
            Some(Command::Volume(delta.clamp(-10, 10) as i32))
        }
        _ => None,
    }
}

/// Addresses on the local network: private, link-local and loopback.
pub fn local_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return local_address(IpAddr::V4(v4));
            }
            let first = v6.segments()[0];
            v6.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
    }
}

/// The Host header, if it names this computer by IP address or `localhost` (with any port).
pub fn checked_host(headers: &HeaderMap) -> Option<String> {
    let host = headers.get(header::HOST)?.to_str().ok()?.trim();
    let name = if let Some(rest) = host.strip_prefix('[') {
        rest.split(']').next()?
    } else {
        host.rsplit_once(':').map_or(host, |(name, port)| {
            if port.chars().all(|c| c.is_ascii_digit()) {
                name
            } else {
                host
            }
        })
    };
    (name == "localhost" || name.parse::<IpAddr>().is_ok()).then(|| host.to_owned())
}

fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

fn random_hex() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn new_pin() -> String {
    let bytes = uuid::Uuid::new_v4().into_bytes();
    let number = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 1_000_000;
    format!("{number:06}")
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Device {
    id: String,
    name: String,
    token_hash: String,
    added: String,
    #[serde(default)]
    last_seen: Option<String>,
}

#[derive(Default, Deserialize, Serialize)]
struct Saved {
    #[serde(default)]
    devices: Vec<Device>,
}

fn saved_path(config_home: &Path) -> PathBuf {
    config_home.join("consoleplus/remote.json")
}

fn load(config_home: &Path) -> Saved {
    std::fs::read(saved_path(config_home))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save(config_home: &Path, saved: &Saved) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let path = saved_path(config_home);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension("json.partial");
    {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&partial)?;
        file.write_all(&serde_json::to_vec_pretty(saved)?)?;
    }
    std::fs::rename(partial, path)?;
    Ok(())
}

struct Pairing {
    pin: String,
    until: Instant,
    tries: u32,
}

/// What the server shares between requests. `dispatch` carries out commands; `asset` finds
/// a built file of the page; `changed` tells Settings to refresh.
pub struct Server {
    config_home: PathBuf,
    pairing: Mutex<Option<Pairing>>,
    /// Bumped when a phone is removed, which ends every connection (the others reconnect).
    epoch: watch::Sender<u64>,
    dispatch: Box<dyn Fn(Command) + Send + Sync>,
    asset: AssetFn,
    changed: Box<dyn Fn() + Send + Sync>,
}

/// The built page's files: bytes and MIME type for a path.
type AssetFn = Box<dyn Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync>;

impl Server {
    pub fn new(
        config_home: PathBuf,
        dispatch: impl Fn(Command) + Send + Sync + 'static,
        asset: impl Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync + 'static,
        changed: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            config_home,
            pairing: Mutex::new(None),
            epoch: watch::channel(0).0,
            dispatch: Box::new(dispatch),
            asset: Box::new(asset),
            changed: Box::new(changed),
        }
    }

    pub fn start_pairing(&self) -> String {
        let pin = new_pin();
        *self.pairing.lock().unwrap_or_else(|e| e.into_inner()) = Some(Pairing {
            pin: pin.clone(),
            until: Instant::now() + PAIRING_TIME,
            tries: 0,
        });
        pin
    }

    /// The PIN and the seconds it has left, while pairing is open.
    fn pairing_state(&self) -> Option<(String, u64)> {
        let mut pairing = self.pairing.lock().unwrap_or_else(|e| e.into_inner());
        match pairing.as_ref() {
            Some(open) if open.until > Instant::now() => Some((
                open.pin.clone(),
                open.until
                    .saturating_duration_since(Instant::now())
                    .as_secs(),
            )),
            Some(_) => {
                *pairing = None;
                None
            }
            None => None,
        }
    }

    fn remove(&self, id: &str) -> Result<()> {
        let mut saved = load(&self.config_home);
        saved.devices.retain(|device| device.id != id);
        save(&self.config_home, &saved)?;
        self.epoch.send_modify(|epoch| *epoch += 1);
        Ok(())
    }
}

pub fn router(server: Arc<Server>) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/assets/{*path}", get(asset))
        .route("/api/pair", post(pair))
        .route("/api/ws", get(socket))
        .with_state(server)
}

/// Requests from elsewhere, or by a host name, are refused before anything else.
fn admit(peer: SocketAddr, headers: &HeaderMap) -> std::result::Result<String, StatusCode> {
    if !local_address(peer.ip()) {
        return Err(StatusCode::FORBIDDEN);
    }
    checked_host(headers).ok_or(StatusCode::MISDIRECTED_REQUEST)
}

fn secure_headers(response: &mut Response) {
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
}

/// Removes the Content-Security-Policy meta tag the app build adds to its pages: it is
/// written for the app window, and the server sends its own policy for the phone.
fn strip_csp_meta(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<meta") {
        let Some(end) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start..start + end + 1];
        out.push_str(&rest[..start]);
        if !tag.to_ascii_lowercase().contains("content-security-policy") {
            out.push_str(tag);
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out
}

async fn page(
    Shared(server): Shared<Arc<Server>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let host = match admit(peer, &headers) {
        Ok(host) => host,
        Err(status) => return status.into_response(),
    };
    let Some((bytes, _)) = (server.asset)("remote.html") else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "The phone remote page is part of the installed Console+ build.",
        )
            .into_response();
    };
    let html = strip_csp_meta(&String::from_utf8_lossy(&bytes));
    let mut response = html.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(policy) = HeaderValue::from_str(&format!(
        "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
         font-src 'self'; connect-src 'self' ws://{host}; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    )) {
        headers.insert(header::CONTENT_SECURITY_POLICY, policy);
    }
    secure_headers(&mut response);
    response
}

async fn asset(
    Shared(server): Shared<Arc<Server>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    axum::extract::Path(path): axum::extract::Path<String>,
) -> Response {
    if let Err(status) = admit(peer, &headers) {
        return status.into_response();
    }
    if path
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some((bytes, mime)) = (server.asset)(&format!("assets/{path}")) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut response = bytes.into_response();
    if let Ok(value) = HeaderValue::from_str(&mime) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    secure_headers(&mut response);
    response
}

#[derive(Deserialize)]
struct PairRequest {
    pin: String,
    #[serde(default)]
    name: String,
}

#[derive(Serialize)]
struct PairResponse {
    token: String,
}

async fn pair(
    Shared(server): Shared<Arc<Server>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(request): Json<PairRequest>,
) -> Response {
    if let Err(status) = admit(peer, &headers) {
        return status.into_response();
    }
    let matched = {
        let mut pairing = server.pairing.lock().unwrap_or_else(|e| e.into_inner());
        let Some(open) = pairing.as_mut().filter(|open| open.until > Instant::now()) else {
            *pairing = None;
            return (
                StatusCode::FORBIDDEN,
                "Pairing isn't open. In Console+, choose Settings > Phone Remote > Pair a Phone.",
            )
                .into_response();
        };
        open.tries += 1;
        let matched = hash(request.pin.trim()) == hash(&open.pin);
        if matched || open.tries >= PAIRING_TRIES {
            *pairing = None;
        }
        matched
    };
    if !matched {
        return (StatusCode::UNAUTHORIZED, "That PIN isn't right.").into_response();
    }
    let token = random_hex();
    let name: String = request
        .name
        .chars()
        .filter(|c| !c.is_control())
        .take(40)
        .collect::<String>()
        .trim()
        .to_owned();
    let mut saved = load(&server.config_home);
    saved.devices.push(Device {
        id: uuid::Uuid::new_v4().to_string(),
        name: if name.is_empty() {
            "Phone".into()
        } else {
            name
        },
        token_hash: hash(&token),
        added: chrono::Utc::now().to_rfc3339(),
        last_seen: None,
    });
    if save(&server.config_home, &saved).is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    (server.changed)();
    let mut response = Json(PairResponse { token }).into_response();
    secure_headers(&mut response);
    response
}

#[derive(Deserialize)]
struct SocketQuery {
    token: String,
}

async fn socket(
    Shared(server): Shared<Arc<Server>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<SocketQuery>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let host = match admit(peer, &headers) {
        Ok(host) => host,
        Err(status) => return status.into_response(),
    };
    // Browsers always send Origin with a WebSocket; it must be this page.
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    if origin != Some(format!("http://{host}").as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let token_hash = hash(&query.token);
    let mut saved = load(&server.config_home);
    let Some(device) = saved
        .devices
        .iter_mut()
        .find(|device| device.token_hash == token_hash)
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    device.last_seen = Some(chrono::Utc::now().to_rfc3339());
    let _ = save(&server.config_home, &saved);
    (server.changed)();
    upgrade
        .max_message_size(4096)
        .on_upgrade(move |socket| session(server, socket))
}

async fn session(server: Arc<Server>, mut socket: WebSocket) {
    let mut epoch = server.epoch.subscribe();
    epoch.borrow_and_update();
    let mut held: HashSet<&'static str> = HashSet::new();
    let mut window = Instant::now();
    let mut count = 0u32;
    let _ = socket.send(Message::Text(r#"{"t":"hello"}"#.into())).await;
    loop {
        let message = tokio::select! {
            message = socket.recv() => message,
            _ = epoch.changed() => break,
        };
        let Some(Ok(message)) = message else {
            break;
        };
        let Message::Text(text) = message else {
            continue;
        };
        if window.elapsed() >= Duration::from_secs(1) {
            window = Instant::now();
            count = 0;
        }
        count += 1;
        if count > MESSAGES_PER_SECOND {
            continue;
        }
        if let Some(command) = parse(&text) {
            if let Command::Button(button, pressed) = command {
                if pressed {
                    held.insert(button);
                } else {
                    held.remove(button);
                }
            }
            (server.dispatch)(command);
        }
    }
    for button in held {
        (server.dispatch)(Command::Button(button, false));
    }
}

/// The address phones use: this computer's address on the network it would use to reach
/// the internet (a UDP connect sends nothing).
fn lan_address() -> Option<IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:80").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified() && local_address(ip)).then_some(ip)
}

struct Running {
    server: Arc<Server>,
    stop: oneshot::Sender<()>,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

fn running_server() -> Option<Arc<Server>> {
    RUNNING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|running| running.server.clone())
}

/// Carries out a phone's command the way a controller's would be.
fn dispatch(app: &AppHandle, command: Command) {
    use crate::model::InputEvent;
    let state = app.state::<AppState>();
    match command {
        Command::Button("ps", pressed) => {
            if !state.shell_has_focus() {
                if pressed {
                    crate::wake_from_controller(app);
                }
            } else {
                crate::emit(
                    app,
                    "input:button",
                    InputEvent {
                        button: "ps",
                        pressed,
                    },
                );
            }
        }
        Command::Button(button, pressed) => {
            if state.is_ui_active() {
                crate::emit(app, "input:button", InputEvent { button, pressed });
            } else {
                crate::media_remote::button(button, pressed);
            }
        }
        Command::Home => crate::go_home_from_controller(app),
        Command::Text(text) => {
            if crate::ensure_unlocked(&state).is_ok() {
                tauri::async_runtime::spawn(async move {
                    let _ = crate::osk::type_text(&text).await;
                });
            }
        }
        Command::Key(key) => {
            if crate::ensure_unlocked(&state).is_ok() {
                tauri::async_runtime::spawn(async move {
                    let _ = crate::osk::press_key(key).await;
                });
            }
        }
        // The shell decides: its own music player, if it is playing, else MPRIS.
        Command::Media(action) => crate::emit(app, "media:action", action),
        Command::Volume(delta) => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::system::step_volume(delta).await;
                app.state::<AppState>().refresh_status.notify_one();
            });
        }
    }
}

/// Starts the server, if it isn't running.
pub async fn start(app: &AppHandle) -> Result<()> {
    if running_server().is_some() {
        return Ok(());
    }
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", PORT))
        .await
        .map_err(|error| {
            DeckError::new(
                "remote",
                format!("The phone remote couldn't use port {PORT}: {error}"),
            )
        })?;
    let state = app.state::<AppState>();
    let (dispatch_app, asset_app, changed_app) = (app.clone(), app.clone(), app.clone());
    let server = Arc::new(Server::new(
        state.config_home.clone(),
        move |command| dispatch(&dispatch_app, command),
        move |path| {
            // The resolver answers unknown paths with index.html; only serve what was asked.
            let asset = asset_app.asset_resolver().get(path.to_owned())?;
            let html = asset.mime_type.starts_with("text/html");
            (html == path.ends_with(".html")).then_some((asset.bytes, asset.mime_type))
        },
        move || crate::emit(&changed_app, "remote:changed", ()),
    ));
    let (stop, stopped) = oneshot::channel::<()>();
    let routes = router(server.clone());
    *RUNNING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Running {
        server: server.clone(),
        stop,
    });
    *LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = None;
    tauri::async_runtime::spawn(async move {
        let shutdown = async move {
            let _ = stopped.await;
            // End open connections too, so shutting down doesn't wait for them.
            server.epoch.send_modify(|epoch| *epoch += 1);
        };
        if let Err(error) = axum::serve(
            listener,
            routes.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(shutdown)
        .await
        {
            *LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(format!("The phone remote stopped: {error}"));
        }
    });
    Ok(())
}

pub fn stop() {
    if let Some(running) = RUNNING.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = running.stop.send(());
    }
}

/// Starts the server at launch when the user left it on.
pub async fn restore(app: AppHandle) {
    let state = app.state::<AppState>();
    let enabled = state
        .store
        .run(|db| storage::settings(db))
        .await
        .is_ok_and(|settings| settings.phone_remote);
    if enabled {
        if let Err(error) = start(&app).await {
            *LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = Some(error.message);
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    id: String,
    name: String,
    added: String,
    last_seen: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteState {
    enabled: bool,
    running: bool,
    url: Option<String>,
    /// The address as a QR code (an SVG image).
    qr_svg: Option<String>,
    pin: Option<String>,
    pin_seconds: Option<u64>,
    devices: Vec<DeviceInfo>,
    error: Option<String>,
}

fn qr_svg(text: &str) -> Option<String> {
    use qrcode::render::svg;
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    Some(
        code.render::<svg::Color>()
            .min_dimensions(240, 240)
            .dark_color(svg::Color("#000000"))
            .light_color(svg::Color("#ffffff"))
            .build(),
    )
}

async fn current_state(state: &AppState) -> Result<RemoteState> {
    let settings = state.store.run(|db| storage::settings(db)).await?;
    let server = running_server();
    let url = server
        .as_ref()
        .and_then(|_| lan_address())
        .map(|ip| match ip {
            IpAddr::V4(v4) => format!("http://{v4}:{PORT}/"),
            IpAddr::V6(v6) => format!("http://[{v6}]:{PORT}/"),
        });
    let pairing = server.as_ref().and_then(|server| server.pairing_state());
    Ok(RemoteState {
        enabled: settings.phone_remote,
        running: server.is_some(),
        qr_svg: url.as_deref().and_then(qr_svg),
        url,
        pin: pairing.as_ref().map(|(pin, _)| pin.clone()),
        pin_seconds: pairing.map(|(_, seconds)| seconds),
        devices: load(&state.config_home)
            .devices
            .into_iter()
            .map(|device| DeviceInfo {
                id: device.id,
                name: device.name,
                added: device.added,
                last_seen: device.last_seen,
            })
            .collect(),
        error: LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()).clone(),
    })
}

#[tauri::command]
pub async fn remote_state(state: State<'_, AppState>) -> Result<RemoteState> {
    current_state(&state).await
}

#[tauri::command]
pub async fn set_phone_remote(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<RemoteState> {
    crate::ensure_unlocked(&state)?;
    state
        .store
        .run(move |db| {
            let mut settings = storage::settings(db)?;
            settings.phone_remote = enabled;
            storage::save_settings(db, settings)
        })
        .await?;
    if enabled {
        if let Err(error) = start(&app).await {
            *LAST_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = Some(error.message.clone());
            return Err(error);
        }
    } else {
        stop();
    }
    current_state(&state).await
}

#[tauri::command]
pub async fn start_remote_pairing(state: State<'_, AppState>) -> Result<RemoteState> {
    crate::ensure_unlocked(&state)?;
    let server = running_server()
        .ok_or_else(|| DeckError::new("remote", "Turn the phone remote on first."))?;
    server.start_pairing();
    current_state(&state).await
}

#[tauri::command]
pub async fn remove_remote_device(state: State<'_, AppState>, id: String) -> Result<RemoteState> {
    crate::ensure_unlocked(&state)?;
    match running_server() {
        Some(server) => server.remove(&id)?,
        None => {
            let mut saved = load(&state.config_home);
            saved.devices.retain(|device| device.id != id);
            save(&state.config_home, &saved)?;
        }
    }
    current_state(&state).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_phone_messages() {
        assert_eq!(
            parse(r#"{"t":"button","b":"cross","p":true}"#),
            Some(Command::Button("cross", true))
        );
        assert_eq!(parse(r#"{"t":"button","b":"turbo","p":true}"#), None);
        assert_eq!(parse(r#"{"t":"button","b":"cross"}"#), None);
        assert_eq!(
            parse(r#"{"t":"text","s":"hello"}"#),
            Some(Command::Text("hello".into()))
        );
        assert_eq!(parse(r#"{"t":"text","s":"a\nb"}"#), None);
        assert_eq!(
            parse(&format!(r#"{{"t":"text","s":"{}"}}"#, "x".repeat(501))),
            None
        );
        assert_eq!(
            parse(r#"{"t":"key","k":"BackSpace"}"#),
            Some(Command::Key("BackSpace"))
        );
        assert_eq!(parse(r#"{"t":"key","k":"Super_L"}"#), None);
        assert_eq!(
            parse(r#"{"t":"media","a":"next"}"#),
            Some(Command::Media("next"))
        );
        assert_eq!(parse(r#"{"t":"media","a":"eject"}"#), None);
        assert_eq!(parse(r#"{"t":"volume","d":50}"#), Some(Command::Volume(10)));
        assert_eq!(parse(r#"{"t":"home"}"#), Some(Command::Home));
        assert_eq!(parse("not json"), None);
    }

    #[test]
    fn admits_only_the_local_network() {
        for ip in [
            "192.168.1.20",
            "10.0.0.5",
            "172.20.1.1",
            "127.0.0.1",
            "169.254.3.4",
            "::1",
            "fd12::1",
            "fe80::1",
            "::ffff:192.168.0.2",
        ] {
            assert!(local_address(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "172.32.0.1", "2001:db8::1", "::ffff:1.1.1.1"] {
            assert!(!local_address(ip.parse().unwrap()), "{ip}");
        }
        let host = |value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::HOST, HeaderValue::from_str(value).unwrap());
            checked_host(&headers)
        };
        assert_eq!(
            host("192.168.1.20:8787").as_deref(),
            Some("192.168.1.20:8787")
        );
        assert_eq!(host("[fe80::1]:8787").as_deref(), Some("[fe80::1]:8787"));
        assert_eq!(host("localhost:8787").as_deref(), Some("localhost:8787"));
        // A name that a remote site could point here (DNS rebinding).
        assert_eq!(host("evil.example:8787"), None);
        assert_eq!(host("192.168.1.20.nip.io"), None);
    }

    #[test]
    fn strips_the_app_csp() {
        let html = r#"<head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'self'"><title>x</title></head>"#;
        assert_eq!(
            strip_csp_meta(html),
            r#"<head><meta charset="utf-8"><title>x</title></head>"#
        );
        let qr = qr_svg("http://192.168.1.20:8787/").unwrap();
        assert!(qr.contains("<svg") && qr.contains("</svg>"));
        assert_eq!(new_pin().len(), 6);
        assert_eq!(random_hex().len(), 64);
    }

    /// For a browser check of the built page: serves `../dist` on 127.0.0.1:18787, writes
    /// the PIN to `$CONSOLEPLUS_REMOTE_CHECK/pin` and each command it gets to `commands`, and
    /// stops when a `done` file appears there (or after two minutes). Run `npm run build` first.
    #[tokio::test]
    #[ignore]
    async fn serves_the_built_page() {
        let Ok(dir) = std::env::var("CONSOLEPLUS_REMOTE_CHECK") else {
            return;
        };
        let dir = PathBuf::from(dir);
        let dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist");
        let config = tempfile::tempdir().unwrap();
        let log = dir.join("commands");
        std::fs::write(&log, "").unwrap();
        let server = Arc::new(Server::new(
            config.path().to_path_buf(),
            move |command| {
                use std::io::Write;
                let mut file = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
                writeln!(file, "{command:?}").unwrap();
            },
            move |path| {
                let bytes = std::fs::read(dist.join(path)).ok()?;
                let mime = match path.rsplit('.').next() {
                    Some("html") => "text/html",
                    Some("js") => "text/javascript",
                    Some("css") => "text/css",
                    _ => "application/octet-stream",
                };
                Some((bytes, mime.into()))
            },
            || (),
        ));
        std::fs::write(dir.join("pin"), server.start_pairing()).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:18787")
            .await
            .unwrap();
        let routes = router(server);
        let done = dir.join("done");
        let stop = async move {
            for _ in 0..1200 {
                if done.exists() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        axum::serve(
            listener,
            routes.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(stop)
        .await
        .unwrap();
    }

    /// Pairing over real HTTP on loopback: wrong PINs, the try limit, and a working PIN.
    #[tokio::test]
    async fn pairs_over_http() {
        let config = tempfile::tempdir().unwrap();
        let commands = Arc::new(Mutex::new(Vec::new()));
        let seen = commands.clone();
        let server = Arc::new(Server::new(
            config.path().to_path_buf(),
            move |command| seen.lock().unwrap().push(format!("{command:?}")),
            |path| {
                (path == "remote.html")
                    .then(|| (b"<html>remote</html>".to_vec(), "text/html".into()))
            },
            || (),
        ));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let routes = router(server.clone());
        tokio::spawn(async move {
            axum::serve(
                listener,
                routes.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::new();
        let base = format!("http://{address}");
        let page = client.get(format!("{base}/")).send().await.unwrap();
        assert_eq!(page.status(), 200);
        assert!(page.headers()[header::CONTENT_SECURITY_POLICY.as_str()]
            .to_str()
            .unwrap()
            .contains(&format!("ws://{address}")));
        // A host name is refused.
        let named = client
            .get(format!("{base}/"))
            .header(header::HOST.as_str(), "example.com")
            .send()
            .await
            .unwrap();
        assert_eq!(named.status(), StatusCode::MISDIRECTED_REQUEST.as_u16());
        let try_pin = |pin: &str| {
            client
                .post(format!("{base}/api/pair"))
                .json(&serde_json::json!({ "pin": pin, "name": "Test\u{7}Phone" }))
                .send()
        };
        // Not open yet.
        assert_eq!(try_pin("000000").await.unwrap().status(), 403);
        let pin = server.start_pairing();
        let wrong = if pin == "111111" { "222222" } else { "111111" };
        for _ in 0..PAIRING_TRIES - 1 {
            assert_eq!(try_pin(wrong).await.unwrap().status(), 401);
        }
        // The last try closes pairing, even with the right PIN after it.
        assert_eq!(try_pin(wrong).await.unwrap().status(), 401);
        assert_eq!(try_pin(&pin).await.unwrap().status(), 403);
        let pin = server.start_pairing();
        let paired = try_pin(&pin).await.unwrap();
        assert_eq!(paired.status(), 200);
        let token = paired.json::<serde_json::Value>().await.unwrap()["token"]
            .as_str()
            .unwrap()
            .to_owned();
        let saved = load(config.path());
        assert_eq!(saved.devices.len(), 1);
        assert_eq!(saved.devices[0].name, "TestPhone");
        assert_eq!(saved.devices[0].token_hash, hash(&token));
        assert!(!std::fs::read_to_string(saved_path(config.path()))
            .unwrap()
            .contains(&token));
        // A WebSocket from another page is refused, as is a wrong token.
        let upgrade = |token: &str, origin: &str| {
            client
                .get(format!("{base}/api/ws?token={token}"))
                .header("Connection", "Upgrade")
                .header("Upgrade", "websocket")
                .header("Sec-WebSocket-Version", "13")
                .header("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ==")
                .header("Origin", origin.to_owned())
                .send()
        };
        assert_eq!(
            upgrade(&token, "http://evil.example")
                .await
                .unwrap()
                .status(),
            403
        );
        assert_eq!(upgrade("nope", &base).await.unwrap().status(), 401);
        assert_eq!(upgrade(&token, &base).await.unwrap().status(), 101);
        server.remove(&saved.devices[0].id).unwrap();
        assert!(load(config.path()).devices.is_empty());
    }
}
