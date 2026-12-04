//! Themes and plugins (docs/THEMES.md, docs/PLUGINS.md).
//!
//! - **Where.** Each is a folder, `~/.local/share/consoleplus/themes/<id>` or `plugins/<id>`,
//!   with a `theme.json` or `plugin.json` that says `"consoleplusApi": 1`.
//! - **What a theme can do.** Set the design tokens (colours, radii, fonts), add fonts, sounds,
//!   wallpapers, the startup background's colours and a stylesheet, and replace the Home, Media
//!   or Apps screen with a page of its own. Its stylesheet can only load the theme's own files.
//! - **What a plugin can do.** Show widgets on Home, in the Control Center and on the Media tab.
//! - **Sandbox.** Screens and widgets are pages served from `consoleplus-theme://` and shown in
//!   sandboxed frames (scripts only: no same-origin, forms, pop-ups or top navigation), with a
//!   strict CSP: no network for themes, and only the HTTPS hosts a plugin declared. They talk to
//!   Console+ through a small message bridge (`src/lib/themeBridge.ts`), never through IPC.
//! - **Installing.** From a zip file or a catalog: sizes are capped, a catalog download must match
//!   its SHA-256, every path is checked (no `..`, absolute paths, hidden files or links), only
//!   known file types are unpacked, and the manifest must be valid and match what was asked for.

use crate::{
    model::{DeckError, Result},
    AppState,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};
use tauri::{http, State};

/// The bridge and manifest version this build supports.
pub const API: u32 = 1;
pub const SCHEME: &str = "consoleplus-theme";
/// The scheme as CSP sources: Linux and macOS, then Windows.
const SCHEME_SOURCES: &str = "consoleplus-theme: http://consoleplus-theme.localhost";
const ASSET_SOURCES: &str = "asset: http://asset.localhost";
pub const DEFAULT_CATALOG: &str =
    "https://raw.githubusercontent.com/azhaarxd/ConsolePlus/main/marketplace/index.json";

const MAX_ARCHIVE: u64 = 20 << 20;
const MAX_UNPACKED: u64 = 64 << 20;
const MAX_FILE: u64 = 16 << 20;
const MAX_FILES: usize = 400;
const MAX_CSS: usize = 256 << 10;
const MAX_CATALOG: u64 = 2 << 20;
const MAX_HOSTS: usize = 8;

/// File types a package may contain, and how they're served.
const FILE_TYPES: &[(&str, &str)] = &[
    ("json", "application/json"),
    ("html", "text/html; charset=utf-8"),
    ("js", "text/javascript"),
    ("mjs", "text/javascript"),
    ("css", "text/css"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("gif", "image/gif"),
    ("svg", "image/svg+xml"),
    ("woff", "font/woff"),
    ("woff2", "font/woff2"),
    ("ttf", "font/ttf"),
    ("otf", "font/otf"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("mp3", "audio/mpeg"),
    ("webm", "video/webm"),
    ("mp4", "video/mp4"),
    ("txt", "text/plain; charset=utf-8"),
    ("md", "text/plain; charset=utf-8"),
];
const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "svg"];
const FONTS: &[&str] = &["woff", "woff2", "ttf", "otf"];
const SOUNDS: &[&str] = &["wav", "ogg", "mp3"];
const VIDEOS: &[&str] = &["webm", "mp4"];

/// Design tokens a theme may set (app.css `:root`).
pub const TOKENS: &[&str] = &[
    "--accent",
    "--accent-rgb",
    "--bg-card",
    "--bg-card-hover",
    "--bg-deep",
    "--bg-elevated",
    "--bg-pill-focus",
    "--bg-pill-rest",
    "--bg-sheet",
    "--bg-smoke",
    "--border-bright",
    "--border-subtle",
    "--fg",
    "--fg-rgb",
    "--focus-ring-color",
    "--focus-ring-width",
    "--font-ui",
    "--ps-amber",
    "--ps-blue",
    "--ps-blue-deep",
    "--ps-cyan",
    "--ps-danger",
    "--ps-online",
    "--ps-void",
    "--radius-lg",
    "--radius-md",
    "--radius-pill",
    "--radius-sm",
    "--shade-rgb",
    "--system-wall",
    "--text-muted",
    "--text-primary",
    "--text-secondary",
];
/// Sounds a theme may replace (sound.ts), plus the Home music.
pub const SOUND_KEYS: &[&str] = &[
    "nav", "select", "back", "tab", "ccOpen", "ccClose", "notify", "launch", "boot", "ambient",
];
pub const SCREENS: &[&str] = &["home", "media", "apps"];
pub const SLOTS: &[&str] = &["home", "control-center", "media"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Theme,
    Plugin,
}

impl Kind {
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Theme => "themes",
            Kind::Plugin => "plugins",
        }
    }
    fn manifest(self) -> &'static str {
        match self {
            Kind::Theme => "theme.json",
            Kind::Plugin => "plugin.json",
        }
    }
    fn from_folder(folder: &str) -> Option<Self> {
        match folder {
            "themes" => Some(Kind::Theme),
            "plugins" => Some(Kind::Plugin),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Font {
    pub family: String,
    pub src: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
}

/// The startup background's colours (the wave, its highlight and the radial base).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Backdrop {
    pub ribbons: [String; 2],
    pub highlight: String,
    pub base: [String; 4],
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThemeManifest {
    pub consoleplus_api: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tokens: BTreeMap<String, String>,
    #[serde(default)]
    pub fonts: Vec<Font>,
    #[serde(default)]
    pub sounds: BTreeMap<String, String>,
    #[serde(default)]
    pub wallpapers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<Backdrop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
    #[serde(default)]
    pub screens: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Widget {
    pub slot: String,
    pub entry: String,
    pub title: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    /// HTTPS hosts the plugin's pages may connect to and load images from.
    #[serde(default)]
    pub network: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub consoleplus_api: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub widgets: Vec<Widget>,
    #[serde(default)]
    pub permissions: Permissions,
}

fn invalid(message: impl Into<String>) -> DeckError {
    DeckError::new("package", message)
}

pub fn valid_id(id: &str) -> bool {
    (2..=48).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `major.minor.patch`, as numbers to compare.
pub fn version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.split('.').map(|part| {
        (!part.is_empty() && part.len() <= 6 && part.chars().all(|c| c.is_ascii_digit()))
            .then(|| part.parse::<u32>().ok())
            .flatten()
    });
    let parsed = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(parsed)
}

fn short_text(field: &str, text: &str, limit: usize, required: bool) -> Result<()> {
    if required && text.trim().is_empty() {
        return Err(invalid(format!("The manifest has no {field}.")));
    }
    if text.chars().count() > limit || text.chars().any(char::is_control) {
        return Err(invalid(format!(
            "The manifest's {field} is too long or has control characters."
        )));
    }
    Ok(())
}

fn extension(path: &str) -> String {
    path.rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

/// A path inside a package: relative, `/`-separated, no `.`/`..` or hidden parts, plain
/// characters only, and (for files) a known type.
pub fn safe_relative(path: &str, file: bool) -> bool {
    !path.is_empty()
        && path.len() <= 200
        && !path.starts_with('/')
        && path.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        })
        && (!file || FILE_TYPES.iter().any(|(ext, _)| *ext == extension(path)))
}

fn check_file(folder: &Path, field: &str, path: &str, types: &[&str]) -> Result<()> {
    if !safe_relative(path, true) || !types.contains(&extension(path).as_str()) {
        return Err(invalid(format!(
            "The {field} path \"{path}\" isn't allowed."
        )));
    }
    if !folder.join(path).is_file() {
        return Err(invalid(format!("The {field} file \"{path}\" is missing.")));
    }
    Ok(())
}

fn hex_colour(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// A token's value: colours, numbers, lengths, `rgb()`/`hsl()` and font lists. Nothing that can
/// load anything (`url(`), and none of the characters that end a declaration.
pub fn safe_token_value(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    !value.trim().is_empty()
        && value.len() <= 120
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    ' ' | '#' | '.' | ',' | '%' | '(' | ')' | '-' | '+' | '/' | '"'
                )
        })
        && !lower.contains("url")
        && !lower.contains("image")
        && !lower.contains("expression")
}

