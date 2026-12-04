use crate::{
    model::{DeckError, Game, GameEvent, MediaApp, MediaKind, Result, Source},
    platform::tracking::{self as follow, Tracking},
    storage, system, AppState,
};
use chrono::Utc;
use futures_util::StreamExt;
use std::{
    collections::BTreeMap,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use tokio::process::Command;
use uuid::Uuid;
use zbus::{zvariant::OwnedObjectPath, Connection, Proxy};

const SYSTEMD: &str = "org.freedesktop.systemd1";
const SYSTEMD_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";
const UNIT: &str = "org.freedesktop.systemd1.Unit";

// Keep session services such as the compositor's portals on the host bus.
const LUTRIS_BUS_CONFIG: &str = r#"<busconfig>
    <type>session</type>
    <keep_umask/>
    <listen>unix:tmpdir=/tmp</listen>
    <auth>EXTERNAL</auth>
    <policy context="default">
        <allow send_destination="*"/>
        <allow receive_sender="*"/>
        <allow own="*"/>
    </policy>
</busconfig>"#;

#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub(crate) struct RunningSession {
    pub id: String,
    pub unit: String,
    session: String,
    started_at: i64,
    keyboard: bool,
    /// Journals written before tracking modes existed read as `Cgroup`.
    #[serde(default)]
    pub tracking: Tracking,
    /// The game loaded MangoHud, so the overlay preset changes during play.
    #[serde(default)]
    pub mangohud: bool,
    #[serde(skip)]
    closing: bool,
}

pub fn command_parts(command: &str) -> Result<Vec<String>> {
    shlex::split(command)
        .filter(|parts| parts.first().is_some_and(|part| !part.is_empty()))
        .ok_or_else(|| {
            DeckError::new(
                "invalidCommand",
                "Enter a launch command with balanced quotes.",
            )
        })
}

pub async fn close_game(state: &AppState) -> Result<()> {
    crate::ensure_unlocked(state)?;
    let mut running = state.running.lock().await;
    if let Some(session) = running.as_mut() {
        if session.tracking.hands_off() {
            // The unit may hold the launcher (Steam itself, say) rather than the game, and
            // may already have ended: close the game's windows, and stop the unit only while
            // the game has none yet.
            let windows = follow::windows(&session.unit, &session.tracking).await;
            if windows.is_empty() {
                let _ = system::output("systemctl", &["--user", "stop", &session.unit]).await;
            }
            for address in windows {
                crate::compositor::close_window(&address).await?;
            }
        } else {
            system::output("systemctl", &["--user", "stop", &session.unit]).await?;
        }
        session.closing = true;
    }
    Ok(())
}

pub async fn launch_game(app: &AppHandle, id: String, keyboard: bool) -> Result<()> {
    let state = app.state::<AppState>();
    crate::ensure_unlocked(&state)?;
    let mut running = state.running.lock().await;
    if running.is_some() {
        return Err(DeckError::new("gameRunning", "A game is already running."));
    }
    let game_id = id.clone();
    let game = state
        .store
        .run(move |db| Ok(storage::game(db, &game_id)?.0))
        .await?;
    let session = Uuid::new_v4().simple().to_string();
    let unit = format!("consoleplus-game-{session}.service");
    let (mut command, mode, mangohud) = game_command(&state, &game, &unit).await?;
    let started_at = Utc::now();
    let tracking = RunningSession {
        id,
        unit,
        session,
        started_at: started_at.timestamp(),
        keyboard,
        tracking: mode,
        mangohud,
        closing: false,
    };
    let journal = recovery_file();
    if let Some(path) = &journal {
        let temporary = path.with_extension("tmp");
        tokio::fs::write(&temporary, serde_json::to_vec(&tracking)?).await?;
        tokio::fs::rename(temporary, path).await?;
    }
    if let Err(error) = system::checked("systemd-run", &mut command).await {
        if let Some(path) = journal {
            let _ = tokio::fs::remove_file(path).await;
        }
        return Err(error);
    }
    *running = Some(tracking.clone());
    drop(running);
    monitor_game(app.clone(), tracking, false);
    Ok(())
}

