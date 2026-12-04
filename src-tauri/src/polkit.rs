//! Console+'s polkit agent: shows polkit's password prompts in the console UI.
//!
//! It registers only in the Console+ session, where nothing else would answer. An ordinary
//! desktop keeps its own agent.

use crate::{
    model::{DeckError, Result},
    platform::{
        polkit::{self, Helper, HelperLine, Request, Subject},
        windows,
    },
    AppState,
};
use serde::Serialize;
use std::{collections::HashMap, sync::Mutex};
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

enum Command {
    Respond(String),
    Cancel,
}

/// The requests waiting on the user, by cookie, and the bus connection the agent is served
/// on (dropping it would unregister the agent).
#[derive(Default)]
pub struct Agents {
    pending: Mutex<HashMap<String, mpsc::UnboundedSender<Command>>>,
    connection: Mutex<Option<zbus::Connection>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Prompt {
    cookie: String,
    text: String,
    echo: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    cookie: String,
    text: String,
    error: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Done {
    cookie: String,
    success: bool,
}

pub fn start(app: &AppHandle) {
    app.manage(Agents::default());
    if !crate::is_console_session() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(session) = polkit::current_session().await else {
            eprintln!("Console+: no login session found; polkit prompts will not appear here");
            return;
        };
        let on_request = app.clone();
        let authenticate: polkit::Authenticate = std::sync::Arc::new(move |request| {
            let app = on_request.clone();
            Box::pin(async move { authenticate(app, request).await })
        });
        let on_cancel = app.clone();
        let cancel: polkit::Cancel = std::sync::Arc::new(move |cookie| {
            send(&on_cancel, &cookie, Command::Cancel);
        });
        match polkit::register(&Subject::Session(session), authenticate, cancel).await {
            Ok(connection) => {
                *app.state::<Agents>().connection.lock().unwrap() = Some(connection);
            }
            Err(error) => eprintln!("Console+: {error}"),
        }
    });
}

fn send(app: &AppHandle, cookie: &str, command: Command) -> bool {
    app.state::<Agents>()
        .pending
        .lock()
        .unwrap()
        .get(cookie)
        .is_some_and(|sender| sender.send(command).is_ok())
}

/// Puts the console UI in front so the prompt can be seen: above a boxed app, over a game,
/// or back from hiding.
async fn bring_forward(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.shell_has_focus() {
        return;
    }
    if state.boxes.is_showing() {
        let _ = windows::raise_shell().await;
        return;
    }
    crate::wake_from_controller(app);
}

/// Runs one request until it succeeds or the user (or polkit) gives up.
async fn authenticate(app: AppHandle, request: Request) -> bool {
    let cookie = request.cookie.clone();
    let (sender, mut commands) = mpsc::unbounded_channel();
    app.state::<Agents>()
        .pending
        .lock()
        .unwrap()
        .insert(cookie.clone(), sender);
    crate::emit(&app, "polkit:request", request.clone());
    bring_forward(&app).await;

    let message = |text: &str, error: bool| Message {
        cookie: cookie.clone(),
        text: text.to_string(),
        error,
    };
    let mut success = false;
    'attempts: loop {
        let mut helper = match Helper::start(&request.user, &cookie).await {
            Ok(helper) => helper,
            Err(error) => {
                crate::emit(&app, "polkit:message", message(&error.message, true));
                break;
            }
        };
        let mut answered = false;
        loop {
            tokio::select! {
                line = helper.next() => match line {
                    HelperLine::Prompt { text, echo } => {
                        crate::emit(&app, "polkit:prompt", Prompt { cookie: cookie.clone(), text, echo });
                    }
                    HelperLine::Error(text) => crate::emit(&app, "polkit:message", message(&text, true)),
                    HelperLine::Info(text) => crate::emit(&app, "polkit:message", message(&text, false)),
                    HelperLine::Success => {
                        success = true;
                        break 'attempts;
                    }
                    HelperLine::Failure => {
                        // A failure before any answer means it can't work (no PAM prompt, a
                        // locked account); asking again would only loop.
                        if !answered {
                            crate::emit(&app, "polkit:message", message("Authentication isn't possible right now.", true));
                            break 'attempts;
                        }
                        crate::emit(&app, "polkit:message", message("That didn't work. Try again.", true));
                        continue 'attempts;
                    }
                },
                command = commands.recv() => match command {
                    Some(Command::Respond(answer)) => {
                        answered = true;
                        if let Err(error) = helper.respond(&answer).await {
                            crate::emit(&app, "polkit:message", message(&error.message, true));
                        }
                    }
                    Some(Command::Cancel) | None => break 'attempts,
                },
            }
        }
    }
    app.state::<Agents>()
        .pending
        .lock()
        .unwrap()
        .remove(&cookie);
    crate::emit(&app, "polkit:done", Done { cookie, success });
    success
}

#[tauri::command]
pub fn polkit_respond(app: AppHandle, cookie: String, response: String) -> Result<()> {
    if send(&app, &cookie, Command::Respond(response)) {
        Ok(())
    } else {
        Err(DeckError::new("polkit", "That request has already ended."))
    }
}

#[tauri::command]
pub fn polkit_cancel(app: AppHandle, cookie: String) {
    send(&app, &cookie, Command::Cancel);
}
