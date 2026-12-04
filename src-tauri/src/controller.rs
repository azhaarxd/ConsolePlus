use crate::{
    model::{Controller, InputEvent},
    reconnect::Link,
    AppState,
};
use sdl2::{
    controller::{Axis, Button, GameController},
    event::Event,
};
use std::{
    collections::{HashMap, HashSet},
    ffi::{c_char, c_ulong, c_void},
    fs::{File, OpenOptions},
    io::ErrorKind,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::fs::OpenOptionsExt,
    },
    path::PathBuf,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

pub fn run(app: AppHandle) {
    let ps_app = app.clone();
    let _ = std::thread::Builder::new()
        .name("consoleplus-ps-btn".into())
        .spawn(move || run_ps_button_monitor(ps_app));

    if let Err(error) = input_loop(&app) {
        eprintln!("Console+: SDL controller support: {error}");
    }
}

fn input_loop(app: &AppHandle) -> Result<(), String> {
    sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    // SDL otherwise turns SIGINT and SIGTERM into a quit event that nothing here acts on,
    // so `pkill consoleplus` and logging out could not stop Console+.
    sdl2::hint::set("SDL_NO_SIGNAL_HANDLERS", "1");
    let context = sdl2::init()?;
    let subsystem = context.game_controller()?;
    let mut events = context.event_pump()?;
    let state = app.state::<AppState>();
    let mut playing = state.playing.subscribe();
    let mut controllers = HashMap::<u32, GameController>::new();
    let mut buttons = HashSet::<(u32, &'static str)>::new();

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
            }
        }

        let mut next_battery = std::time::Instant::now();
        while !*playing.borrow() {
            let ui_active = state.is_ui_active();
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
                        controllers.insert(controller.instance_id(), controller);
                        if state.is_ui_active() {
                            update_status(&state, &controllers);
                        }
                    }
                }
                Event::ControllerDeviceRemoved { which, .. } => {
                    controllers.remove(&which);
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
        .min_by_key(|controller| (!is_dualshock4(controller), controller.instance_id()))
        .map(|controller| Controller {
            connected: true,
            name: controller.name(),
            battery: if is_dualshock4(controller) {
                dualshock_capacity()
            } else {
                None
            }
            .or_else(|| sdl_battery(controller)),
        })
        .or_else(|| {
            Some(Controller {
                connected: false,
                battery: None,
                name: "Controller".into(),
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

fn is_dualshock4(controller: &GameController) -> bool {
    controller.vendor_id() == Some(0x054c)
        && matches!(controller.product_id(), Some(0x05c4 | 0x09cc | 0x0ba0))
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
// Passive Read-Only Linux evdev PS Button Monitor (Active Only During Gameplay)
// Never touches /dev/hidraw* or grabs devices; uses EVIOCSMASK so the kernel
// wakes this thread exclusively on BTN_MODE (PS/Guide button) edges.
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
}

fn has_bit(bits: &[u8], bit: usize) -> bool {
    bits.get(bit / 8)
        .is_some_and(|byte| (byte >> (bit % 8)) & 1 != 0)
}

fn is_ps_gamepad_caps(caps: &[u8]) -> bool {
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

fn open_ps_evdev(path: &PathBuf) -> Option<EvdevPad> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK | O_CLOEXEC)
        .open(path)
        .ok()?;
    let fd = file.as_raw_fd();
    let mut caps = [0u8; KEY_CAP_BYTES];
    let rc = unsafe { ioctl(fd, EVIOCGBIT_KEY, caps.as_mut_ptr().cast()) };
    if rc < 0 || !is_ps_gamepad_caps(&caps) {
        return None;
    }
    let name = read_evdev_name(fd);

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

    Some(EvdevPad { file, name })
}

fn publish_evdev_presence(app: &AppHandle, state: &AppState, devices: &HashMap<PathBuf, EvdevPad>) {
    if let Some(pad) = devices.values().next() {
        let battery = dualshock_capacity();
        let next = Some(Controller {
            connected: true,
            name: pad.name.clone(),
            battery,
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
            });
            true
        });
        if changed {
            state.refresh_status.notify_one();
        }
        crate::sync_controller_presence(state, false);
    }
}

fn scan_ps_evdevs(app: &AppHandle, state: &AppState, devices: &mut HashMap<PathBuf, EvdevPad>) {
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
        if let Some(pad) = open_ps_evdev(&path) {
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

/// Always-on passive read-only evdev monitor for BTN_MODE (PS button) and controller hotplug.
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
    scan_ps_evdevs(&app, &state, &mut devices);
    publish_evdev_presence(&app, &state, &devices);

    let mut delayed_rescan_at: Option<Instant> = None;
    let mut ps_held_since: Option<Instant> = None;
    let mut ps_opened_from_hidden = false;
    let mut hold_dispatched = false;

    loop {
        let now = Instant::now();
        if delayed_rescan_at.is_some_and(|at| now >= at) {
            delayed_rescan_at = None;
            scan_ps_evdevs(&app, &state, &mut devices);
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
            scan_ps_evdevs(&app, &state, &mut devices);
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
                scan_ps_evdevs(&app, &state, &mut devices);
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
    fn matches_playstation_gamepad_and_ignores_virtual_keyboards() {
        let mut ds_caps = [0u8; KEY_CAP_BYTES];
        set_bit(&mut ds_caps, BTN_SOUTH);
        set_bit(&mut ds_caps, BTN_MODE as usize);
        assert!(is_ps_gamepad_caps(&ds_caps));

        // ydotoold / virtual keyboard exposes all keys including KEY_Q and KEY_SPACE
        let ydotool_caps = [0xffu8; KEY_CAP_BYTES];
        assert!(!is_ps_gamepad_caps(&ydotool_caps));

        // Touchpad / motion sensor node without BTN_MODE
        let mut touchpad_caps = [0u8; KEY_CAP_BYTES];
        set_bit(&mut touchpad_caps, 0x110); // BTN_LEFT
        assert!(!is_ps_gamepad_caps(&touchpad_caps));
    }
}
