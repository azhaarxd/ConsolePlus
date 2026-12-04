use crate::{
    model::{Controller, ControllerFamily, DeckError, InputEvent, Result, UnmappedPad},
    reconnect::Link,
    AppState,
};
use sdl2::{
    controller::{Axis, Button, GameController},
    event::Event,
    joystick::{HatState, Joystick},
    JoystickSubsystem,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    ffi::{c_char, c_ulong, c_void},
    fs::{File, OpenOptions},
    io::ErrorKind,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::fs::OpenOptionsExt,
    },
    path::{Path, PathBuf},
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State};

/// Work for the SDL thread, which owns every SDL object.
enum Request {
    /// Report raw input from pads without a layout, for setting one up.
    Capture(bool),
    AddMapping(String),
}

static REQUESTS: Mutex<Option<mpsc::Sender<Request>>> = Mutex::new(None);
static UNMAPPED: Mutex<Vec<UnmappedPad>> = Mutex::new(Vec::new());

fn request(request: Request) -> Result<()> {
    REQUESTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|sender| sender.send(request).ok())
        .ok_or_else(|| DeckError::new("controller", "Controller support isn't running."))
}

/// Button layouts: the community database the package installs, then the user's own pads
/// set up in Settings, which win.
fn mapping_files(config_home: &Path) -> [PathBuf; 2] {
    [
        PathBuf::from("/usr/share/consoleplus/gamecontrollerdb.txt"),
        user_mappings(config_home),
    ]
}

fn user_mappings(config_home: &Path) -> PathBuf {
    config_home.join("consoleplus/gamecontrollerdb.txt")
}

/// Whose button labels a pad has: SDL's own idea of the pad first, then the maker.
fn family(kind: Option<u32>, vendor: Option<u16>) -> ControllerFamily {
    use sdl2::sys::SDL_GameControllerType::*;
    const fn n(kind: sdl2::sys::SDL_GameControllerType) -> u32 {
        kind as u32
    }
    match kind {
        Some(k)
            if k == n(SDL_CONTROLLER_TYPE_PS3)
                || k == n(SDL_CONTROLLER_TYPE_PS4)
                || k == n(SDL_CONTROLLER_TYPE_PS5) =>
        {
            ControllerFamily::Playstation
        }
        Some(k)
            if k == n(SDL_CONTROLLER_TYPE_NINTENDO_SWITCH_PRO)
                || k == n(SDL_CONTROLLER_TYPE_NINTENDO_SWITCH_JOYCON_LEFT)
                || k == n(SDL_CONTROLLER_TYPE_NINTENDO_SWITCH_JOYCON_RIGHT)
                || k == n(SDL_CONTROLLER_TYPE_NINTENDO_SWITCH_JOYCON_PAIR) =>
        {
            ControllerFamily::Nintendo
        }
        // Luna, Stadia and Shield pads carry Xbox-style A/B/X/Y.
        Some(k)
            if k == n(SDL_CONTROLLER_TYPE_XBOX360)
                || k == n(SDL_CONTROLLER_TYPE_XBOXONE)
                || k == n(SDL_CONTROLLER_TYPE_AMAZON_LUNA)
                || k == n(SDL_CONTROLLER_TYPE_GOOGLE_STADIA)
                || k == n(SDL_CONTROLLER_TYPE_NVIDIA_SHIELD) =>
        {
            ControllerFamily::Xbox
        }
        _ => match vendor {
            Some(0x054c) => ControllerFamily::Playstation,
            Some(0x057e) => ControllerFamily::Nintendo,
            // Microsoft, and Valve's Steam Controller and Deck.
            Some(0x045e | 0x28de) => ControllerFamily::Xbox,
            _ => ControllerFamily::Generic,
        },
    }
}

fn controller_family(controller: &GameController) -> ControllerFamily {
    use sdl2::sys::{SDL_GameControllerFromInstanceID, SDL_GameControllerGetType};
    let kind = unsafe {
        let raw = SDL_GameControllerFromInstanceID(controller.instance_id() as i32);
        (!raw.is_null()).then(|| SDL_GameControllerGetType(raw) as u32)
    };
    family(kind, controller.vendor_id())
}

/// A pad SDL has no layout for. Only its raw buttons, hats and axes are known.
struct RawPad {
    joystick: Joystick,
    guid: String,
    /// Where each axis rests, and whether it's pushed far enough to have been reported.
    rest: Vec<i16>,
    pushed: Vec<bool>,
}

fn open_raw(joysticks: &JoystickSubsystem, index: u32, pads: &mut HashMap<u32, RawPad>) {
    let Ok(joystick) = joysticks.open(index) else {
        return;
    };
    let id = joystick.instance_id();
    if pads.contains_key(&id) {
        return;
    }
    let axes = joystick.num_axes();
    let rest = (0..axes)
        .map(|axis| unsafe {
            use sdl2::sys::{
                SDL_JoystickFromInstanceID, SDL_JoystickGetAxisInitialState, SDL_bool,
            };
            let raw = SDL_JoystickFromInstanceID(id as i32);
            let mut value = 0i16;
            if !raw.is_null()
                && SDL_JoystickGetAxisInitialState(raw, axis as i32, &mut value)
                    == SDL_bool::SDL_TRUE
            {
                value
            } else {
                joystick.axis(axis).unwrap_or(0)
            }
        })
        .collect::<Vec<_>>();
    let guid = joystick.guid().string();
    pads.insert(
        id,
        RawPad {
            joystick,
            guid,
            pushed: vec![false; rest.len()],
            rest,
        },
    );
}