fn recovery_file() -> Option<PathBuf> {
    if !crate::is_console_session() {
        return None;
    }
    let signature = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    if signature.is_empty()
        || !signature
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    Some(
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?)
            .join("hypr")
            .join(signature)
            .join("consoleplus-game.json"),
    )
}

pub(crate) async fn recover_game(app: &AppHandle) -> bool {
    let Some(current) = recovery_file() else {
        return false;
    };
    // A game started before the rename was journaled under the former name (PlayDeck).
    let legacy = current.with_file_name("playdeck-game.json");
    let (path, raw) = match tokio::fs::read(&current).await {
        Ok(raw) => (current, raw),
        Err(_) => match tokio::fs::read(&legacy).await {
            Ok(raw) => (legacy, raw),
            Err(_) => return false,
        },
    };
    let Ok(tracking) = serde_json::from_slice::<RunningSession>(&raw) else {
        return false;
    };
    if Uuid::parse_str(&tracking.session).is_err()
        || ![
            format!("consoleplus-game-{}.service", tracking.session),
            format!("playdeck-game-{}.service", tracking.session),
        ]
        .contains(&tracking.unit)
    {
        return false;
    }
    let state = app.state::<AppState>();
    let mut running = state.running.lock().await;
    if running.is_some() {
        return true;
    }
    let address = follow::find_window(&tracking.unit, &tracking.tracking).await;
    let unit_active = system::output(
        "systemctl",
        &["--user", "is-active", "--quiet", &tracking.unit],
    )
    .await
    .is_ok();
    // A hand-off game outlives its unit, so for it an open window is what counts.
    let alive = unit_active || (tracking.tracking.hands_off() && address.is_some());
    if !alive {
        let _ = tokio::fs::remove_file(path).await;
        return false;
    }
    let id = tracking.id.clone();
    if state
        .store
        .run(move |db| storage::game(db, &id).map(|_| ()))
        .await
        .is_err()
    {
        return false;
    }
    let mapped = address.is_some();
    if mapped {
        state.set_playing(true, tracking.keyboard);
        *state.game_window.lock().unwrap() = address;
        state.activity(|activity| activity.game_mapped = true);
    }
    *running = Some(tracking.clone());
    drop(running);
    monitor_game(app.clone(), tracking, mapped);
    true
}

fn monitor_game(app: AppHandle, tracking: RunningSession, recovered: bool) {
    tauri::async_runtime::spawn(async move {
        let RunningSession {
            id,
            unit,
            session,
            started_at,
            keyboard,
            tracking: mode,
            ..
        } = tracking;
        let started_at = chrono::DateTime::from_timestamp(started_at, 0).unwrap_or_else(Utc::now);
        let already_elapsed = (Utc::now() - started_at).to_std().unwrap_or_default();
        let start = Instant::now();
        let state = app.state::<AppState>();
        let mut exit = std::pin::pin!(wait_for_end(&state, &unit, &mode));
        let mut started = recovered;
        if !started {
            let on_hyprland = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
            let mut window = std::pin::pin!(async {
                if on_hyprland {
                    Some(wait_for_game_window(&unit, &mode).await)
                } else {
                    None
                }
            });
            let mut slow = std::pin::pin!(tokio::time::sleep(
                WINDOW_WAIT.saturating_sub(already_elapsed),
            ));
            let mut notified = false;
            let found = loop {
                tokio::select! {
                    biased;
                    _ = &mut exit => break None,
                    address = &mut window => break Some(address),
                    _ = &mut slow, if !notified => {
                        notified = true;
                        crate::emit(&app, "game:waiting", id.clone());
                    }
                }
            };
            if let Some(address) = found {
                let guard = state.running.lock().await;
                if guard.as_ref().is_some_and(|game| !game.closing) {
                    started = true;
                    state.set_playing(true, keyboard);
                    *state.game_window.lock().unwrap() = address.clone();
                    state.activity(|activity| activity.game_mapped = true);
                    crate::emit(
                        &app,
                        "game:started",
                        GameEvent {
                            id: id.clone(),
                            session_minutes: None,
                            unlocks: Vec::new(),
                        },
                    );
                    if let Err(error) = crate::hide_window(&app, &state) {
                        eprintln!("Console+: hiding launcher: {error}");
                    }
                    if let Some(address) = address {
                        focus_game_window(&address).await;
                    }
                }
                drop(guard);
                exit.await;
            }
        } else {
            exit.await;
        }

        let mut running = state.running.lock().await;
        let closed = running.as_ref().is_some_and(|game| game.closing);
        if let Some(path) = recovery_file() {
            let _ = tokio::fs::remove_file(path).await;
        }
        *state.game_window.lock().unwrap() = None;
        *running = None;
        state.set_playing(false, false);

        if started {
            let elapsed = already_elapsed.saturating_add(start.elapsed());
            let game_id = id.clone();
            let (minutes, unlocks) = match state
                .store
                .run(move |db| storage::record_session(db, &game_id, &session, started_at, elapsed))
                .await
            {
                Ok(minutes) => minutes,
                Err(error) => {
                    eprintln!("Console+: recording playtime: {error}");
                    (0, Vec::new())
                }
            };
            crate::emit(
                &app,
                "game:exited",
                GameEvent {
                    id,
                    session_minutes: Some(minutes),
                    unlocks,
                },
            );
            if let Err(error) = crate::show_window(&app, &state, true).await {
                eprintln!("Console+: restoring window after game: {error}");
            }
        } else {
            crate::emit(&app, "game:launch-ended", LaunchEnded { id, closed });
        }
    });
}