/// A host a plugin may reach: a lowercase DNS name with a dot, not an address or `localhost`.
pub fn valid_host(host: &str) -> bool {
    host.len() <= 100
        && host.contains('.')
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
        && host
            .rsplit('.')
            .next()
            .is_some_and(|tld| tld.chars().all(|c| c.is_ascii_lowercase()))
        && !host.ends_with(".local")
        && !host.ends_with(".localhost")
}

fn common(
    api: u32,
    id: &str,
    name: &str,
    version_text: &str,
    author: &str,
    description: &str,
) -> Result<()> {
    if api != API {
        return Err(invalid(format!(
            "It's made for Console+ API {api}; this version supports API {API}."
        )));
    }
    if !valid_id(id) {
        return Err(invalid(format!(
            "\"{id}\" isn't a valid ID (2 to 48 lowercase letters, digits and dashes)."
        )));
    }
    if version(version_text).is_none() {
        return Err(invalid(format!(
            "\"{version_text}\" isn't a version like 1.0.0."
        )));
    }
    short_text("name", name, 40, true)?;
    short_text("author", author, 60, false)?;
    short_text("description", description, 300, false)
}

impl ThemeManifest {
    /// Checks the manifest, and that every file it names is in `folder`.
    pub fn validate(&self, folder: &Path) -> Result<()> {
        common(
            self.consoleplus_api,
            &self.id,
            &self.name,
            &self.version,
            &self.author,
            &self.description,
        )?;
        for (token, value) in &self.tokens {
            if !TOKENS.contains(&token.as_str()) {
                return Err(invalid(format!(
                    "\"{token}\" isn't a token themes can set."
                )));
            }
            if !safe_token_value(value) {
                return Err(invalid(format!("The value of {token} isn't allowed.")));
            }
        }
        if self.fonts.len() > 8 {
            return Err(invalid("A theme can add at most 8 fonts."));
        }
        for font in &self.fonts {
            if font.family.is_empty()
                || font.family.len() > 40
                || !font
                    .family
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            {
                return Err(invalid(format!(
                    "The font family \"{}\" isn't allowed.",
                    font.family
                )));
            }
            if font.weight.as_deref().is_some_and(|weight| {
                !matches!(weight, "normal" | "bold")
                    && !weight
                        .split(' ')
                        .all(|part| part.len() == 3 && part.chars().all(|c| c.is_ascii_digit()))
            }) || font
                .style
                .as_deref()
                .is_some_and(|style| !matches!(style, "normal" | "italic"))
            {
                return Err(invalid(format!(
                    "The weight or style of \"{}\" isn't allowed.",
                    font.family
                )));
            }
            check_file(folder, "font", &font.src, FONTS)?;
        }
        for (key, path) in &self.sounds {
            if !SOUND_KEYS.contains(&key.as_str()) {
                return Err(invalid(format!(
                    "\"{key}\" isn't a sound themes can replace."
                )));
            }
            check_file(folder, "sound", path, SOUNDS)?;
        }
        for (key, path) in &self.wallpapers {
            if !SCREENS.contains(&key.as_str()) {
                return Err(invalid(format!(
                    "\"{key}\" isn't a screen with a wallpaper."
                )));
            }
            let types: Vec<&str> = IMAGES.iter().chain(VIDEOS).copied().collect();
            check_file(folder, "wallpaper", path, &types)?;
        }
        if let Some(backdrop) = &self.backdrop {
            let colours = backdrop
                .ribbons
                .iter()
                .chain(&backdrop.base)
                .chain([&backdrop.highlight]);
            if let Some(bad) = colours.into_iter().find(|colour| !hex_colour(colour)) {
                return Err(invalid(format!(
                    "The backdrop colour \"{bad}\" isn't a colour like #1a2b3c."
                )));
            }
        }
        if let Some(css) = &self.css {
            check_file(folder, "stylesheet", css, &["css"])?;
        }
        for (key, path) in &self.screens {
            if !SCREENS.contains(&key.as_str()) {
                return Err(invalid(format!(
                    "\"{key}\" isn't a screen themes can replace."
                )));
            }
            check_file(folder, "screen", path, &["html"])?;
        }
        Ok(())
    }
}

