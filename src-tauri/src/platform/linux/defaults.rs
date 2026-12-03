//! Default apps (browser, files, video, ...): read through GIO, set with `xdg-mime`, which
//! writes the user's mimeapps.list as any desktop's settings would.

use crate::{
    model::{DeckError, Result},
    system,
};
use serde::{Deserialize, Serialize};

/// Each role, the MIME types it covers, and the type whose default represents it.
pub const ROLES: &[(&str, &str, &[&str])] = &[
    (
        "browser",
        "Web Browser",
        &[
            "x-scheme-handler/https",
            "x-scheme-handler/http",
            "text/html",
        ],
    ),
    ("files", "Files", &["inode/directory"]),
    (
        "video",
        "Videos",
        &["video/mp4", "video/x-matroska", "video/webm"],
    ),
    ("music", "Music", &["audio/mpeg", "audio/flac", "audio/ogg"]),
    (
        "images",
        "Images",
        &["image/png", "image/jpeg", "image/webp"],
    ),
    ("text", "Text Editor", &["text/plain"]),
    ("mail", "Email", &["x-scheme-handler/mailto"]),
];

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppChoice {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: &'static str,
    pub title: &'static str,
    pub current: Option<String>,
    pub options: Vec<AppChoice>,
}

#[derive(Deserialize)]
struct Listed {
    current: Option<String>,
    options: Vec<AppChoice>,
}

const GIO_DEFAULTS: &str = r#"
import json, sys
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio
out = []
for mime in sys.argv[1:]:
    current = Gio.AppInfo.get_default_for_type(mime, False)
    options = [{"id": a.get_id(), "name": a.get_display_name()} for a in Gio.AppInfo.get_all_for_type(mime) if a.should_show() and a.get_id()]
    out.append({"current": current.get_id() if current else None, "options": options})
print(json.dumps(out))
"#;

pub async fn roles() -> Result<Vec<Role>> {
    // Isolated: no script directory, working directory or user site on the import path.
    let mut args = vec!["-I", "-c", GIO_DEFAULTS];
    args.extend(ROLES.iter().map(|(_, _, types)| types[0]));
    let out = system::output("/usr/bin/python3", &args).await?;
    let listed: Vec<Listed> = serde_json::from_slice(&out.stdout)?;
    Ok(ROLES
        .iter()
        .zip(listed)
        .map(|((id, title, _), listed)| Role {
            id,
            title,
            current: listed.current,
            options: listed.options,
        })
        .collect())
}

pub async fn set(role: &str, app: &str) -> Result<()> {
    let (_, _, types) = ROLES
        .iter()
        .find(|(id, _, _)| *id == role)
        .ok_or_else(|| DeckError::new("defaults", "Unknown kind of app."))?;
    let offered = roles()
        .await?
        .into_iter()
        .find(|entry| entry.id == role)
        .is_some_and(|entry| entry.options.iter().any(|option| option.id == app));
    if !offered {
        return Err(DeckError::new(
            "defaults",
            "That app can't open these files.",
        ));
    }
    let mut args = vec!["default", app];
    args.extend(types.iter().copied());
    system::output("xdg-mime", &args).await.map(|_| ())
}