const WINDOW_WAIT: Duration = Duration::from_secs(30);

#[derive(Clone, serde::Serialize)]
pub struct TrackedGame {
    id: String,
    mapped: bool,
    waiting: bool,
}

#[derive(Clone, serde::Serialize)]
struct LaunchEnded {
    id: String,
    closed: bool,
}

#[tauri::command]
pub async fn running_game(state: tauri::State<'_, AppState>) -> Result<Option<TrackedGame>> {
    Ok(state.running.lock().await.as_ref().map(|game| {
        let mapped = state.ready.lock().unwrap().game_mapped;
        TrackedGame {
            id: game.id.clone(),
            mapped,
            waiting: !mapped
                && Utc::now().timestamp() - game.started_at >= WINDOW_WAIT.as_secs() as i64,
        }
    }))
}

async fn wait_for_game_window(unit: &str, mode: &Tracking) -> String {
    loop {
        if let Some(address) = follow::find_window(unit, mode).await {
            return address;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

pub(crate) async fn focus_game_window(address: &str) {
    if let Err(error) = crate::compositor::focus_client(address).await {
        eprintln!("Console+: focusing game: {error}");
    }
}

async fn game_command(
    state: &AppState,
    game: &Game,
    unit: &str,
) -> Result<(Command, Tracking, bool)> {
    let mut argv = command_parts(&game.data.launch_cmd)?;
    let mut environment = desktop_environment()?;
    if let Some(custom) = &game.data.env {
        for (name, value) in custom {
            if !valid_env_name(name) || value.contains('\0') {
                return Err(DeckError::new(
                    "invalidEnv",
                    format!("Invalid environment variable {name}."),
                ));
            }
            environment.insert(name.clone(), value.clone());
        }
    }
    let working_dir = match game.data.working_dir.as_deref() {
        Some(path) if !path.trim().is_empty() => absolute_path(path)?,
        _ => crate::home()?,
    };
    if !tokio::fs::metadata(&working_dir)
        .await
        .is_ok_and(|meta| meta.is_dir())
    {
        return Err(DeckError::new(
            "workingDirectory",
            format!(
                "Working directory {} does not exist.",
                working_dir.display()
            ),
        ));
    }
    let path = environment
        .get("PATH")
        .cloned()
        .unwrap_or_else(|| "/usr/bin".into());
    let path = path.as_str();
    let native_lutris = Path::new(&argv[0])
        .file_name()
        .is_some_and(|name| name == "lutris")
        && matches!(game.data.source, Source::Lutris)
        && argv.iter().any(|arg| arg.starts_with("lutris:rungameid/"));
    argv[0] = executable(&argv[0], path, &working_dir)
        .await?
        .to_string_lossy()
        .into_owned();
    // Decided before wrappers are added: under gamescope a Flatpak's window is gamescope's,
    // which stays in the unit, and the Flatpak rule still finds it there.
    let mode = match (
        game.data.source,
        game.data.steam_app_id,
        &game.data.cloud_service,
    ) {
        // The Steam client starts the game; its window carries the app ID.
        (Source::Steam, Some(app_id), _) => Tracking::WindowClass {
            class: format!("steam_app_{app_id}"),
        },
        // The service's browser profile may already be open, and then takes the link over.
        (Source::Cloud, _, Some(service)) => Tracking::WindowClass {
            class: crate::cloud::window_class(service),
        },
        _ => Tracking::for_command(&argv),
    };
    // Started on its own first, so the game's unit holds only the hand-off and closing the
    // game never stops the client.
    if matches!(game.data.source, Source::Steam) && !crate::steam::client_running() {
        let client: Vec<String> = argv
            .iter()
            .filter(|arg| !arg.starts_with("steam://"))
            .cloned()
            .collect();
        let mut command = unit_command(
            "consoleplus-steam-client",
            &working_dir,
            environment.clone(),
        );
        command.args(client).kill_on_drop(false);
        match command.status().await {
            // Give it time to set up, so the game's link goes to it instead of a second copy.
            Ok(status) if status.success() => crate::steam::wait_for_client(Duration::from_secs(20)).await,
            Ok(_) | Err(_) => eprintln!("Console+: starting the Steam client on its own failed; the launch starts it instead."),
        }
    }
    // An existing GtkApplication can handle this URI in its own cgroup.
    if native_lutris && lutris_is_open(state).await {
        let private_bus = executable("dbus-run-session", path, &working_dir).await?;
        let directory = state.artwork.directory();
        tokio::fs::create_dir_all(directory).await?;
        let config = directory.with_file_name("lutris-dbus.conf");
        tokio::fs::write(&config, LUTRIS_BUS_CONFIG).await?;
        argv.splice(
            0..0,
            [
                private_bus.to_string_lossy().into_owned(),
                format!("--config-file={}", config.display()),
                "--".into(),
            ],
        );
    }
    let settings = state.store.run(|db| storage::settings(db)).await?;
    // Steam and cloud games run outside this launch (in the Steam client, or a browser that
    // may already be open), so MangoHud can't be loaded into them from here.
    let preset = if matches!(game.data.source, Source::Steam | Source::Cloud) {
        crate::perf::OverlayPreset::Off
    } else {
        settings
            .perf_overlay_games
            .get(&game.id)
            .copied()
            .unwrap_or(settings.perf_overlay)
    };
    let (mangohud, gamescope_flag) =
        crate::perf::prepare_launch(preset, &mut environment, game.data.use_gamescope).await;
    if game.data.use_gamescope {
        let wrapper = executable("gamescope", path, &working_dir).await?;
        let mut wrapped = vec![wrapper.to_string_lossy().into_owned()];
        wrapped.extend(gamescope_flag.map(String::from));
        if let Some(args) = game
            .data
            .gamescope_args
            .as_deref()
            .filter(|args| !args.trim().is_empty())
        {
            wrapped.extend(shlex::split(args).ok_or_else(|| {
                DeckError::new("gamescope", "Check the quotes in the gamescope arguments.")
            })?);
        }
        if wrapped.last().is_none_or(|arg| arg != "--") {
            wrapped.push("--".into());
        }
        wrapped.extend(argv);
        argv = wrapped;
    }

    let mut command = unit_command(unit, &working_dir, environment);
    command.args(argv);
    Ok((command, mode, mangohud))
}

/// A `systemd-run` command that starts a transient user unit, ready for the program's argv.
/// The unit lasts while any process in its cgroup does, and is removed once it ends.
fn unit_command(unit: &str, working_dir: &Path, environment: BTreeMap<String, String>) -> Command {
    let mut command = Command::new("systemd-run");
    command
        .args([
            "--user",
            "--quiet",
            "--collect",
            "--expand-environment=no",
            "--property=Type=exec",
            "--property=ExitType=cgroup",
            "--property=TimeoutStopSec=5s",
        ])
        .arg(format!("--unit={unit}"))
        .arg("--working-directory")
        .arg(working_dir);
    for (key, value) in environment {
        command.arg(format!("--setenv={key}={value}"));
    }
    command.arg("--");
    command
}

/// Starts a desktop app in its own `consoleplus-app-<id>.service` unit, so the shell can tell
/// which windows and processes belong to it. Returns the unit's name.
pub(crate) async fn launch_app_unit(argv: &[String]) -> Result<String> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| DeckError::new("invalidCommand", "The app has no command."))?;
    let environment = desktop_environment()?;
    let home = crate::home()?;
    let path = environment
        .get("PATH")
        .map(String::as_str)
        .unwrap_or("/usr/bin")
        .to_owned();
    let program = executable(program, &path, &home).await?;
    let unit = format!("consoleplus-app-{}.service", Uuid::new_v4().simple());
    let mut command = unit_command(&unit, &home, environment);
    command.arg(program).args(args);
    system::checked("systemd-run", &mut command).await?;
    Ok(unit)
}

fn valid_env_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte == b'_' || byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte == b'_' || byte.is_ascii_alphanumeric())
}