fn publish_unmapped(app: &AppHandle, pads: &HashMap<u32, RawPad>) {
    let mut list = pads
        .iter()
        .map(|(&id, pad)| UnmappedPad {
            id,
            name: pad.joystick.name(),
            guid: pad.guid.clone(),
        })
        .collect::<Vec<_>>();
    list.sort_by_key(|pad| pad.id);
    let mut current = UNMAPPED.lock().unwrap_or_else(|e| e.into_inner());
    if *current != list {
        *current = list.clone();
        drop(current);
        crate::emit(app, "controller:unmapped", list);
    }
}

#[derive(Clone, Serialize)]
struct RawInput {
    id: u32,
    /// In SDL mapping syntax: b3, h0.4, +a1, a2.
    input: String,
}

/// The mapping input an axis movement stands for once it's pushed well away from rest:
/// the whole axis for a trigger resting at one end, else the half the stick moved into.
fn axis_input(axis: u8, rest: i16, value: i16) -> Option<String> {
    let (rest, value) = (i32::from(rest), i32::from(value));
    if (value - rest).abs() < 20_000 {
        return None;
    }
    Some(if rest.abs() > 20_000 {
        format!("a{axis}{}", if rest > 0 { "~" } else { "" })
    } else {
        format!("{}a{axis}", if value > rest { "+" } else { "-" })
    })
}

const TARGETS: [&str; 21] = [
    "a",
    "b",
    "x",
    "y",
    "back",
    "guide",
    "start",
    "leftstick",
    "rightstick",
    "leftshoulder",
    "rightshoulder",
    "dpup",
    "dpdown",
    "dpleft",
    "dpright",
    "leftx",
    "lefty",
    "rightx",
    "righty",
    "lefttrigger",
    "righttrigger",
];

fn valid_input(input: &str) -> bool {
    let digits = |s: &str, max: usize| {
        !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_digit())
    };
    if let Some(button) = input.strip_prefix('b') {
        return digits(button, 3);
    }
    if let Some(hat) = input.strip_prefix('h') {
        return hat.split_once('.').is_some_and(|(index, mask)| {
            digits(index, 2) && matches!(mask, "1" | "2" | "4" | "8")
        });
    }
    let input = input.strip_prefix(['+', '-']).unwrap_or(input);
    let input = input.strip_suffix('~').unwrap_or(input);
    input.strip_prefix('a').is_some_and(|axis| digits(axis, 2))
}

#[derive(Deserialize)]
pub struct Binding {
    target: String,
    input: String,
}

/// One line of SDL's mapping database for a pad set up in Settings.
fn mapping_line(guid: &str, name: &str, bindings: &[Binding]) -> Result<String> {
    let invalid = |message: &str| DeckError::new("controller", message.to_owned());
    if guid.len() != 32 || !guid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("That controller can't be identified."));
    }
    let name = name
        .chars()
        .filter(|c| *c != ',' && !c.is_control())
        .collect::<String>();
    let name = match name.trim() {
        "" => "Controller".to_owned(),
        trimmed => trimmed.chars().take(64).collect(),
    };
    let mut seen = HashSet::new();
    let mut line = format!("{},{name},", guid.to_ascii_lowercase());
    for binding in bindings {
        if !TARGETS.contains(&binding.target.as_str()) || !valid_input(&binding.input) {
            return Err(invalid("A button in this layout isn't valid."));
        }
        if !seen.insert(binding.target.as_str()) {
            return Err(invalid("A button is set twice in this layout."));
        }
        line.push_str(&format!("{}:{},", binding.target, binding.input));
    }
    if !seen.contains("a") || !seen.contains("b") {
        return Err(invalid("Set at least the bottom and right face buttons."));
    }
    line.push_str("platform:Linux,");
    Ok(line)
}