impl PluginManifest {
    pub fn validate(&self, folder: &Path) -> Result<()> {
        common(
            self.consoleplus_api,
            &self.id,
            &self.name,
            &self.version,
            &self.author,
            &self.description,
        )?;
        if self.widgets.is_empty() || self.widgets.len() > 3 {
            return Err(invalid("A plugin has one to three widgets."));
        }
        for widget in &self.widgets {
            if !SLOTS.contains(&widget.slot.as_str()) {
                return Err(invalid(format!(
                    "\"{}\" isn't a place for widgets.",
                    widget.slot
                )));
            }
            short_text("widget title", &widget.title, 30, true)?;
            check_file(folder, "widget", &widget.entry, &["html"])?;
        }
        if self.permissions.network.len() > MAX_HOSTS {
            return Err(invalid(format!(
                "A plugin can name at most {MAX_HOSTS} hosts."
            )));
        }
        if let Some(bad) = self
            .permissions
            .network
            .iter()
            .find(|host| !valid_host(host))
        {
            return Err(invalid(format!(
                "\"{bad}\" isn't a host name a plugin can reach."
            )));
        }
        Ok(())
    }
}

pub fn root(data_home: &Path, kind: Kind) -> PathBuf {
    data_home.join("consoleplus").join(kind.folder())
}

fn read_manifest<T: serde::de::DeserializeOwned>(folder: &Path, kind: Kind) -> Result<T> {
    let path = folder.join(kind.manifest());
    let bytes = std::fs::read(&path)
        .map_err(|_| invalid(format!("There's no {} in it.", kind.manifest())))?;
    if bytes.len() > 256 << 10 {
        return Err(invalid(format!("Its {} is too large.", kind.manifest())));
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| invalid(format!("Its {} can't be read: {error}", kind.manifest())))
}

pub fn load_theme(folder: &Path) -> Result<ThemeManifest> {
    let manifest: ThemeManifest = read_manifest(folder, Kind::Theme)?;
    manifest.validate(folder)?;
    Ok(manifest)
}

pub fn load_plugin(folder: &Path) -> Result<PluginManifest> {
    let manifest: PluginManifest = read_manifest(folder, Kind::Plugin)?;
    manifest.validate(folder)?;
    Ok(manifest)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Broken {
    kind: Kind,
    folder: String,
    error: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Packages {
    themes: Vec<ThemeManifest>,
    plugins: Vec<PluginManifest>,
    /// Folders that aren't valid packages, and why.
    broken: Vec<Broken>,
}

fn folders(root: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                entry.path(),
            )
        })
        .filter(|(name, _)| !name.starts_with('.'))
        .collect();
    found.sort();
    found
}

pub fn list(data_home: &Path) -> Packages {
    let mut packages = Packages::default();
    for (name, folder) in folders(&root(data_home, Kind::Theme)) {
        match load_theme(&folder).and_then(|theme| {
            if theme.id == name {
                Ok(theme)
            } else {
                Err(invalid(format!(
                    "Its ID, {}, doesn't match its folder.",
                    theme.id
                )))
            }
        }) {
            Ok(theme) => packages.themes.push(theme),
            Err(error) => packages.broken.push(Broken {
                kind: Kind::Theme,
                folder: name,
                error: error.message,
            }),
        }
    }
    for (name, folder) in folders(&root(data_home, Kind::Plugin)) {
        match load_plugin(&folder).and_then(|plugin| {
            if plugin.id == name {
                Ok(plugin)
            } else {
                Err(invalid(format!(
                    "Its ID, {}, doesn't match its folder.",
                    plugin.id
                )))
            }
        }) {
            Ok(plugin) => packages.plugins.push(plugin),
            Err(error) => packages.broken.push(Broken {
                kind: Kind::Plugin,
                folder: name,
                error: error.message,
            }),
        }
    }
    packages
}

/// The address of a package file, as the app and the frames load it.
pub fn file_url(kind: Kind, id: &str, path: &str) -> String {
    format!("{SCHEME}://localhost/{}/{id}/{path}", kind.folder())
}

/// The policy for a package's pages: their own files and game art, nothing else, except the
/// HTTPS hosts a plugin declared.
pub fn page_policy(hosts: &[String]) -> String {
    let network: Vec<String> = hosts.iter().map(|host| format!("https://{host}")).collect();
    let connect = if network.is_empty() {
        "'none'".to_owned()
    } else {
        network.join(" ")
    };
    let images = network.join(" ");
    format!(
        "default-src 'none'; script-src {SCHEME_SOURCES}; style-src {SCHEME_SOURCES} 'unsafe-inline'; \
         img-src {SCHEME_SOURCES} {ASSET_SOURCES} data: {images}; font-src {SCHEME_SOURCES}; \
         media-src {SCHEME_SOURCES} {ASSET_SOURCES}; connect-src {connect}; frame-src 'none'; \
         worker-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'"
    )
}

/// Serves `/<themes|plugins>/<id>/<path>` from the package folders.
pub fn respond(data_home: &Path, uri_path: &str) -> http::Response<Vec<u8>> {
    let not_found = || {
        http::Response::builder()
            .status(404)
            .header("Content-Type", "text/plain")
            .body(Vec::new())
            .unwrap_or_default()
    };
    let decoded = percent_encoding::percent_decode_str(uri_path).decode_utf8_lossy();
    let Some((folder, rest)) = decoded.trim_start_matches('/').split_once('/') else {
        return not_found();
    };
    let Some((id, path)) = rest.split_once('/') else {
        return not_found();
    };
    let Some(kind) = Kind::from_folder(folder) else {
        return not_found();
    };
    if !valid_id(id) || !safe_relative(path, true) {
        return not_found();
    }
    let package = root(data_home, kind).join(id);
    // The manifest decides the page policy, so a folder without a valid one serves nothing.
    let hosts = match kind {
        Kind::Theme => load_theme(&package).map(|_| Vec::new()),
        Kind::Plugin => load_plugin(&package).map(|plugin| plugin.permissions.network),
    };
    let Ok(hosts) = hosts else {
        return not_found();
    };
    // Links could point outside the package: the real path must stay inside it.
    let (Ok(real_package), Ok(real_file)) =
        (package.canonicalize(), package.join(path).canonicalize())
    else {
        return not_found();
    };
    if !real_file.starts_with(&real_package) || !real_file.is_file() {
        return not_found();
    }
    let ext = extension(path);
    let Some((_, mime)) = FILE_TYPES.iter().find(|(known, _)| *known == ext) else {
        return not_found();
    };
    let body = match std::fs::metadata(&real_file) {
        Ok(meta) if meta.len() <= MAX_FILE => std::fs::read(&real_file).unwrap_or_default(),
        _ => return not_found(),
    };
    let policy = if ext == "html" || ext == "svg" {
        page_policy(&hosts)
    } else {
        "default-src 'none'".to_owned()
    };
    http::Response::builder()
        .header("Content-Type", *mime)
        .header("Content-Security-Policy", policy)
        .header("X-Content-Type-Options", "nosniff")
        .header("Cache-Control", "no-cache")
        .body(body)
        .unwrap_or_default()
}

