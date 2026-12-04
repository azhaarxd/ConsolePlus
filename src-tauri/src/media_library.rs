//! Local videos and music: the Videos and Music folders (XDG, else ~/Videos and ~/Music),
//! and Videos, Movies and Music folders on mounted drives.
//!
//! Videos open in mpv (else VLC), full screen, where remote mode drives them. Music plays
//! inside Console+: a track is let through the asset protocol only when it is played.

use crate::{
    art::Artwork,
    model::{DeckError, Result},
    AppState,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};
use tauri::{AppHandle, Manager, State};

pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "webm", "avi", "mov", "m4v", "mpg", "mpeg", "ts", "wmv",
];
pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "wma"];

const MAX_FILES: usize = 5_000;
const MAX_DEPTH: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Video,
    Music,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track: Option<u32>,
    pub duration_ms: Option<u64>,
    /// Cover art, as cached in the artwork folder.
    pub art: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaFile {
    pub id: String,
    pub kind: Kind,
    pub path: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub art: Option<String>,
    /// Seconds since the epoch it was last changed, for "recently added".
    pub modified: u64,
    #[serde(skip)]
    track: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaLibrary {
    videos: Vec<MediaFile>,
    music: Vec<MediaFile>,
    folders: Vec<String>,
    /// The program videos open in, if one is installed.
    video_player: Option<&'static str>,
}

/// The XDG user folder `key` (`XDG_VIDEOS_DIR`), from `user-dirs.dirs` text.
pub fn xdg_dir(text: &str, key: &str, home: &Path) -> Option<PathBuf> {
    text.lines().find_map(|line| {
        let value = line
            .trim()
            .strip_prefix(key)?
            .trim_start()
            .strip_prefix('=')?;
        let value = value.trim().trim_matches('"');
        let path = if let Some(rest) = value.strip_prefix("$HOME") {
            home.join(rest.trim_start_matches('/'))
        } else {
            PathBuf::from(value)
        };
        // XDG sets an unused folder to $HOME itself; never scan the whole home folder.
        (path.is_absolute() && path != home).then_some(path)
    })
}

/// The folders to look in, each with what it holds.
pub fn folders(home: &Path, mounts: &[PathBuf]) -> Vec<(PathBuf, Kind)> {
    let dirs = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    let mut list = vec![
        (
            xdg_dir(&dirs, "XDG_VIDEOS_DIR", home).unwrap_or_else(|| home.join("Videos")),
            Kind::Video,
        ),
        (
            xdg_dir(&dirs, "XDG_MUSIC_DIR", home).unwrap_or_else(|| home.join("Music")),
            Kind::Music,
        ),
    ];
    for mount in mounts {
        for (name, kind) in [
            ("Videos", Kind::Video),
            ("Movies", Kind::Video),
            ("Music", Kind::Music),
        ] {
            list.push((mount.join(name), kind));
        }
    }
    let mut seen = Vec::new();
    list.retain(|(path, _)| {
        let keep = path.is_dir() && !seen.contains(path);
        seen.push(path.clone());
        keep
    });
    list
}

fn removable_mounts() -> Vec<PathBuf> {
    std::fs::read_to_string("/proc/self/mounts")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(|path| PathBuf::from(path.replace("\\040", " ")))
        .filter(|path| path.starts_with("/run/media/") || path.starts_with("/media/"))
        .collect()
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Files with one of `extensions` under `root`, hidden ones left out.
pub fn scan(root: &Path, extensions: &[&str], found: &mut Vec<PathBuf>) {
    fn walk(dir: &Path, extensions: &[&str], depth: usize, found: &mut Vec<PathBuf>) {
        if depth > MAX_DEPTH || found.len() >= MAX_FILES {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            if found.len() >= MAX_FILES {
                return;
            }
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => walk(&path, extensions, depth + 1, found),
                Ok(kind) if kind.is_file() => {
                    if extensions.contains(&extension(&path).as_str()) {
                        found.push(path);
                    }
                }
                _ => (),
            }
        }
    }
    walk(root, extensions, 0, found);
}

/// A title from a file name when there are no tags.
pub fn title_from_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let spaced = stem.replace(['_', '.'], " ");
    let title = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        stem
    } else {
        title
    }
}

