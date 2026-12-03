use serde::Serialize;
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State};
use zbus::zvariant::OwnedValue;

#[derive(Clone, Serialize)]
pub struct Notification {
    id: u32,
    app: String,
    title: String,
    body: String,
    #[serde(skip)]
    sender: String,
}

#[derive(Default)]
struct Inbox {
    next_id: u32,
    items: VecDeque<Notification>,
}

#[derive(Clone, Default)]
pub struct NotificationState(Arc<Mutex<Inbox>>);

struct Service {
    app: AppHandle,
    state: NotificationState,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Service {
    fn get_capabilities(&self) -> Vec<&'static str> {
        vec!["body"]
    }

    #[zbus(out_args("name", "vendor", "version", "spec_version"))]
    fn get_server_information(&self) -> (&'static str, &'static str, &'static str, &'static str) {
        ("Console+", "Console+", env!("CARGO_PKG_VERSION"), "1.2")
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        _app_icon: &str,
        summary: &str,
        body: &str,
        _actions: Vec<String>,
        _hints: HashMap<String, OwnedValue>,
        _expire_timeout: i32,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> u32 {
        let sender = header.sender().map(ToString::to_string).unwrap_or_default();
        let mut inbox = self.state.0.lock().unwrap();
        let id = if inbox
            .items
            .iter()
            .any(|item| item.id == replaces_id && item.sender == sender)
        {
            inbox.items.retain(|item| item.id != replaces_id);
            replaces_id
        } else {
            inbox.next_id = inbox.next_id.wrapping_add(1).max(1);
            inbox.next_id
        };
        let item = Notification {
            id,
            sender,
            app: app_name.chars().take(128).collect(),
            title: summary.chars().take(256).collect(),
            body: body.chars().take(2048).collect(),
        };
        inbox.items.push_front(item.clone());
        inbox.items.truncate(40);
        drop(inbox);
        crate::emit(&self.app, "desktop:notification", item);
        id
    }

    async fn close_notification(
        &self,
        id: u32,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(signal_emitter)] signal: zbus::object_server::SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        let sender = header.sender().map(ToString::to_string).unwrap_or_default();
        let removed = {
            let mut inbox = self.state.0.lock().unwrap();
            let old = inbox.items.len();
            inbox
                .items
                .retain(|item| item.id != id || item.sender != sender);
            old != inbox.items.len()
        };
        if !removed {
            return Err(zbus::fdo::Error::Failed(
                "Notification does not exist.".into(),
            ));
        }
        crate::emit(&self.app, "desktop:notification-closed", id);
        Self::notification_closed(&signal, id, 3).await?;
        Ok(())
    }

    #[zbus(signal)]
    async fn notification_closed(
        signal: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;
}

#[tauri::command]
pub fn desktop_notifications(state: State<'_, crate::AppState>) -> Vec<Notification> {
    state
        .notifications
        .0
        .lock()
        .unwrap()
        .items
        .iter()
        .cloned()
        .collect()
}

pub async fn serve(app: AppHandle) -> zbus::Result<zbus::Connection> {
    let state = app.state::<crate::AppState>().notifications.clone();
    zbus::connection::Builder::session()?
        .name("org.freedesktop.Notifications")?
        .serve_at("/org/freedesktop/Notifications", Service { app, state })?
        .build()
        .await
}