fn strip_comments(css: &str) -> std::result::Result<String, String> {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start + 2..].find("*/") else {
            return Err("A comment isn't closed.".into());
        };
        // A space, so a comment can't join two words into a new one.
        out.push(' ');
        rest = &rest[start + 2 + end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Makes a theme's stylesheet safe for the app: no imports, escapes or scripting, and `url()`
/// only for the theme's own images and fonts (rewritten to `base`, which ends in `/`).
pub fn sanitize_css(
    css: &str,
    base: &str,
    exists: impl Fn(&str) -> bool,
) -> std::result::Result<String, String> {
    if css.len() > MAX_CSS {
        return Err("The stylesheet is larger than 256 KB.".into());
    }
    let css = strip_comments(css)?;
    let lower = css.to_ascii_lowercase();
    for banned in [
        "@import",
        "\\",
        "expression(",
        "javascript:",
        "-moz-binding",
        "behavior",
        "image-set(",
        "src(",
        "@namespace",
        "</",
    ] {
        if lower.contains(banned) {
            return Err(format!(
                "The stylesheet uses \"{banned}\", which themes can't."
            ));
        }
    }
    let mut out = String::with_capacity(css.len());
    let mut at = 0;
    while let Some(found) = lower[at..].find("url(") {
        let start = at + found;
        out.push_str(&css[at..start]);
        let inner_start = start + 4;
        let Some(close) = css[inner_start..].find(')') else {
            return Err("A url( isn't closed.".into());
        };
        let raw = css[inner_start..inner_start + close].trim();
        let path = raw
            .strip_prefix('"')
            .and_then(|r| r.strip_suffix('"'))
            .or_else(|| raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')))
            .unwrap_or(raw);
        let ext = extension(path);
        if !safe_relative(path, true)
            || !(IMAGES.contains(&ext.as_str()) || FONTS.contains(&ext.as_str()))
        {
            return Err(format!(
                "url({raw}) isn't one of the theme's own images or fonts."
            ));
        }
        if !exists(path) {
            return Err(format!("url({raw}) names a file the theme doesn't have."));
        }
        out.push_str(&format!("url(\"{base}{path}\")"));
        at = inner_start + close + 1;
    }
    out.push_str(&css[at..]);
    Ok(out)
}

/// The theme's fonts and stylesheet, ready to put in the app.
pub fn theme_css(data_home: &Path, id: &str) -> Result<String> {
    if !valid_id(id) {
        return Err(invalid("That isn't a theme."));
    }
    let folder = root(data_home, Kind::Theme).join(id);
    let theme = load_theme(&folder)?;
    let base = file_url(Kind::Theme, id, "");
    let mut css = String::new();
    for font in &theme.fonts {
        css.push_str(&format!(
            "@font-face {{ font-family: \"{}\"; src: url(\"{base}{}\"); font-weight: {}; font-style: {}; font-display: swap; }}\n",
            font.family,
            font.src,
            font.weight.as_deref().unwrap_or("normal"),
            font.style.as_deref().unwrap_or("normal"),
        ));
    }
    if let Some(path) = &theme.css {
        let text = std::fs::read_to_string(folder.join(path))
            .map_err(|_| invalid("The theme's stylesheet can't be read."))?;
        let real = folder.canonicalize()?;
        let safe = sanitize_css(&text, &base, |file| {
            folder
                .join(file)
                .canonicalize()
                .is_ok_and(|path| path.starts_with(&real) && path.is_file())
        })
        .map_err(invalid)?;
        css.push_str(&safe);
    }
    Ok(css)
}

/// What an archive or catalog entry must turn out to be.
#[derive(Clone, Debug, Default)]
pub struct Expected {
    pub kind: Option<Kind>,
    pub id: Option<String>,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub version: String,
    pub permissions: Permissions,
    /// The theme replaces screens with pages of its own (they run sandboxed).
    pub runs_code: bool,
}

/// Junk some archivers add, skipped silently.
fn junk(path: &str) -> bool {
    path.split('/')
        .any(|part| part.starts_with('.') || part == "__MACOSX" || part == "Thumbs.db")
}

/// Unpacks a package archive into `data_home`'s themes or plugins, replacing an older copy.
pub fn install_archive(bytes: &[u8], data_home: &Path, expected: &Expected) -> Result<Installed> {
    if bytes.len() as u64 > MAX_ARCHIVE {
        return Err(invalid("The package is larger than 20 MB."));
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|_| invalid("That isn't a zip file Console+ can read."))?;
    if archive.len() > MAX_FILES {
        return Err(invalid(format!(
            "The package has more than {MAX_FILES} files."
        )));
    }
    // Names first: links and unsafe paths stop everything before a file is written.
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| invalid("The package is damaged."))?;
        let raw = entry
            .name()
            .map_err(|_| invalid("The package has a file name Console+ can't read."))?
            .into_owned();
        if entry.is_symlink() {
            return Err(invalid(format!(
                "\"{raw}\" is a link, which packages can't contain."
            )));
        }
        if entry.enclosed_name().is_none() || raw.contains('\\') {
            return Err(invalid(format!("\"{raw}\" points outside the package.")));
        }
        names.push((raw.trim_end_matches('/').to_owned(), entry.is_dir()));
    }
    // A package may sit in one top folder (as GitHub and most zip tools make them).
    let manifest_at = |prefix: &str| {
        let theme = names
            .iter()
            .any(|(name, _)| *name == format!("{prefix}theme.json"));
        let plugin = names
            .iter()
            .any(|(name, _)| *name == format!("{prefix}plugin.json"));
        (theme, plugin)
    };
    let mut prefix = String::new();
    if manifest_at("") == (false, false) {
        let tops: std::collections::BTreeSet<&str> = names
            .iter()
            .filter(|(name, _)| !junk(name))
            .map(|(name, _)| name.split('/').next().unwrap_or(""))
            .collect();
        if let [top] = tops.into_iter().collect::<Vec<_>>()[..] {
            prefix = format!("{top}/");
        }
    }
    let kind = match manifest_at(&prefix) {
        (true, false) => Kind::Theme,
        (false, true) => Kind::Plugin,
        (true, true) => {
            return Err(invalid(
                "The package has both a theme.json and a plugin.json.",
            ))
        }
        (false, false) => return Err(invalid("The package has no theme.json or plugin.json.")),
    };
    if expected.kind.is_some_and(|want| want != kind) {
        return Err(invalid("The package isn't the kind the catalog says."));
    }
    let packages = root(data_home, kind);
    std::fs::create_dir_all(&packages)?;
    let staging = packages.join(format!(".staging-{}", uuid::Uuid::new_v4().simple()));
    let result = unpack(&mut archive, &names, &prefix, &staging).and_then(|()| {
        let (id, name, version_text, permissions, runs_code) = match kind {
            Kind::Theme => {
                let theme = load_theme(&staging)?;
                let code = !theme.screens.is_empty();
                (
                    theme.id,
                    theme.name,
                    theme.version,
                    Permissions::default(),
                    code,
                )
            }
            Kind::Plugin => {
                let plugin = load_plugin(&staging)?;
                (
                    plugin.id,
                    plugin.name,
                    plugin.version,
                    plugin.permissions,
                    true,
                )
            }
        };
        if expected.id.as_deref().is_some_and(|want| want != id) {
            return Err(invalid(format!(
                "The package is \"{id}\", not what the catalog says."
            )));
        }
        if expected
            .version
            .as_deref()
            .is_some_and(|want| want != version_text)
        {
            return Err(invalid(
                "The package's version isn't the one the catalog says.",
            ));
        }
        let target = packages.join(&id);
        let old = packages.join(format!(".old-{}", uuid::Uuid::new_v4().simple()));
        if target.exists() {
            std::fs::rename(&target, &old)?;
        }
        if let Err(error) = std::fs::rename(&staging, &target) {
            if old.exists() {
                let _ = std::fs::rename(&old, &target);
            }
            return Err(error.into());
        }
        let _ = std::fs::remove_dir_all(&old);
        Ok(Installed {
            kind,
            id,
            name,
            version: version_text,
            permissions,
            runs_code,
        })
    });
    if staging.exists() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

fn unpack<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    names: &[(String, bool)],
    prefix: &str,
    staging: &Path,
) -> Result<()> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(staging)?;
    let mut total = 0u64;
    for (index, (name, dir)) in names.iter().enumerate() {
        if junk(name) {
            continue;
        }
        let Some(path) = name.strip_prefix(prefix) else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        if !safe_relative(path, !dir) {
            return Err(invalid(format!(
                "\"{path}\" isn't allowed in a package (only plain names and known file types)."
            )));
        }
        let target = staging.join(path);
        if *dir {
            std::fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let entry = archive
            .by_index(index)
            .map_err(|_| invalid("The package is damaged."))?;
        // Sizes in the archive can lie: count what actually comes out.
        let mut data = Vec::new();
        entry
            .take(MAX_FILE + 1)
            .read_to_end(&mut data)
            .map_err(|_| invalid(format!("\"{path}\" can't be unpacked.")))?;
        if data.len() as u64 > MAX_FILE {
            return Err(invalid(format!("\"{path}\" is larger than 16 MB.")));
        }
        total += data.len() as u64;
        if total > MAX_UNPACKED {
            return Err(invalid("The package unpacks to more than 64 MB."));
        }
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&target)?;
        std::io::Write::write_all(&mut file, &data)?;
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub screenshots: Vec<String>,
    pub download: String,
    pub sha256: String,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub permissions: Permissions,
    /// Theme screens or plugin widgets: pages that run sandboxed.
    #[serde(default)]
    pub runs_code: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Catalog {
    consoleplus_api: u32,
    #[serde(default)]
    entries: Vec<CatalogEntry>,
}

fn https_url(text: &str) -> bool {
    reqwest::Url::parse(text).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    }) && text.len() <= 500
}