/// A stable ID for a path (FNV-1a).
fn file_id(path: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in path.to_string_lossy().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Reads a music file's tags, and its cover art bytes if it has one.
fn read_tags(path: &Path) -> (Tags, Option<Vec<u8>>) {
    use lofty::prelude::*;
    let Ok(file) = lofty::read_from_path(path) else {
        return (Tags::default(), None);
    };
    let duration = file.properties().duration().as_millis();
    let mut tags = Tags {
        duration_ms: (duration > 0).then_some(duration.min(u128::from(u64::MAX)) as u64),
        ..Tags::default()
    };
    let mut cover = None;
    if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
        let clean = |value: Option<std::borrow::Cow<'_, str>>| {
            value
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty())
        };
        tags.title = clean(tag.title());
        tags.artist = clean(tag.artist());
        tags.album = clean(tag.album());
        tags.track = tag.track();
        cover = tag
            .pictures()
            .first()
            .map(|picture| picture.data().to_vec());
    }
    (tags, cover)
}

/// Tags already read, by path, with the file's change time and size when read.
type TagCache = HashMap<PathBuf, (SystemTime, u64, Tags)>;
static TAGS: Mutex<Option<TagCache>> = Mutex::new(None);

fn modified(meta: &std::fs::Metadata) -> SystemTime {
    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)
}