/// Pads SDL has no layout for.
#[tauri::command]
pub fn unmapped_controllers() -> Vec<UnmappedPad> {
    UNMAPPED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[tauri::command]
pub fn controller_capture(on: bool) -> Result<()> {
    request(Request::Capture(on))
}

/// Saves a pad's layout to the user's mapping file and applies it at once: SDL then
/// reports the pad as a controller.
#[tauri::command]
pub async fn save_controller_mapping(
    state: State<'_, AppState>,
    guid: String,
    name: String,
    bindings: Vec<Binding>,
) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    let line = mapping_line(&guid, &name, &bindings)?;
    let path = user_mappings(&state.config_home);
    let existing = match tokio::fs::read_to_string(&path).await {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    let prefix = format!("{},", guid.to_ascii_lowercase());
    let mut text = existing
        .lines()
        .filter(|entry| !entry.to_ascii_lowercase().starts_with(&prefix))
        .map(|entry| format!("{entry}\n"))
        .collect::<String>();
    text.push_str(&line);
    text.push('\n');
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let temporary = path.with_extension("txt.tmp");
    tokio::fs::write(&temporary, text).await?;
    tokio::fs::rename(&temporary, &path).await?;
    request(Request::AddMapping(line))
}

pub fn run(app: AppHandle) {
    let ps_app = app.clone();
    let _ = std::thread::Builder::new()
        .name("consoleplus-ps-btn".into())
        .spawn(move || run_ps_button_monitor(ps_app));

    if let Err(error) = input_loop(&app) {
        eprintln!("Console+: SDL controller support: {error}");
    }
}

fn input_loop(app: &AppHandle) -> std::result::Result<(), String> {
    sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    // SDL otherwise turns SIGINT and SIGTERM into a quit event that nothing here acts on,
    // so `pkill consoleplus` and logging out could not stop Console+.
    sdl2::hint::set("SDL_NO_SIGNAL_HANDLERS", "1");
    // Buttons by position for every pad (Nintendo's A is the right button, not the bottom
    // one): prompts show each family's own labels, and Settings chooses which confirms.
    sdl2::hint::set("SDL_GAMECONTROLLER_USE_BUTTON_LABELS", "0");
    let context = sdl2::init()?;
    let subsystem = context.game_controller()?;
    let joysticks = context.joystick()?;
    let mut events = context.event_pump()?;
    let state = app.state::<AppState>();
    for file in mapping_files(&state.config_home) {
        if file.is_file() {
            if let Err(error) = subsystem.load_mappings(&file) {
                eprintln!(
                    "Console+: controller layouts in {}: {error}",
                    file.display()
                );
            }
        }
    }
    let (sender, requests) = mpsc::channel();
    *REQUESTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(sender);
    let mut playing = state.playing.subscribe();
    let mut controllers = HashMap::<u32, GameController>::new();
    let mut raw_pads = HashMap::<u32, RawPad>::new();
    let mut capture = false;
    let mut buttons = HashSet::<(u32, &'static str)>::new();
    // Held in remote mode, typed into a media app instead of reaching the UI.
    let mut remote_held = HashSet::<(u32, &'static str)>::new();

    loop {
        // Release all SDL/hidraw handles while a game is running so Proton/Wine has exclusive access.
        // The dedicated read-only evdev PS-button thread (`run_ps_button_monitor`) stays active at all times.
        if *playing.borrow_and_update() {
            for (_, button) in buttons.drain() {
                crate::emit(
                    app,
                    "input:button",
                    InputEvent {
                        button,
                        pressed: false,
                    },
                );
            }
            controllers.clear();
            raw_pads.clear();
            if tauri::async_runtime::block_on(playing.changed()).is_err() {
                return Ok(());
            }
            continue;
        }

        for index in 0..subsystem.num_joysticks().unwrap_or(0) {
            if subsystem.is_game_controller(index) {
                if let Ok(controller) = subsystem.open(index) {
                    controllers.insert(controller.instance_id(), controller);
                }
            } else {
                open_raw(&joysticks, index, &mut raw_pads);
            }
        }
        publish_unmapped(app, &raw_pads);

        let mut next_battery = std::time::Instant::now();
        while !*playing.borrow() {
            while let Ok(request) = requests.try_recv() {
                match request {
                    Request::Capture(on) => {
                        capture = on;
                        for pad in raw_pads.values_mut() {
                            pad.pushed.fill(false);
                        }
                    }
                    Request::AddMapping(line) => {
                        // SDL then reports a matching pad that's connected as a controller.
                        if let Err(error) = subsystem.add_mapping(&line) {
                            eprintln!("Console+: controller layout: {error}");
                        }
                    }
                }
            }
            let ui_active = state.is_ui_active();
            if ui_active && !remote_held.is_empty() {
                for (_, button) in remote_held.drain() {
                    crate::media_remote::button(button, false);
                }
            }
            if !ui_active && !buttons.is_empty() {
                for (_, button) in buttons.drain() {
                    crate::emit(
                        app,
                        "input:button",
                        InputEvent {
                            button,
                            pressed: false,
                        },
                    );
                }
            }
            if ui_active && next_battery <= std::time::Instant::now() {
                update_status(&state, &controllers);
                next_battery = std::time::Instant::now() + std::time::Duration::from_secs(5);
            }

            let timeout_ms = if ui_active { 150 } else { 400 };
            let Some(event) = events.wait_event_timeout(timeout_ms) else {
                continue;
            };
            if *playing.borrow() {
                break;
            }

            match event {
                Event::ControllerDeviceAdded { which, .. } => {
                    if let Ok(controller) = subsystem.open(which) {
                        if raw_pads.remove(&controller.instance_id()).is_some() {
                            publish_unmapped(app, &raw_pads);
                        }
                        controllers.insert(controller.instance_id(), controller);
                        if state.is_ui_active() {
                            update_status(&state, &controllers);
                        }
                    }
                }
                Event::JoyDeviceAdded { which, .. } => {
                    if !subsystem.is_game_controller(which) {
                        open_raw(&joysticks, which, &mut raw_pads);
                        publish_unmapped(app, &raw_pads);
                    }
                }
                Event::JoyDeviceRemoved { which, .. } => {
                    if raw_pads.remove(&which).is_some() {
                        publish_unmapped(app, &raw_pads);
                    }
                }
                Event::JoyButtonDown {
                    which, button_idx, ..
                } if capture && raw_pads.contains_key(&which) => {
                    report_raw(app, which, format!("b{button_idx}"));
                }
                Event::JoyHatMotion {
                    which,
                    hat_idx,
                    state: hat,
                    ..
                } if capture && raw_pads.contains_key(&which) => {
                    if matches!(
                        hat,
                        HatState::Up | HatState::Right | HatState::Down | HatState::Left
                    ) {
                        report_raw(app, which, format!("h{hat_idx}.{}", hat.to_raw()));
                    }
                }
                Event::JoyAxisMotion {
                    which,
                    axis_idx,
                    value,
                    ..
                } if capture => {
                    let Some(pad) = raw_pads.get_mut(&which) else {
                        continue;
                    };
                    let index = usize::from(axis_idx);
                    let (Some(&rest), Some(pushed)) =
                        (pad.rest.get(index), pad.pushed.get_mut(index))
                    else {
                        continue;
                    };
                    if *pushed {
                        // Report again only after it has gone back near rest.
                        *pushed = (i32::from(value) - i32::from(rest)).abs() > 8_000;
                    } else if let Some(input) = axis_input(axis_idx, rest, value) {
                        *pushed = true;
                        report_raw(app, which, input);
                    }
                }
                Event::ControllerDeviceRemoved { which, .. } => {
                    controllers.remove(&which);
                    remote_held.retain(|&(id, button)| {
                        if id == which {
                            crate::media_remote::button(button, false);
                        }
                        id != which
                    });
                    buttons.retain(|&(id, button)| {
                        if id == which && state.is_ui_active() {
                            crate::emit(
                                app,
                                "input:button",
                                InputEvent {
                                    button,
                                    pressed: false,
                                },
                            );
                        }
                        id != which
                    });
                    if state.is_ui_active() {
                        update_status(&state, &controllers);
                    }
                }
                Event::ControllerButtonDown { which, button, .. }
                | Event::ControllerButtonUp { which, button, .. } => {
                    // Guide / PS button is handled authoritatively by `run_ps_button_monitor` via evdev BTN_MODE
                    // so it works identically whether Console+ is hidden, open, or overlaying a game without double-firing.
                    if button == Button::Guide {
                        continue;
                    }
                    let pressed = matches!(event, Event::ControllerButtonDown { .. });

                    if !state.is_ui_active() {
                        // Remote mode: the button may type into a focused media app.
                        if let Some(button) =
                            button_name(button).filter(|_| controllers.contains_key(&which))
                        {
                            remote_edge(&mut remote_held, which, button, pressed);
                        }
                        continue;
                    }

                    if let Some(button) =
                        button_name(button).filter(|_| controllers.contains_key(&which))
                    {
                        edge(app, &mut buttons, which, button, pressed);
                    }
                }
                Event::ControllerAxisMotion {
                    which, axis, value, ..
                } if !state.is_ui_active() && controllers.contains_key(&which) => match axis {
                    Axis::LeftX => remote_stick(&mut remote_held, which, value, "left", "right"),
                    Axis::LeftY => remote_stick(&mut remote_held, which, value, "up", "down"),
                    _ => (),
                },
                Event::ControllerAxisMotion {
                    which, axis, value, ..
                } if state.is_ui_active() && controllers.contains_key(&which) => match axis {
                    Axis::TriggerLeft => {
                        let threshold = if buttons.contains(&(which, "l2")) {
                            9_000
                        } else {
                            15_000
                        };
                        edge(app, &mut buttons, which, "l2", value > threshold);
                    }
                    Axis::TriggerRight => {
                        let threshold = if buttons.contains(&(which, "r2")) {
                            9_000
                        } else {
                            15_000
                        };
                        edge(app, &mut buttons, which, "r2", value > threshold);
                    }
                    Axis::LeftX => {
                        update_stick_axis(app, &mut buttons, which, value, "left", "right");
                    }
                    Axis::LeftY => {
                        update_stick_axis(app, &mut buttons, which, value, "up", "down");
                    }
                    _ => (),
                },
                _ => (),
            }
        }
    }
}

fn remote_edge(
    held: &mut HashSet<(u32, &'static str)>,
    id: u32,
    button: &'static str,
    pressed: bool,
) {
    let changed = if pressed {
        held.insert((id, button))
    } else {
        held.remove(&(id, button))
    };
    if changed {
        crate::media_remote::button(button, pressed);
    }
}

/// The left stick in remote mode, as a D-pad.
fn remote_stick(
    held: &mut HashSet<(u32, &'static str)>,
    id: u32,
    value: i16,
    negative: &'static str,
    positive: &'static str,
) {
    let threshold = |button| {
        if held.contains(&(id, button)) {
            11_000
        } else {
            18_000
        }
    };
    let value = i32::from(value);
    let (negative_on, positive_on) = (value < -threshold(negative), value > threshold(positive));
    remote_edge(held, id, negative, negative_on);
    remote_edge(held, id, positive, positive_on);
}

fn report_raw(app: &AppHandle, id: u32, input: String) {
    crate::emit(app, "controller:raw", RawInput { id, input });
}

fn update_stick_axis(
    app: &AppHandle,
    buttons: &mut HashSet<(u32, &'static str)>,
    id: u32,
    value: i16,
    neg_btn: &'static str,
    pos_btn: &'static str,
) {
    let neg_thresh: i32 = if buttons.contains(&(id, neg_btn)) {
        11_000
    } else {
        18_000
    };
    let pos_thresh: i32 = if buttons.contains(&(id, pos_btn)) {
        11_000
    } else {
        18_000
    };
    let v = value as i32;
    let neg_active = v < -neg_thresh;
    let pos_active = v > pos_thresh;

    if neg_active {
        edge(app, buttons, id, pos_btn, false);
        edge(app, buttons, id, neg_btn, true);
    } else if pos_active {
        edge(app, buttons, id, neg_btn, false);
        edge(app, buttons, id, pos_btn, true);
    } else {
        edge(app, buttons, id, neg_btn, false);
        edge(app, buttons, id, pos_btn, false);
    }
}

fn edge(
    app: &AppHandle,
    buttons: &mut HashSet<(u32, &'static str)>,
    id: u32,
    button: &'static str,
    pressed: bool,
) {
    let changed = if pressed {
        buttons.insert((id, button))
    } else {
        buttons.remove(&(id, button))
    };
    if changed {
        crate::emit(app, "input:button", InputEvent { button, pressed });
    }
}

fn button_name(button: Button) -> Option<&'static str> {
    Some(match button {
        Button::A => "cross",
        Button::B => "circle",
        Button::X => "square",
        Button::Y => "triangle",
        Button::DPadUp => "up",
        Button::DPadDown => "down",
        Button::DPadLeft => "left",
        Button::DPadRight => "right",
        Button::LeftShoulder => "l1",
        Button::RightShoulder => "r1",
        Button::Start => "options",
        Button::Back => "share",
        Button::Guide => "ps",
        _ => return None,
    })
}

fn update_status(state: &AppState, controllers: &HashMap<u32, GameController>) {
    let controller = controllers
        .values()
        .min_by_key(|controller| (!is_sony(controller), controller.instance_id()))
        .map(|controller| Controller {
            connected: true,
            name: controller.name(),
            battery: if is_sony(controller) {
                dualshock_capacity()
            } else {
                None
            }
            .or_else(|| sdl_battery(controller)),
            family: controller_family(controller),
        })
        .or_else(|| {
            Some(Controller {
                connected: false,
                battery: None,
                name: "Controller".into(),
                family: ControllerFamily::default(),
            })
        });
    let changed = state.controller.send_if_modified(|previous| {
        if *previous == controller {
            return false;
        }
        *previous = controller.clone();
        true
    });
    if changed {
        let is_conn = controller.as_ref().is_some_and(|c| c.connected);
        crate::sync_controller_presence(state, is_conn);
    }
}

fn dualshock_capacity() -> Option<u8> {
    for supply in std::fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let name = supply.file_name();
        let lossy = name.to_string_lossy();
        if lossy.starts_with("ps-controller-battery-")
            || lossy.starts_with("sony_controller_battery_")
        {
            if let Some(capacity) = std::fs::read_to_string(supply.path().join("capacity"))
                .ok()
                .and_then(|value| value.trim().parse::<u8>().ok())
            {
                return Some(capacity.min(100));
            }
        }
    }
    None
}

/// DualShock 4 and DualSense pads, whose battery the kernel's hid-playstation driver reports.
fn is_sony(controller: &GameController) -> bool {
    controller.vendor_id() == Some(0x054c)
}

fn sdl_battery(controller: &GameController) -> Option<u8> {
    use sdl2::sys::{
        SDL_JoystickCurrentPowerLevel, SDL_JoystickFromInstanceID, SDL_JoystickPowerLevel::*,
    };
    let level = unsafe {
        let joystick = SDL_JoystickFromInstanceID(controller.instance_id() as i32);
        if joystick.is_null() {
            return None;
        }
        SDL_JoystickCurrentPowerLevel(joystick)
    };
    match level {
        SDL_JOYSTICK_POWER_EMPTY => Some(0),
        SDL_JOYSTICK_POWER_LOW => Some(20),
        SDL_JOYSTICK_POWER_MEDIUM => Some(50),
        SDL_JOYSTICK_POWER_FULL => Some(100),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Passive read-only evdev monitor for the PS, Xbox Guide and Nintendo Home buttons, which
// Linux drivers all report as BTN_MODE. Never touches /dev/hidraw* or grabs devices; uses
// EVIOCSMASK so the kernel wakes this thread only on BTN_MODE edges.
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[repr(C)]
struct LinuxInputEvent {
    tv_sec: i64,
    tv_usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

#[repr(C)]
struct InputMask {
    type_: u32,
    codes_size: u32,
    codes_ptr: u64,
}

extern "C" {
    fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
    fn ioctl(fd: i32, request: c_ulong, arg: *mut c_void) -> i32;
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
    fn inotify_init1(flags: i32) -> i32;
    fn inotify_add_watch(fd: i32, pathname: *const c_char, mask: u32) -> i32;
}

const O_NONBLOCK: i32 = 0o4000;
const O_CLOEXEC: i32 = 0o2000000;
const POLLIN: i16 = 0x0001;
const POLLERR: i16 = 0x0008;
const POLLHUP: i16 = 0x0010;
const POLLNVAL: i16 = 0x0020;

const IN_ATTRIB: u32 = 0x0000_0004;
const IN_CREATE: u32 = 0x0000_0100;
const IN_DELETE: u32 = 0x0000_0200;

const EV_KEY: u16 = 0x01;
const EV_REL: u32 = 0x02;
const EV_ABS: u32 = 0x03;
const EV_MSC: u32 = 0x04;
const BTN_SOUTH: usize = 0x130;
const BTN_MODE: u16 = 0x13c;
const KEY_Q: usize = 16;
const KEY_SPACE: usize = 57;

const KEY_CAP_BYTES: usize = 96;
const NAME_BYTES: usize = 128;
/// struct input_id: bustype, vendor, product, version.
const EVIOCGID: c_ulong = (2 << 30) | (8 << 16) | ((b'E' as c_ulong) << 8) | 0x02;
const EVIOCGNAME_128: c_ulong =
    (2 << 30) | ((NAME_BYTES as c_ulong) << 16) | ((b'E' as c_ulong) << 8) | 0x06;
const EVIOCGBIT_KEY: c_ulong =
    (2 << 30) | ((KEY_CAP_BYTES as c_ulong) << 16) | ((b'E' as c_ulong) << 8) | 0x21;
const EVIOCSMASK: c_ulong = (1 << 30)
    | ((std::mem::size_of::<InputMask>() as c_ulong) << 16)
    | ((b'E' as c_ulong) << 8)
    | 0x93;

struct EvdevPad {
    file: File,
    name: String,
    family: ControllerFamily,
}

fn has_bit(bits: &[u8], bit: usize) -> bool {
    bits.get(bit / 8)
        .is_some_and(|byte| (byte >> (bit % 8)) & 1 != 0)
}

/// A gamepad with a Guide-style button (PlayStation, Xbox, Nintendo and most others), not a
/// virtual keyboard that claims every key.
fn is_gamepad_caps(caps: &[u8]) -> bool {
    has_bit(caps, BTN_MODE as usize)
        && has_bit(caps, BTN_SOUTH)
        && !has_bit(caps, KEY_Q)
        && !has_bit(caps, KEY_SPACE)
}

fn read_evdev_name(fd: i32) -> String {
    let mut raw = [0u8; NAME_BYTES];
    let len = unsafe { ioctl(fd, EVIOCGNAME_128, raw.as_mut_ptr().cast()) };
    if len <= 0 {
        return "Wireless Controller".into();
    }
    let slice = &raw[..(len as usize).min(NAME_BYTES)];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let text = String::from_utf8_lossy(&slice[..end]).trim().to_owned();
    if text.is_empty() {
        "Wireless Controller".into()
    } else {
        text
    }
}

fn open_gamepad_evdev(path: &PathBuf) -> Option<EvdevPad> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK | O_CLOEXEC)
        .open(path)
        .ok()?;
    let fd = file.as_raw_fd();
    let mut caps = [0u8; KEY_CAP_BYTES];
    let rc = unsafe { ioctl(fd, EVIOCGBIT_KEY, caps.as_mut_ptr().cast()) };
    if rc < 0 || !is_gamepad_caps(&caps) {
        return None;
    }
    let name = read_evdev_name(fd);
    let mut id = [0u16; 4];
    let vendor = (unsafe { ioctl(fd, EVIOCGID, id.as_mut_ptr().cast()) } >= 0).then_some(id[1]);

    // Filter out high-frequency stick/trigger/motion events in the kernel.
    for ev_type in [EV_REL, EV_ABS, EV_MSC] {
        let mut mask = InputMask {
            type_: ev_type,
            codes_size: 0,
            codes_ptr: 0,
        };
        unsafe {
            let _ = ioctl(fd, EVIOCSMASK, (&mut mask as *mut InputMask).cast());
        }
    }
    let mut key_allow = [0u8; 48];
    key_allow[(BTN_MODE as usize) / 8] |= 1 << ((BTN_MODE as usize) % 8);
    let mut key_mask = InputMask {
        type_: EV_KEY as u32,
        codes_size: key_allow.len() as u32,
        codes_ptr: key_allow.as_ptr() as u64,
    };
    unsafe {
        let _ = ioctl(fd, EVIOCSMASK, (&mut key_mask as *mut InputMask).cast());
    }

    Some(EvdevPad {
        file,
        name,
        family: family(None, vendor),
    })
}

fn publish_evdev_presence(app: &AppHandle, state: &AppState, devices: &HashMap<PathBuf, EvdevPad>) {
    if let Some(pad) = devices.values().next() {
        let battery = dualshock_capacity();
        let next = Some(Controller {
            connected: true,
            name: pad.name.clone(),
            battery,
            family: pad.family,
        });
        let changed = state.controller.send_if_modified(|prev| {
            let already_connected = prev.as_ref().is_some_and(|c| c.connected);
            if already_connected
                && prev.as_ref().and_then(|c| c.battery).is_some()
                && battery.is_none()
            {
                return false;
            }
            if *prev == next {
                return false;
            }
            *prev = next.clone();
            true
        });
        if state.link.send_if_modified(|link| {
            if *link == Link::Connected {
                return false;
            }
            *link = Link::Connected;
            true
        }) {
            crate::emit(app, "controller:link", Link::Connected);
        }
        if changed {
            state.refresh_status.notify_one();
        }
        crate::sync_controller_presence(state, true);
    } else {
        let changed = state.controller.send_if_modified(|prev| {
            if prev.as_ref().is_none_or(|c| !c.connected) {
                return false;
            }
            *prev = Some(Controller {
                connected: false,
                battery: None,
                name: "Controller".into(),
                family: ControllerFamily::default(),
            });
            true
        });
        if changed {
            state.refresh_status.notify_one();
        }
        crate::sync_controller_presence(state, false);
    }
}

fn scan_gamepad_evdevs(
    app: &AppHandle,
    state: &AppState,
    devices: &mut HashMap<PathBuf, EvdevPad>,
) {
    let Ok(entries) = std::fs::read_dir("/dev/input") else {
        return;
    };
    let mut added = false;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("event") {
            continue;
        }
        let path = entry.path();
        if devices.contains_key(&path) {
            continue;
        }
        if let Some(pad) = open_gamepad_evdev(&path) {
            devices.insert(path, pad);
            added = true;
        }
    }
    if added {
        publish_evdev_presence(app, state, devices);
    }
}

fn drain_fd(fd: i32) {
    let mut scratch = [0u8; 512];
    loop {
        let n = unsafe { read(fd, scratch.as_mut_ptr().cast(), scratch.len()) };
        if n <= 0 {
            break;
        }
    }
}

/// Always-on passive read-only evdev monitor for BTN_MODE (the Guide-style button) and
/// controller hotplug.
fn run_ps_button_monitor(app: AppHandle) {
    let state = app.state::<AppState>();
    let inotify = unsafe {
        let raw = inotify_init1(O_NONBLOCK | O_CLOEXEC);
        if raw >= 0 {
            let _ = inotify_add_watch(
                raw,
                c"/dev/input".as_ptr(),
                IN_CREATE | IN_ATTRIB | IN_DELETE,
            );
            Some(OwnedFd::from_raw_fd(raw))
        } else {
            None
        }
    };

    let mut devices = HashMap::<PathBuf, EvdevPad>::new();
    scan_gamepad_evdevs(&app, &state, &mut devices);
    publish_evdev_presence(&app, &state, &devices);

    let mut delayed_rescan_at: Option<Instant> = None;
    let mut ps_held_since: Option<Instant> = None;
    let mut ps_opened_from_hidden = false;
    let mut hold_dispatched = false;

    loop {
        let now = Instant::now();
        if delayed_rescan_at.is_some_and(|at| now >= at) {
            delayed_rescan_at = None;
            scan_gamepad_evdevs(&app, &state, &mut devices);
        }

        if let Some(since) = ps_held_since {
            let elapsed = now.saturating_duration_since(since);
            if ps_opened_from_hidden && !hold_dispatched && elapsed >= Duration::from_millis(550) {
                hold_dispatched = true;
                crate::go_home_from_controller(&app);
            }
            if elapsed >= Duration::from_millis(2500) {
                ps_held_since = None;
                ps_opened_from_hidden = false;
            }
        }

        let timeout_ms: i32 = if let Some(since) = ps_held_since {
            let target = if ps_opened_from_hidden && !hold_dispatched {
                Duration::from_millis(550)
            } else {
                Duration::from_millis(2500)
            };
            target
                .saturating_sub(now.saturating_duration_since(since))
                .as_millis()
                .clamp(1, 600) as i32
        } else if let Some(at) = delayed_rescan_at {
            at.saturating_duration_since(now).as_millis().clamp(1, 200) as i32
        } else {
            -1
        };

        let mut fds = Vec::with_capacity(1 + devices.len());
        let inotify_idx = inotify.as_ref().map(|inf| {
            let idx = fds.len();
            fds.push(PollFd {
                fd: inf.as_raw_fd(),
                events: POLLIN,
                revents: 0,
            });
            idx
        });

        let dev_start = fds.len();
        let paths: Vec<PathBuf> = devices.keys().cloned().collect();
        for path in &paths {
            if let Some(pad) = devices.get(path) {
                fds.push(PollFd {
                    fd: pad.file.as_raw_fd(),
                    events: POLLIN,
                    revents: 0,
                });
            }
        }

        if fds.is_empty() {
            std::thread::sleep(Duration::from_secs(2));
            scan_gamepad_evdevs(&app, &state, &mut devices);
            continue;
        }

        let rc = unsafe { poll(fds.as_mut_ptr(), fds.len(), timeout_ms) };
        if rc < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == ErrorKind::Interrupted {
                continue;
            }
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        if rc == 0 {
            continue;
        }

        if let Some(idx) = inotify_idx {
            if fds[idx].revents & POLLIN != 0 {
                drain_fd(fds[idx].fd);
                scan_gamepad_evdevs(&app, &state, &mut devices);
                delayed_rescan_at = Some(Instant::now() + Duration::from_millis(140));
            }
        }

        let mut dead_paths = Vec::new();
        let ev_size = std::mem::size_of::<LinuxInputEvent>();
        for (offset, path) in paths.iter().enumerate() {
            let pfd = fds[dev_start + offset];
            if pfd.revents & (POLLERR | POLLHUP | POLLNVAL) != 0 {
                dead_paths.push(path.clone());
                continue;
            }
            if pfd.revents & POLLIN == 0 {
                continue;
            }
            let mut events_buf: [LinuxInputEvent; 16] = unsafe { std::mem::zeroed() };
            loop {
                let bytes = unsafe {
                    read(
                        pfd.fd,
                        events_buf.as_mut_ptr().cast(),
                        events_buf.len() * ev_size,
                    )
                };
                if bytes < 0 {
                    let err = std::io::Error::last_os_error();
                    if err.kind() != ErrorKind::WouldBlock && err.kind() != ErrorKind::Interrupted {
                        dead_paths.push(path.clone());
                    }
                    break;
                }
                let count = (bytes as usize) / ev_size;
                if count == 0 {
                    break;
                }
                for ev in &events_buf[..count] {
                    if ev.type_ == EV_KEY && ev.code == BTN_MODE {
                        if ev.value == 1 && ps_held_since.is_none() {
                            ps_held_since = Some(Instant::now());
                            hold_dispatched = false;
                            publish_evdev_presence(&app, &state, &devices);
                            if !state.shell_has_focus() {
                                ps_opened_from_hidden = true;
                                crate::wake_from_controller(&app);
                            } else {
                                ps_opened_from_hidden = false;
                                crate::emit(
                                    &app,
                                    "input:button",
                                    InputEvent {
                                        button: "ps",
                                        pressed: true,
                                    },
                                );
                            }
                        } else if ev.value == 0 && ps_held_since.is_some() {
                            let was_hidden = ps_opened_from_hidden;
                            ps_held_since = None;
                            ps_opened_from_hidden = false;
                            if !was_hidden && state.shell_has_focus() {
                                crate::emit(
                                    &app,
                                    "input:button",
                                    InputEvent {
                                        button: "ps",
                                        pressed: false,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
        if !dead_paths.is_empty() {
            for dead in dead_paths {
                devices.remove(&dead);
            }
            publish_evdev_presence(&app, &state, &devices);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_bit(bits: &mut [u8], bit: usize) {
        bits[bit / 8] |= 1 << (bit % 8);
    }

    #[test]
    fn matches_gamepads_and_ignores_virtual_keyboards() {
        let mut ds_caps = [0u8; KEY_CAP_BYTES];
        set_bit(&mut ds_caps, BTN_SOUTH);
        set_bit(&mut ds_caps, BTN_MODE as usize);
        assert!(is_gamepad_caps(&ds_caps));

        // ydotoold / virtual keyboard exposes all keys including KEY_Q and KEY_SPACE
        let ydotool_caps = [0xffu8; KEY_CAP_BYTES];
        assert!(!is_gamepad_caps(&ydotool_caps));

        // Touchpad / motion sensor node without BTN_MODE
        let mut touchpad_caps = [0u8; KEY_CAP_BYTES];
        set_bit(&mut touchpad_caps, 0x110); // BTN_LEFT
        assert!(!is_gamepad_caps(&touchpad_caps));
    }

    #[test]
    fn families_from_sdl_type_then_maker() {
        use sdl2::sys::SDL_GameControllerType::*;
        let kind = |k: sdl2::sys::SDL_GameControllerType| Some(k as u32);
        assert_eq!(
            family(kind(SDL_CONTROLLER_TYPE_PS5), None),
            ControllerFamily::Playstation
        );
        assert_eq!(
            family(kind(SDL_CONTROLLER_TYPE_XBOXONE), Some(0x045e)),
            ControllerFamily::Xbox
        );
        // A third-party pad SDL knows as a Switch Pro Controller.
        assert_eq!(
            family(kind(SDL_CONTROLLER_TYPE_NINTENDO_SWITCH_PRO), Some(0x0f0d)),
            ControllerFamily::Nintendo
        );
        assert_eq!(
            family(kind(SDL_CONTROLLER_TYPE_UNKNOWN), Some(0x054c)),
            ControllerFamily::Playstation
        );
        assert_eq!(family(None, Some(0x28de)), ControllerFamily::Xbox);
        assert_eq!(family(None, Some(0x2dc8)), ControllerFamily::Generic);
        assert_eq!(family(None, None), ControllerFamily::Generic);
    }

    #[test]
    fn axis_movements_become_mapping_inputs() {
        // A stick resting in the middle reports the half it moved into.
        assert_eq!(axis_input(0, 0, 30_000).as_deref(), Some("+a0"));
        assert_eq!(axis_input(1, -200, -31_000).as_deref(), Some("-a1"));
        assert_eq!(axis_input(0, 0, 12_000), None);
        // A trigger resting at one end is the whole axis, inverted if it rests high.
        assert_eq!(axis_input(2, -32_768, 32_767).as_deref(), Some("a2"));
        assert_eq!(axis_input(5, 32_767, -10_000).as_deref(), Some("a5~"));
    }

    fn bind(target: &str, input: &str) -> Binding {
        Binding {
            target: target.into(),
            input: input.into(),
        }
    }

    #[test]
    fn builds_and_checks_mapping_lines() {
        let guid = "03000000d620000011a7000011010000";
        let line = mapping_line(
            guid,
            "Cheap, Pad\n",
            &[
                bind("a", "b1"),
                bind("b", "b2"),
                bind("dpup", "h0.1"),
                bind("lefttrigger", "a2"),
                bind("leftx", "a0~"),
                bind("righttrigger", "+a5"),
            ],
        )
        .unwrap();
        assert_eq!(
            line,
            "03000000d620000011a7000011010000,Cheap Pad,a:b1,b:b2,dpup:h0.1,lefttrigger:a2,leftx:a0~,righttrigger:+a5,platform:Linux,"
        );
        // Bad GUID, unknown target, bad input, a target twice, no confirm/back buttons.
        assert!(mapping_line("xyz", "Pad", &[bind("a", "b0"), bind("b", "b1")]).is_err());
        assert!(mapping_line(
            guid,
            "Pad",
            &[bind("a", "b0"), bind("b", "b1"), bind("misc9", "b2")]
        )
        .is_err());
        assert!(mapping_line(guid, "Pad", &[bind("a", "b0"), bind("b", "b1,x:b9")]).is_err());
        assert!(mapping_line(
            guid,
            "Pad",
            &[bind("a", "b0"), bind("b", "b1"), bind("a", "b2")]
        )
        .is_err());
        assert!(mapping_line(guid, "Pad", &[bind("a", "b0"), bind("x", "h0.3")]).is_err());
    }
}