fn desktop_environment() -> Result<BTreeMap<String, String>> {
    let mut environment = BTreeMap::new();
    for name in [
        "PATH",
        "LANG",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "XAUTHORITY",
        "XDG_RUNTIME_DIR",
        "XDG_SESSION_TYPE",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_DESKTOP",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_DATA_DIRS",
        "DBUS_SESSION_BUS_ADDRESS",
        "HYPRLAND_INSTANCE_SIGNATURE",
        "SSH_AUTH_SOCK",
        "PULSE_SERVER",
        "PIPEWIRE_REMOTE",
        "SDL_VIDEODRIVER",
        "SDL_AUDIODRIVER",
        "DRI_PRIME",
        "__NV_PRIME_RENDER_OFFLOAD",
        "__GLX_VENDOR_LIBRARY_NAME",
        "__VK_LAYER_NV_optimus",
        "VK_DRIVER_FILES",
        // The look apps get: the account's own, or the Console+ session's dark defaults.
        "GTK_THEME",
        "ADW_DEBUG_COLOR_SCHEME",
        "QT_QPA_PLATFORMTHEME",
        "QT_STYLE_OVERRIDE",
    ] {
        if let Ok(value) = std::env::var(name) {
            environment.insert(name.to_string(), value);
        }
    }
    environment
        .entry("PATH".into())
        .or_insert("/usr/local/bin:/usr/bin".into());
    environment.insert("HOME".into(), crate::home()?.to_string_lossy().into_owned());
    Ok(environment)
}

