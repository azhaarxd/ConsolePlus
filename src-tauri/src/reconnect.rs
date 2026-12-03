use crate::{emit, AppState};
use serde::Serialize;
use std::process::Stdio;
use tauri::{AppHandle, Manager};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Hidden,
    Launcher,
    Game,
    Overlay,
    Keyboard,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Link {
    #[default]
    Idle,
    Searching,
    Connecting,
    Connected,
    Keyboard,
    Unpaired,
    Unavailable,
}

fn publish(app: &AppHandle, state: &AppState, next: Link) {
    if state.link.send_if_modified(|link| {
        let changed = *link != next;
        *link = next;
        changed
    }) {
        emit(app, "controller:link", next);
    }
}

pub async fn watch(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut modes = state.reconnect_mode.subscribe();
    let mut pads = state.controller.subscribe();
    loop {
        let mode = *modes.borrow_and_update();
        match mode {
            Mode::Hidden | Mode::Keyboard => {
                publish(
                    &app,
                    &state,
                    if mode == Mode::Keyboard {
                        Link::Keyboard
                    } else {
                        Link::Idle
                    },
                );
            }
            _ => {
                publish(&app, &state, Link::Searching);
                let child = Command::new("/usr/bin/python3")
                    .args([
                        "-c",
                        include_str!("../../integration/controller/reconnect.py"),
                        "--supervised",
                    ])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .spawn();
                if let Ok(mut child) = child {
                    let gate = child.stdin.take();
                    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
                    let changed = loop {
                        tokio::select! {
                            biased;
                            _ = modes.changed() => break true,
                            line = lines.next_line() => {
                                let Ok(Some(line)) = line else { break false };
                                let link = match line.as_str() {
                                    "connected" => Link::Connected,
                                    "connecting" => Link::Connecting,
                                    "searching" => Link::Searching,
                                    "unpaired" => Link::Unpaired,
                                    "unavailable" => Link::Unavailable,
                                    _ => continue,
                                };
                                publish(&app, &state, link);
                            }
                        }
                    };
                    // EOF cancels the helper and reaps it before another one can start.
                    drop(gate);
                    let exit = child.wait().await;
                    if changed {
                        continue;
                    }
                    if !exit.is_ok_and(|s| s.success()) && *state.link.borrow() != Link::Unpaired {
                        publish(&app, &state, Link::Unavailable);
                    }
                } else {
                    publish(&app, &state, Link::Unavailable);
                }
                if mode == Mode::Launcher && *state.link.borrow() == Link::Connected {
                    // SDL releases the device during gameplay. Only listen for removal on Home.
                    let mut seen = pads
                        .borrow_and_update()
                        .as_ref()
                        .is_some_and(|c| c.connected);
                    loop {
                        tokio::select! {
                            _ = modes.changed() => break,
                            _ = pads.changed() => {
                                let connected = pads.borrow_and_update().as_ref().is_some_and(|c| c.connected);
                                if seen && !connected { break; }
                                seen |= connected;
                            }
                        }
                    }
                    continue;
                }
            }
        }
        if modes.changed().await.is_err() {
            break;
        }
    }
}