async fn music_tags(path: &Path, artwork: &Artwork) -> Tags {
    let Ok(meta) = std::fs::metadata(path) else {
        return Tags::default();
    };
    let stamp = (modified(&meta), meta.len());
    if let Some(tags) = TAGS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .as_ref()
        .and_then(|cache| cache.get(path))
        .filter(|(time, size, _)| (*time, *size) == stamp)
        .map(|(_, _, tags)| tags.clone())
    {
        return tags;
    }
    let owned = path.to_path_buf();
    let (mut tags, cover) = tokio::task::spawn_blocking(move || read_tags(&owned))
        .await
        .unwrap_or_default();
    if let Some(bytes) = cover {
        tags.art = artwork.cache(&bytes).await.ok();
    }
    TAGS.lock()
        .unwrap_or_else(|error| error.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(path.to_path_buf(), (stamp.0, stamp.1, tags.clone()));
    tags
}

fn video_player(path_var: &str) -> Option<&'static str> {
    use std::os::unix::fs::PermissionsExt;
    ["mpv", "vlc"].into_iter().find(|name| {
        std::env::split_paths(path_var).any(|dir| {
            dir.join(name)
                .metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
    })
}

#[tauri::command]
pub async fn media_library(state: State<'_, AppState>) -> Result<MediaLibrary> {
    let home = crate::home()?;
    let roots = tokio::task::spawn_blocking(move || folders(&home, &removable_mounts()))
        .await
        .unwrap_or_default();
    let listed = {
        let roots = roots.clone();
        tokio::task::spawn_blocking(move || {
            roots
                .iter()
                .flat_map(|(root, kind)| {
                    let mut found = Vec::new();
                    let extensions = match kind {
                        Kind::Video => VIDEO_EXTENSIONS,
                        Kind::Music => AUDIO_EXTENSIONS,
                    };
                    scan(root, extensions, &mut found);
                    found
                        .into_iter()
                        .map(|path| (path, *kind))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default()
    };
    let mut videos = Vec::new();
    let mut music = Vec::new();
    for (path, kind) in listed {
        let changed = std::fs::metadata(&path)
            .map(|meta| modified(&meta))
            .unwrap_or(SystemTime::UNIX_EPOCH)
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|age| age.as_secs())
            .unwrap_or(0);
        let tags = match kind {
            Kind::Music => music_tags(&path, &state.artwork).await,
            Kind::Video => Tags::default(),
        };
        let file = MediaFile {
            id: file_id(&path),
            kind,
            title: tags.title.clone().unwrap_or_else(|| title_from_name(&path)),
            artist: tags.artist,
            album: tags.album,
            duration_ms: tags.duration_ms,
            art: tags.art.map(|name| state.artwork.url(&name)),
            modified: changed,
            track: tags.track,
            path: path.to_string_lossy().into_owned(),
        };
        match kind {
            Kind::Video => videos.push(file),
            Kind::Music => music.push(file),
        }
    }
    videos.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.title.cmp(&b.title))
    });
    music.sort_by(|a, b| {
        let key = |file: &MediaFile| {
            (
                file.artist.clone().unwrap_or_default().to_lowercase(),
                file.album.clone().unwrap_or_default().to_lowercase(),
                file.track.unwrap_or(u32::MAX),
                file.title.to_lowercase(),
            )
        };
        key(a).cmp(&key(b))
    });
    let path_var = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin".into());
    Ok(MediaLibrary {
        videos,
        music,
        folders: roots
            .into_iter()
            .map(|(path, _)| path.to_string_lossy().into_owned())
            .collect(),
        video_player: video_player(&path_var),
    })
}

/// Checks `path` is a file of the right kind inside one of the media folders.
fn library_file(path: &str, kind: Kind) -> Result<PathBuf> {
    let home = crate::home()?;
    let path = Path::new(path)
        .canonicalize()
        .map_err(|_| DeckError::new("media", "That file is no longer there."))?;
    let extensions = match kind {
        Kind::Video => VIDEO_EXTENSIONS,
        Kind::Music => AUDIO_EXTENSIONS,
    };
    let inside = folders(&home, &removable_mounts())
        .into_iter()
        .filter(|(_, folder_kind)| *folder_kind == kind)
        .filter_map(|(folder, _)| folder.canonicalize().ok())
        .any(|folder| path.starts_with(folder));
    if !inside || !path.is_file() || !extensions.contains(&extension(&path).as_str()) {
        return Err(DeckError::new(
            "media",
            "Console+ only plays files from your media folders.",
        ));
    }
    Ok(path)
}

/// Opens a video full screen in mpv, else VLC.
#[tauri::command]
pub async fn play_video(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<()> {
    crate::ensure_unlocked(&state)?;
    let file = library_file(&path, Kind::Video)?;
    let path_var = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin".into());
    let file = file.to_string_lossy().into_owned();
    let argv = match video_player(&path_var) {
        Some("mpv") => vec![
            "mpv".into(),
            "--fs".into(),
            "--force-window=immediate".into(),
            "--".into(),
            file,
        ],
        Some(_) => vec![
            "vlc".into(),
            "--fullscreen".into(),
            "--play-and-exit".into(),
            "--".into(),
            file,
        ],
        None => {
            return Err(DeckError::new(
                "media",
                "Install mpv or VLC to play videos.",
            ))
        }
    };
    crate::launch::spawn_detached(&app, &state, "The video player", argv).await
}

/// The URL Console+ plays a music file from, letting just that file through.
#[tauri::command]
pub async fn music_url(app: AppHandle, path: String) -> Result<String> {
    let file = library_file(&path, Kind::Music)?;
    app.asset_protocol_scope()
        .allow_file(&file)
        .map_err(|error| DeckError::new("media", error.to_string()))?;
    Ok(Artwork::file_url(&file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_xdg_folders() {
        let home = Path::new("/home/u");
        let text = "# comment\nXDG_MUSIC_DIR=\"$HOME/Musik\"\nXDG_VIDEOS_DIR=\"$HOME/\"\nXDG_PICTURES_DIR=\"/data/pics\"\n";
        assert_eq!(
            xdg_dir(text, "XDG_MUSIC_DIR", home),
            Some(PathBuf::from("/home/u/Musik"))
        );
        // Unused folders point at the home folder itself.
        assert_eq!(xdg_dir(text, "XDG_VIDEOS_DIR", home), None);
        assert_eq!(
            xdg_dir(text, "XDG_PICTURES_DIR", home),
            Some(PathBuf::from("/data/pics"))
        );
        assert_eq!(xdg_dir(text, "XDG_DOWNLOAD_DIR", home), None);
    }

    #[test]
    fn scans_media_folders() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path();
        for file in [
            "Videos/Trip.2024.mkv",
            "Videos/.hidden.mp4",
            "Videos/notes.txt",
            "Music/Band/Album/01 Song.flac",
            "Music/cover.jpg",
        ] {
            let path = home.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let mount = home.join("drive");
        std::fs::create_dir_all(mount.join("Movies")).unwrap();
        std::fs::write(mount.join("Movies/Film_Night.mp4"), "").unwrap();
        let roots = folders(home, &[mount.clone()]);
        assert_eq!(
            roots,
            [
                (home.join("Videos"), Kind::Video),
                (home.join("Music"), Kind::Music),
                (mount.join("Movies"), Kind::Video),
            ]
        );
        let mut videos = Vec::new();
        scan(&home.join("Videos"), VIDEO_EXTENSIONS, &mut videos);
        assert_eq!(videos, [home.join("Videos/Trip.2024.mkv")]);
        let mut music = Vec::new();
        scan(&home.join("Music"), AUDIO_EXTENSIONS, &mut music);
        assert_eq!(music, [home.join("Music/Band/Album/01 Song.flac")]);
        assert_eq!(title_from_name(&videos[0]), "Trip 2024");
        assert_eq!(
            title_from_name(&mount.join("Movies/Film_Night.mp4")),
            "Film Night"
        );
        // An unreadable file has no tags, and doesn't fail.
        assert_eq!(read_tags(&music[0]).0, Tags::default());
    }
}