async fn lutris_is_open(state: &AppState) -> bool {
    matches!(
        tokio::time::timeout(Duration::from_millis(500), async {
            let bus = state.buses.session().await?;
            let proxy = zbus::fdo::DBusProxy::new(bus).await?;
            proxy
                .name_has_owner(
                    zbus::names::BusName::try_from("net.lutris.Lutris")
                        .map_err(zbus::Error::from)?,
                )
                .await
        })
        .await,
        Ok(Ok(true))
    )
}

/// How many one-second checks in a row must find no window before a hand-off game counts as closed.
const HANDOFF_CLOSED_CHECKS: u32 = 3;

/// Waits until the launch in `unit` has ended.
async fn wait_for_end(state: &AppState, unit: &str, mode: &Tracking) {
    if !mode.hands_off() {
        return wait_for_exit(state, unit).await;
    }
    // The unit says nothing reliable here: its launcher can exit straight away, or keep
    // running long after the game. Follow the windows instead.
    let mut seen = false;
    let mut misses = 0;
    loop {
        if follow::find_window(unit, mode).await.is_some() {
            seen = true;
            misses = 0;
        } else if seen {
            misses += 1;
            if misses >= HANDOFF_CLOSED_CHECKS {
                return;
            }
        } else if state
            .running
            .lock()
            .await
            .as_ref()
            .is_none_or(|game| game.closing)
        {
            return;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn wait_for_exit(state: &AppState, unit: &str) {
    if let Ok(bus) = state.buses.session().await {
        if watch_unit(bus, unit).await.is_ok() {
            return;
        }
    }
    loop {
        let output = tokio::time::timeout(
            Duration::from_secs(4),
            Command::new("systemctl")
                .args(["--user", "is-active", unit])
                .kill_on_drop(true)
                .output(),
        )
        .await;
        if let Ok(Ok(output)) = output {
            if matches!(
                String::from_utf8_lossy(&output.stdout).trim(),
                "inactive" | "failed" | "unknown"
            ) {
                return;
            }
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

async fn watch_unit(bus: &Connection, name: &str) -> zbus::Result<()> {
    let manager = Proxy::new(bus, SYSTEMD, SYSTEMD_PATH, MANAGER).await?;
    // Systemd emits state changes only to subscribers. The shared connection can already be subscribed.
    manager.call::<_, _, ()>("Subscribe", &()).await.or_else(|error| {
        if matches!(&error, zbus::Error::MethodError(name, _, _) if name.as_str() == "org.freedesktop.systemd1.AlreadySubscribed") {
            Ok(())
        } else {
            Err(error)
        }
    })?;
    let path: OwnedObjectPath = match manager.call("GetUnit", &(name,)).await {
        Ok(path) => path,
        Err(zbus::Error::MethodError(name, _, _))
            if name.as_str() == "org.freedesktop.systemd1.NoSuchUnit" =>
        {
            return Ok(())
        }
        Err(error) => return Err(error),
    };
    let proxy = Proxy::new(bus, SYSTEMD, path, UNIT).await?;
    let mut states = proxy
        .receive_property_changed::<String>("ActiveState")
        .await;
    loop {
        let active = tokio::time::timeout(Duration::from_secs(30), states.next()).await;
        let status = match active {
            Ok(Some(event)) => event.get().await?,
            Ok(None) => {
                return Err(zbus::Error::Failure(
                    "The systemd event stream closed.".into(),
                ))
            }
            Err(_) => {
                if matches!(manager.call::<_, _, OwnedObjectPath>("GetUnit", &(name,)).await,
                    Err(zbus::Error::MethodError(name, _, _)) if name.as_str() == "org.freedesktop.systemd1.NoSuchUnit")
                {
                    return Ok(());
                }
                continue;
            }
        };
        if matches!(status.as_str(), "inactive" | "failed") {
            return Ok(());
        }
    }
}

fn absolute_path(raw: &str) -> Result<PathBuf> {
    if let Some(path) = raw.strip_prefix("~/") {
        return Ok(crate::home()?.join(path));
    }
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return Ok(path);
    }
    Ok(crate::home()?.join(path))
}

async fn executable(name: &str, path: &str, cwd: &Path) -> Result<PathBuf> {
    let locations = if let Some(relative) = name.strip_prefix("~/") {
        vec![crate::home()?.join(relative)]
    } else if name.contains('/') {
        vec![cwd.join(name)]
    } else {
        std::env::split_paths(path)
            .map(|dir| cwd.join(dir).join(name))
            .collect()
    };
    for location in locations {
        if tokio::fs::metadata(&location)
            .await
            .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        {
            return Ok(location);
        }
    }
    Err(DeckError::new(
        "missingExecutable",
        format!("{name} is missing or is not executable."),
    ))
}

/// The command for a built-in web app, in the preferred installed browser.
pub fn web_app_command(
    home: &Path,
    data_home: &Path,
    app: &crate::browser::WebApp,
) -> Result<String> {
    use crate::{browser, platform::browsers};
    let installed = browsers::installed(&browsers::Places::system(home, data_home));
    let Some(chosen) = browser::choose(&installed, app.drm) else {
        // No browser at all: launching reports Chromium as the missing program.
        return Ok(format!("chromium --app={}", app.url));
    };
    if let Err(error) = browser::prepare_profile(chosen, app) {
        eprintln!(
            "Console+: preparing the {} profile for {}: {error}",
            chosen.name, app.id
        );
    }
    let argv = browser::command(chosen, app);
    shlex::try_join(argv.iter().map(String::as_str))
        .map_err(|error| DeckError::new("mediaConfig", error.to_string()))
}

/// YouTube's TV interface only opens for browsers that say they are a TV.
const TV_USER_AGENT: &str = "Mozilla/5.0 (SMART-TV; Linux; Tizen 5.0) AppleWebKit/538.1 (KHTML, like Gecko) Version/5.0 NativeTVAds Safari/538.1";

/// A native media app, found by its executable or its Flatpak.
struct NativeMedia {
    id: &'static str,
    name: &'static str,
    /// Executable name and the window class it gives its windows.
    executables: &'static [(&'static str, &'static str)],
    /// Flatpak ID, and whether that version reads controllers itself.
    flatpaks: &'static [(&'static str, bool)],
    remote_keys: bool,
    icon: Option<&'static str>,
}

const OPTIONAL_MEDIA: &[NativeMedia] = &[
    NativeMedia {
        id: "jellyfin",
        name: "Jellyfin",
        executables: &[(
            "jellyfinmediaplayer",
            "com.github.iwalton3.jellyfin-media-player",
        )],
        flatpaks: &[("com.github.iwalton3.jellyfin-media-player", true)],
        remote_keys: true,
        icon: Some("/mock-art/media-jellyfin.svg"),
    },
    NativeMedia {
        id: "plex",
        name: "Plex",
        executables: &[("plex-htpc", "Plex HTPC"), ("plex-desktop", "Plex")],
        // Plex HTPC has its own controller support; Plex Desktop doesn't.
        flatpaks: &[("tv.plex.PlexHTPC", false), ("tv.plex.PlexDesktop", true)],
        remote_keys: true,
        icon: None,
    },
    NativeMedia {
        id: "kodi",
        name: "Kodi",
        executables: &[("kodi", "Kodi")],
        flatpaks: &[("tv.kodi.Kodi", false)],
        remote_keys: false,
        icon: None,
    },
];

fn flatpak_installed(data_home: &Path, app_id: &str) -> bool {
    [
        PathBuf::from("/var/lib/flatpak/app"),
        data_home.join("flatpak/app"),
    ]
    .iter()
    .any(|apps| apps.join(app_id).join("current").exists())
}

/// The command, window class and remote setting for an installed native media app.
async fn find_native(
    spec: &NativeMedia,
    path: &str,
    home: &Path,
    data_home: &Path,
) -> Option<(String, String, bool)> {
    for (name, class) in spec.executables {
        if executable(name, path, home).await.is_ok() {
            let remote = spec.remote_keys && !(spec.id == "plex" && *name == "plex-htpc");
            return Some(((*name).to_owned(), (*class).to_owned(), remote));
        }
    }
    spec.flatpaks
        .iter()
        .find(|(app_id, _)| flatpak_installed(data_home, app_id))
        .map(|(app_id, remote)| {
            (
                format!("flatpak run {app_id}"),
                (*app_id).to_owned(),
                *remote,
            )
        })
}

// Each argument is one field of a web app's entry; a struct would only rename them.
#[allow(clippy::too_many_arguments)]
fn web_media(
    home: &Path,
    data_home: &Path,
    id: &'static str,
    name: &str,
    url: &'static str,
    drm: bool,
    user_agent: Option<&'static str>,
    icon: Option<&str>,
) -> Result<MediaApp> {
    let launch_cmd = web_app_command(
        home,
        data_home,
        &crate::browser::WebApp {
            id,
            url,
            kiosk: true,
            drm,
            user_agent,
        },
    )?;
    Ok(MediaApp {
        id: id.into(),
        name: name.into(),
        launch_cmd,
        icon: icon.map(String::from),
        kind: MediaKind::Web,
        url: Some(url.into()),
        drm,
        window_class: Some(crate::browser::window_class(id)),
        remote_keys: true,
    })
}

pub async fn media_apps(config_home: &Path, data_home: &Path) -> Result<Vec<MediaApp>> {
    let home = crate::home()?;
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin".into());
    let spotify = if executable("spotify", &path, &home).await.is_ok() {
        "spotify"
    } else {
        "flatpak run com.spotify.Client"
    };
    let mut apps = vec![
        MediaApp {
            id: "spotify".into(),
            name: "Spotify".into(),
            launch_cmd: spotify.into(),
            icon: Some("/mock-art/media-spotify.svg".into()),
            kind: MediaKind::App,
            url: None,
            drm: false,
            window_class: Some("spotify".into()),
            remote_keys: true,
        },
        web_media(
            &home,
            data_home,
            "youtube",
            "YouTube",
            "https://www.youtube.com/tv",
            false,
            Some(TV_USER_AGENT),
            Some("/mock-art/media-youtube.svg"),
        )?,
        web_media(
            &home,
            data_home,
            "netflix",
            "Netflix",
            "https://www.netflix.com/browse",
            true,
            None,
            None,
        )?,
    ];
    for spec in OPTIONAL_MEDIA {
        if let Some((launch_cmd, class, remote_keys)) =
            find_native(spec, &path, &home, data_home).await
        {
            apps.push(MediaApp {
                id: spec.id.into(),
                name: spec.name.into(),
                launch_cmd,
                icon: spec.icon.map(String::from),
                kind: MediaKind::App,
                url: None,
                drm: false,
                window_class: Some(class),
                remote_keys,
            });
        }
    }
    let file = config_home.join("consoleplus/media-apps.json");
    match tokio::fs::read(&file).await {
        Ok(json) => {
            let configured: Vec<MediaApp> = serde_json::from_slice(&json).map_err(|error| {
                DeckError::new("mediaConfig", format!("Check {}: {error}", file.display()))
            })?;
            for app in configured {
                if app.id.trim().is_empty() || app.name.trim().is_empty() {
                    return Err(DeckError::new(
                        "mediaConfig",
                        "Custom media apps need an ID and a name.",
                    ));
                }
                command_parts(&app.launch_cmd)?;
                if let Some(index) = apps.iter().position(|entry| entry.id == app.id) {
                    apps[index] = app;
                } else {
                    apps.push(app);
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
        Err(error) => return Err(error.into()),
    }
    Ok(apps)
}

pub async fn launch_media(app: &AppHandle, state: &AppState, id: &str) -> Result<()> {
    let app_entry = media_apps(&state.config_home, &state.data_home)
        .await?
        .into_iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| DeckError::missing("Media app", id))?;
    let argv = command_parts(&app_entry.launch_cmd)?;
    spawn_detached(app, state, &app_entry.name, argv).await
}

/// Starts an app that runs on its own (a media app, a cloud service) and hides Console+.
pub async fn spawn_detached(
    app: &AppHandle,
    state: &AppState,
    name: &str,
    argv: Vec<String>,
) -> Result<()> {
    let home = crate::home()?;
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin".into());
    let executable = executable(&argv[0], &path, &home).await?;
    let mut child = Command::new(executable)
        .args(&argv[1..])
        .current_dir(home)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    match tokio::time::timeout(Duration::from_millis(250), child.wait()).await {
        Ok(Ok(status)) if !status.success() => {
            return Err(DeckError::new(
                "mediaLaunch",
                format!("{name} could not start ({status})."),
            ));
        }
        Ok(Err(error)) => return Err(error.into()),
        Ok(Ok(_)) => (),
        Err(_) => {
            tauri::async_runtime::spawn(async move {
                let _ = child.wait().await;
            });
        }
    }
    crate::hide_window(app, state)
}