impl CatalogEntry {
    fn validate(&self) -> std::result::Result<(), String> {
        common(
            API,
            &self.id,
            &self.name,
            &self.version,
            &self.author,
            &self.description,
        )
        .map_err(|error| error.message)?;
        if !https_url(&self.download) {
            return Err("its download isn't an https:// link".into());
        }
        if self.sha256.len() != 64
            || !self
                .sha256
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        {
            return Err("its sha256 isn't 64 lowercase hex digits".into());
        }
        if self.screenshots.len() > 6 || !self.screenshots.iter().all(|url| https_url(url)) {
            return Err("its screenshots must be at most six https:// links".into());
        }
        if self.permissions.network.len() > MAX_HOSTS
            || !self.permissions.network.iter().all(|host| valid_host(host))
        {
            return Err("its network permissions aren't valid host names".into());
        }
        Ok(())
    }
}

/// Reads a catalog: entries for this API that are valid, and how many others were skipped.
pub fn parse_catalog(bytes: &[u8]) -> Result<(Vec<CatalogEntry>, Vec<String>)> {
    let catalog: Catalog = serde_json::from_slice(bytes)
        .map_err(|error| invalid(format!("The catalog can't be read: {error}")))?;
    if catalog.consoleplus_api != API {
        return Err(invalid(format!(
            "The catalog is for Console+ API {}.",
            catalog.consoleplus_api
        )));
    }
    let mut entries = Vec::new();
    let mut skipped = Vec::new();
    for entry in catalog.entries {
        match entry.validate() {
            Ok(())
                if !entries.iter().any(|known: &CatalogEntry| {
                    known.id == entry.id && known.kind == entry.kind
                }) =>
            {
                entries.push(entry)
            }
            Ok(()) => skipped.push(format!("{} is listed twice", entry.id)),
            Err(why) => skipped.push(format!("{}: {why}", entry.id)),
        }
    }
    Ok((entries, skipped))
}

async fn download(client: &reqwest::Client, url: &str, limit: u64) -> Result<Vec<u8>> {
    if !https_url(url) {
        return Err(invalid("Only https:// links can be downloaded."));
    }
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|error| invalid(format!("Couldn't download {url}: {error}")))?;
    if response
        .content_length()
        .is_some_and(|length| length > limit)
    {
        return Err(invalid(format!("{url} is larger than Console+ accepts.")));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| invalid(format!("Couldn't download {url}: {error}")))?
    {
        body.extend_from_slice(&chunk);
        if body.len() as u64 > limit {
            return Err(invalid(format!("{url} is larger than Console+ accepts.")));
        }
    }
    Ok(body)
}

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .https_only(true)
        .user_agent(concat!("Console+/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| invalid(format!("Couldn't start a download: {error}")))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketEntry {
    #[serde(flatten)]
    entry: CatalogEntry,
    catalog: String,
    /// The version installed, if any.
    installed: Option<String>,
    update: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Marketplace {
    entries: Vec<MarketEntry>,
    /// Catalogs that couldn't be read, and entries that were skipped.
    problems: Vec<String>,
}

fn installed_version(data_home: &Path, kind: Kind, id: &str) -> Option<String> {
    let folder = root(data_home, kind).join(id);
    match kind {
        Kind::Theme => load_theme(&folder).ok().map(|theme| theme.version),
        Kind::Plugin => load_plugin(&folder).ok().map(|plugin| plugin.version),
    }
}

async fn catalogs(state: &AppState) -> Result<Vec<String>> {
    Ok(state
        .store
        .run(|db| crate::storage::settings(db))
        .await?
        .marketplace_catalogs)
}

#[tauri::command]
pub async fn packages(state: State<'_, AppState>) -> Result<Packages> {
    let data_home = state.data_home.clone();
    Ok(
        tauri::async_runtime::spawn_blocking(move || list(&data_home))
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
pub async fn theme_style(state: State<'_, AppState>, id: String) -> Result<String> {
    let data_home = state.data_home.clone();
    tauri::async_runtime::spawn_blocking(move || theme_css(&data_home, &id))
        .await
        .map_err(|_| invalid("The theme's stylesheet couldn't be read."))?
}

#[tauri::command]
pub async fn marketplace(state: State<'_, AppState>) -> Result<Marketplace> {
    let client = client()?;
    let mut entries = Vec::new();
    let mut problems = Vec::new();
    for catalog in catalogs(&state).await? {
        let parsed = download(&client, &catalog, MAX_CATALOG)
            .await
            .and_then(|bytes| parse_catalog(&bytes));
        match parsed {
            Ok((list, skipped)) => {
                problems.extend(
                    skipped
                        .into_iter()
                        .map(|why| format!("{catalog}: skipped {why}")),
                );
                for entry in list {
                    let installed = installed_version(&state.data_home, entry.kind, &entry.id);
                    let update = installed
                        .as_deref()
                        .and_then(version)
                        .zip(version(&entry.version))
                        .is_some_and(|(have, offered)| offered > have);
                    entries.push(MarketEntry {
                        entry,
                        catalog: catalog.clone(),
                        installed,
                        update,
                    });
                }
            }
            Err(error) => problems.push(format!("{catalog}: {}", error.message)),
        }
    }
    Ok(Marketplace { entries, problems })
}

/// Installs or updates a catalog entry. The catalog is read again here, so the checksum comes
/// from the catalog itself and not from the page.
#[tauri::command]
pub async fn install_from_catalog(
    state: State<'_, AppState>,
    catalog: String,
    kind: Kind,
    id: String,
) -> Result<Installed> {
    crate::ensure_unlocked(&state)?;
    if !catalogs(&state).await?.contains(&catalog) {
        return Err(invalid("That catalog isn't in Settings."));
    }
    let client = client()?;
    let (entries, _) = parse_catalog(&download(&client, &catalog, MAX_CATALOG).await?)?;
    let entry = entries
        .into_iter()
        .find(|entry| entry.id == id && entry.kind == kind)
        .ok_or_else(|| invalid("The catalog no longer lists it."))?;
    let bytes = download(&client, &entry.download, MAX_ARCHIVE).await?;
    if hex::encode(Sha256::digest(&bytes)) != entry.sha256 {
        return Err(invalid(
            "The download doesn't match the catalog's checksum, so it wasn't installed.",
        ));
    }
    let expected = Expected {
        kind: Some(kind),
        id: Some(entry.id),
        version: Some(entry.version),
    };
    let data_home = state.data_home.clone();
    tauri::async_runtime::spawn_blocking(move || install_archive(&bytes, &data_home, &expected))
        .await
        .map_err(|_| invalid("The package couldn't be installed."))?
}

/// Installs a package from a zip file on this computer.
#[tauri::command]
pub async fn install_package_file(state: State<'_, AppState>, path: String) -> Result<Installed> {
    crate::ensure_unlocked(&state)?;
    let path = PathBuf::from(path.trim());
    if !path.is_absolute() || extension(&path.to_string_lossy()) != "zip" {
        return Err(invalid("Enter the full path of a .zip file."));
    }
    let meta = std::fs::metadata(&path).map_err(|_| invalid("That file can't be found."))?;
    if !meta.is_file() || meta.len() > MAX_ARCHIVE {
        return Err(invalid("That isn't a package file of 20 MB or less."));
    }
    let data_home = state.data_home.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path)?;
        install_archive(&bytes, &data_home, &Expected::default())
    })
    .await
    .map_err(|_| invalid("The package couldn't be installed."))?
}

#[tauri::command]
pub async fn remove_package(state: State<'_, AppState>, kind: Kind, id: String) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    if !valid_id(&id) {
        return Err(invalid("That isn't an installed package."));
    }
    let folder = root(&state.data_home, kind).join(&id);
    if !folder.is_dir() {
        return Err(invalid("That isn't an installed package."));
    }
    std::fs::remove_dir_all(folder)?;
    // Turn it off too.
    state
        .store
        .run(move |db| {
            let mut settings = crate::storage::settings(db)?;
            match kind {
                Kind::Theme if settings.theme.as_deref() == Some(id.as_str()) => {
                    settings.theme = None
                }
                Kind::Plugin => settings.plugins.retain(|known| *known != id),
                _ => return Ok(()),
            }
            crate::storage::save_settings(db, settings)
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write(folder: &Path, files: &[(&str, &str)]) {
        for (path, text) in files {
            let target = folder.join(path);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(target, text).unwrap();
        }
    }

    const THEME: &str = r##"{
        "consoleplusApi": 1, "id": "aurora", "name": "Aurora", "version": "1.2.0",
        "tokens": { "--accent": "#7cf0d0", "--font-ui": "\"Aurora Sans\", sans-serif" },
        "fonts": [{ "family": "Aurora Sans", "src": "fonts/aurora.woff2", "weight": "400 700" }],
        "sounds": { "nav": "sfx/nav.wav" },
        "wallpapers": { "home": "wall/home.webp" },
        "backdrop": { "ribbons": ["#8effe1", "#60d2cd"], "highlight": "#e1fff8", "base": ["#08323a", "#052530", "#03151c", "#010a0d"] },
        "css": "theme.css",
        "screens": { "home": "screens/home.html" }
    }"##;

    fn theme_files() -> Vec<(&'static str, &'static str)> {
        vec![
            ("theme.json", THEME),
            ("fonts/aurora.woff2", "font"),
            ("sfx/nav.wav", "wav"),
            ("wall/home.webp", "img"),
            ("theme.css", ".hub { background: url('wall/home.webp') }"),
            (
                "screens/home.html",
                "<!doctype html><script src=\"home.js\"></script>",
            ),
            ("screens/home.js", "parent.postMessage({}, '*')"),
        ]
    }

    #[test]
    fn checks_manifests() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &theme_files());
        let theme = load_theme(dir.path()).unwrap();
        assert_eq!(theme.screens["home"], "screens/home.html");

        let mut bad = theme.clone();
        bad.tokens.insert(
            "--accent".into(),
            "red; background: url(https://x.example/a)".into(),
        );
        assert!(bad.validate(dir.path()).is_err());
        let mut bad = theme.clone();
        bad.tokens.insert("--evil".into(), "red".into());
        assert!(bad.validate(dir.path()).is_err());
        let mut bad = theme.clone();
        bad.screens
            .insert("home".into(), "../../etc/passwd.html".into());
        assert!(bad.validate(dir.path()).is_err());
        let mut bad = theme.clone();
        bad.sounds.insert("nav".into(), "sfx/missing.wav".into());
        assert!(bad.validate(dir.path()).is_err());
        let mut bad = theme.clone();
        bad.consoleplus_api = 2;
        assert!(bad.validate(dir.path()).is_err());
        let mut bad = theme;
        bad.id = "Bad_ID".into();
        assert!(bad.validate(dir.path()).is_err());

        assert!(valid_host("api.open-meteo.com"));
        for host in [
            "localhost",
            "192.168.1.1",
            "printer.local",
            "*.example.com",
            "Example.com",
            "a..b",
        ] {
            assert!(!valid_host(host), "{host}");
        }
        assert_eq!(version("1.10.3"), Some((1, 10, 3)));
        assert!(version("1.0").is_none() && version("1.0.0-beta").is_none());
        assert!(safe_relative("screens/home.html", true));
        for path in [
            "../x.html",
            "/etc/x.css",
            "a/./b.png",
            ".hidden/x.png",
            "x.exe",
            "a\\b.png",
            "a//b.png",
        ] {
            assert!(!safe_relative(path, true), "{path}");
        }
    }

    #[test]
    fn sanitizes_stylesheets() {
        let has = |path: &str| path == "wall/home.webp" || path == "fonts/a.woff2";
        let base = "consoleplus-theme://localhost/themes/aurora/";
        assert_eq!(
            sanitize_css(".a { background: url('wall/home.webp') }", base, has).unwrap(),
            ".a { background: url(\"consoleplus-theme://localhost/themes/aurora/wall/home.webp\") }"
        );
        for bad in [
            "@import 'x.css';",
            ".a { background: url(https://evil.example/leak) }",
            ".a { background: url(//evil.example/leak) }",
            "input[value^=a] { background: URL(\"http://evil.example/a\") }",
            ".a { background: \\75 rl(https://evil.example) }",
            ".a { background: image-set('https://evil.example/a.png' 1x) }",
            ".a { background: url(../../secret.png) }",
            ".a { background: url(missing.png) }",
            ".a { background: url(data:image/png;base64,AAAA) }",
            "/* open comment",
            "</style><script>alert(1)</script>",
        ] {
            assert!(sanitize_css(bad, base, has).is_err(), "{bad}");
        }
        // A comment can't join "u" and "rl(" into url(: it becomes a space.
        let split = sanitize_css(
            ".a { background: u/**/rl(https://evil.example) }",
            base,
            has,
        )
        .unwrap();
        assert!(!split.to_ascii_lowercase().contains("url("), "{split}");
    }

    #[test]
    fn serves_package_files_safely() {
        let data = tempfile::tempdir().unwrap();
        let folder = root(data.path(), Kind::Theme).join("aurora");
        write(&folder, &theme_files());
        std::fs::write(data.path().join("secret.txt"), "secret").unwrap();
        std::os::unix::fs::symlink(data.path().join("secret.txt"), folder.join("leak.txt"))
            .unwrap();

        let page = respond(data.path(), "/themes/aurora/screens/home.html");
        assert_eq!(page.status(), 200);
        let policy = page.headers()["Content-Security-Policy"].to_str().unwrap();
        assert!(policy.contains("connect-src 'none'") && policy.contains("default-src 'none'"));
        assert_eq!(
            respond(data.path(), "/themes/aurora/screens%2Fhome.js").status(),
            200
        );
        for path in [
            "/themes/aurora/../../secret.txt",
            "/themes/aurora/%2e%2e/%2e%2e/secret.txt",
            "/themes/aurora/leak.txt",
            "/themes/../secret.txt",
            "/plugins/aurora/theme.json",
            "/other/aurora/theme.json",
            "/themes/Aurora/theme.json",
        ] {
            assert_eq!(respond(data.path(), path).status(), 404, "{path}");
        }
        // A plugin's pages may reach only its declared hosts.
        let plugin = root(data.path(), Kind::Plugin).join("weather");
        write(
            &plugin,
            &[
                (
                    "plugin.json",
                    r#"{"consoleplusApi":1,"id":"weather","name":"Weather","version":"1.0.0",
                "widgets":[{"slot":"home","entry":"widget.html","title":"Weather"}],
                "permissions":{"network":["api.open-meteo.com"]}}"#,
                ),
                ("widget.html", "<!doctype html>"),
            ],
        );
        let page = respond(data.path(), "/plugins/weather/widget.html");
        let policy = page.headers()["Content-Security-Policy"].to_str().unwrap();
        assert!(policy.contains("connect-src https://api.open-meteo.com;"));
        let css = theme_css(data.path(), "aurora").unwrap();
        assert!(css.contains("@font-face { font-family: \"Aurora Sans\"; src: url(\"consoleplus-theme://localhost/themes/aurora/fonts/aurora.woff2\")"));
        assert!(css.contains("url(\"consoleplus-theme://localhost/themes/aurora/wall/home.webp\")"));
    }

    fn zip(files: &[(&str, &[u8])], link: Option<(&str, &str)>) -> Vec<u8> {
        let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, data) in files {
            out.start_file(*name, options).unwrap();
            out.write_all(data).unwrap();
        }
        if let Some((name, target)) = link {
            out.add_symlink(name, target, options).unwrap();
        }
        out.finish().unwrap().into_inner()
    }

    #[test]
    fn installs_archives_safely() {
        let data = tempfile::tempdir().unwrap();
        let files: Vec<(String, Vec<u8>)> = theme_files()
            .into_iter()
            .map(|(path, text)| (format!("aurora-1.2.0/{path}"), text.as_bytes().to_vec()))
            .collect();
        let mut listed: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(p, d)| (p.as_str(), d.as_slice()))
            .collect();
        listed.push(("aurora-1.2.0/.DS_Store", b"junk"));
        listed.push(("__MACOSX/aurora-1.2.0/._theme.json", b"junk"));
        let installed =
            install_archive(&zip(&listed, None), data.path(), &Expected::default()).unwrap();
        assert_eq!(
            (installed.kind, installed.id.as_str(), installed.runs_code),
            (Kind::Theme, "aurora", true)
        );
        assert!(root(data.path(), Kind::Theme)
            .join("aurora/screens/home.js")
            .is_file());
        assert!(!root(data.path(), Kind::Theme)
            .join("aurora/.DS_Store")
            .exists());

        // Zip slip, links, unknown file types and mismatches are refused, leaving nothing behind.
        let theme_json = THEME.as_bytes();
        for (name, archive) in [
            (
                "slip",
                zip(
                    &[("theme.json", theme_json), ("../../evil.css", b"x")],
                    None,
                ),
            ),
            (
                "absolute",
                zip(&[("theme.json", theme_json), ("/tmp/evil.css", b"x")], None),
            ),
            (
                "link",
                zip(
                    &[("theme.json", theme_json)],
                    Some(("wall/home.webp", "/etc/passwd")),
                ),
            ),
            (
                "binary",
                zip(&[("theme.json", theme_json), ("run.exe", b"MZ")], None),
            ),
            ("no manifest", zip(&[("readme.txt", b"hi")], None)),
            ("missing files", zip(&[("theme.json", theme_json)], None)),
        ] {
            assert!(
                install_archive(&archive, data.path(), &Expected::default()).is_err(),
                "{name}"
            );
        }
        assert!(!data.path().parent().unwrap().join("evil.css").exists());
        let leftovers: Vec<_> = std::fs::read_dir(root(data.path(), Kind::Theme))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(leftovers, ["aurora"]);
        let wrong = Expected {
            id: Some("other".into()),
            ..Default::default()
        };
        assert!(install_archive(&zip(&listed, None), data.path(), &wrong).is_err());
        // The earlier install survives a failed update.
        assert!(root(data.path(), Kind::Theme)
            .join("aurora/theme.json")
            .is_file());
    }

    /// The repository's marketplace (built by marketplace/tools/build-index.mjs) parses, its
    /// downloads match their hashes, and every package installs and serves its stylesheet.
    #[test]
    fn installs_the_marketplace_examples() {
        let market = Path::new(env!("CARGO_MANIFEST_DIR")).join("../marketplace");
        let Ok(index) = std::fs::read(market.join("index.json")) else {
            return;
        };
        let (entries, skipped) = parse_catalog(&index).unwrap();
        assert!(skipped.is_empty(), "{skipped:?}");
        assert!(entries.len() >= 2);
        let data = tempfile::tempdir().unwrap();
        for entry in &entries {
            let file = entry.download.rsplit('/').next().unwrap();
            let bytes = std::fs::read(market.join("dist").join(file)).unwrap();
            assert_eq!(hex::encode(Sha256::digest(&bytes)), entry.sha256, "{file}");
            let expected = Expected {
                kind: Some(entry.kind),
                id: Some(entry.id.clone()),
                version: Some(entry.version.clone()),
            };
            let installed = install_archive(&bytes, data.path(), &expected).unwrap();
            assert_eq!(installed.runs_code, entry.runs_code, "{file}");
            assert_eq!(
                installed.permissions.network, entry.permissions.network,
                "{file}"
            );
        }
        let packages = list(data.path());
        assert!(packages.broken.is_empty(), "{:?}", packages.broken);
        for theme in &packages.themes {
            theme_css(data.path(), &theme.id).unwrap();
        }
    }

    #[test]
    fn reads_catalogs() {
        let sha = "a".repeat(64);
        let catalog = format!(
            r#"{{"consoleplusApi":1,"entries":[
              {{"id":"aurora","kind":"theme","name":"Aurora","version":"1.2.0","download":"https://example.com/a.zip","sha256":"{sha}"}},
              {{"id":"aurora","kind":"theme","name":"Again","version":"1.0.0","download":"https://example.com/b.zip","sha256":"{sha}"}},
              {{"id":"plain","kind":"plugin","name":"Plain","version":"1.0.0","download":"http://example.com/p.zip","sha256":"{sha}"}},
              {{"id":"short","kind":"plugin","name":"Short","version":"1.0.0","download":"https://example.com/s.zip","sha256":"abc"}},
              {{"id":"wide","kind":"plugin","name":"Wide","version":"1.0.0","download":"https://example.com/w.zip","sha256":"{sha}","permissions":{{"network":["10.0.0.1"]}}}}
            ]}}"#
        );
        let (entries, skipped) = parse_catalog(catalog.as_bytes()).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(skipped.len(), 4);
        assert!(parse_catalog(br#"{"consoleplusApi":2,"entries":[]}"#).is_err());
    }
}
