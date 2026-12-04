use crate::model::{Art, DeckError, Result};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::{de::DeserializeOwned, Deserialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{fs, io::AsyncReadExt};
use url::Url;
use uuid::Uuid;

const API: &str = "https://www.steamgriddb.com/api/v2/";
const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;
const MAX_MEDIA_BYTES: usize = 80 * 1024 * 1024;

pub struct Artwork {
    directory: PathBuf,
    media_directory: PathBuf,
    client: reqwest::Client,
}

impl Artwork {
    pub fn new(directory: PathBuf, media_directory: PathBuf) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("ConsolePlus/0.1")
            .build()
            .map_err(http_error)?;
        Ok(Self {
            directory,
            media_directory,
            client,
        })
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn media_directory(&self) -> &Path {
        &self.media_directory
    }

    pub fn file_url(path: &Path) -> String {
        format!(
            "asset://localhost/{}",
            utf8_percent_encode(&path.to_string_lossy(), NON_ALPHANUMERIC)
        )
    }

    pub fn url(&self, name: &str) -> String {
        Self::file_url(&self.directory.join(name))
    }

    pub fn media_url(&self, name: &str) -> String {
        Self::file_url(&self.media_directory.join(name))
    }

    fn default_media_file(&self, id: &str, exts: &[&str]) -> Option<PathBuf> {
        let safe_id: String = id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if safe_id.is_empty() {
            return None;
        }
        for ext in exts {
            let candidate = self.media_directory.join(format!("{safe_id}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    pub fn urls(&self, id: &str, art: Art) -> Art {
        let music = art.music.map(|name| self.media_url(&name)).or_else(|| {
            self.default_media_file(id, &["mp3", "ogg", "wav", "flac"])
                .map(|p| Self::file_url(&p))
        });
        Art {
            grid: art.grid.map(|name| self.url(&name)),
            hero: art.hero.map(|name| self.url(&name)),
            logo: art.logo.map(|name| self.url(&name)),
            music,
        }
    }

    pub async fn overrides(
        &self,
        id: Option<&str>,
        supplied: Art,
        custom: &Art,
        fetched: &Art,
    ) -> Result<(Art, Art)> {
        let (grid, hero, logo, music) = tokio::try_join!(
            self.override_field(supplied.grid, &custom.grid, &fetched.grid),
            self.override_field(supplied.hero, &custom.hero, &fetched.hero),
            self.override_field(supplied.logo, &custom.logo, &fetched.logo),
            self.override_media_field(
                id,
                supplied.music,
                &custom.music,
                &["mp3", "ogg", "wav", "flac"]
            ),
        )?;
        Ok((
            Art {
                grid: grid.0,
                hero: hero.0,
                logo: logo.0,
                music,
            },
            Art {
                grid: grid.1,
                hero: hero.1,
                logo: logo.1,
                music: None,
            },
        ))
    }

    async fn override_field(
        &self,
        supplied: Option<String>,
        custom: &Option<String>,
        fetched: &Option<String>,
    ) -> Result<(Option<String>, Option<String>)> {
        let Some(value) = supplied.filter(|value| !value.trim().is_empty()) else {
            return Ok((None, None));
        };
        if custom
            .as_ref()
            .or(fetched.as_ref())
            .is_some_and(|name| self.url(name) == value)
        {
            return Ok((custom.clone(), fetched.clone()));
        }
        let path = resolve_local_path(&value)?;
        Ok((Some(self.copy_image(&path).await?), fetched.clone()))
    }

    async fn override_media_field(
        &self,
        id: Option<&str>,
        supplied: Option<String>,
        custom: &Option<String>,
        allowed_exts: &[&str],
    ) -> Result<Option<String>> {
        let Some(value) = supplied.filter(|value| !value.trim().is_empty()) else {
            return Ok(None);
        };
        if custom
            .as_ref()
            .is_some_and(|name| self.media_url(name) == value)
        {
            return Ok(custom.clone());
        }
        if let Some(gid) = id {
            if self
                .default_media_file(gid, allowed_exts)
                .is_some_and(|p| Self::file_url(&p) == value)
            {
                return Ok(None);
            }
        }
        let path = resolve_local_path(&value)?;
        self.copy_media(&path, allowed_exts).await.map(Some)
    }

    pub async fn copy_image(&self, path: &Path) -> Result<String> {
        if !fs::metadata(path).await?.is_file() {
            return Err(DeckError::new("artwork", "Artwork must be a regular file."));
        }
        let mut file = fs::File::open(path)
            .await?
            .take((MAX_IMAGE_BYTES + 1) as u64);
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).await?;
        self.cache(&bytes).await
    }

    pub async fn copy_media(&self, path: &Path, allowed_exts: &[&str]) -> Result<String> {
        if !fs::metadata(path).await?.is_file() {
            return Err(DeckError::new(
                "artwork",
                "Media file must be a regular file.",
            ));
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .filter(|e| allowed_exts.contains(&e.as_str()))
            .ok_or_else(|| {
                DeckError::new(
                    "artwork",
                    format!("Supported formats: {}.", allowed_exts.join(", ")),
                )
            })?;
        let mut file = fs::File::open(path)
            .await?
            .take((MAX_MEDIA_BYTES + 1) as u64);
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).await?;
        if bytes.len() > MAX_MEDIA_BYTES {
            return Err(DeckError::new("artwork", "Media file exceeds 80 MiB."));
        }
        fs::create_dir_all(&self.media_directory).await?;
        let hash = hex::encode(Sha256::digest(&bytes));
        let name = format!("{hash}.{ext}");
        let target = self.media_directory.join(&name);
        if fs::try_exists(&target).await? {
            return Ok(name);
        }
        let temp = self.media_directory.join(format!("{}.tmp", Uuid::new_v4()));
        fs::write(&temp, &bytes).await?;
        if let Err(error) = fs::rename(&temp, &target).await {
            let _ = fs::remove_file(&temp).await;
            return Err(error.into());
        }
        Ok(name)
    }

    pub async fn fetch(&self, title: &str, key: &str, existing: &Art) -> Result<Art> {
        let search = format!(
            "search/autocomplete/{}",
            utf8_percent_encode(title, NON_ALPHANUMERIC)
        );
        let results: Vec<SearchResult> = self.get(&search, key).await?;
        let game = results
            .iter()
            .find(|game| game.name.eq_ignore_ascii_case(title))
            .or_else(|| results.first())
            .ok_or_else(|| {
                DeckError::new(
                    "artNotFound",
                    format!("SteamGridDB found no match for {title}."),
                )
            })?;
        let (grid, hero, logo) = tokio::try_join!(
            self.fetch_kind("grids", game.id, key, existing.grid.is_some()),
            self.fetch_kind("heroes", game.id, key, existing.hero.is_some()),
            self.fetch_kind("logos", game.id, key, existing.logo.is_some()),
        )?;
        if grid.is_none() && hero.is_none() && logo.is_none() && existing == &Art::default() {
            return Err(DeckError::new(
                "artNotFound",
                format!("SteamGridDB has no supported artwork for {title}."),
            ));
        }
        Ok(Art {
            grid,
            hero,
            logo,
            music: None,
        })
    }

    async fn fetch_kind(
        &self,
        kind: &str,
        id: u64,
        key: &str,
        overridden: bool,
    ) -> Result<Option<String>> {
        if overridden {
            return Ok(None);
        }
        let endpoint = format!("{kind}/game/{id}?nsfw=false&humor=false");
        let images: Vec<Image> = self.get(&endpoint, key).await?;
        let Some(url) = images
            .into_iter()
            .filter(|image| {
                matches!(
                    image.mime.as_deref(),
                    Some("image/png" | "image/jpeg" | "image/webp") | None
                )
            })
            .find_map(|image| {
                let url = Url::parse(&image.url).ok()?;
                let host = url.host_str()?;
                (url.scheme() == "https" && host.ends_with(".steamgriddb.com")).then_some(url)
            })
        else {
            return Ok(None);
        };
        let mut response = self.client.get(url).send().await.map_err(http_error)?;
        if !response.status().is_success() {
            return Err(DeckError::new(
                "artwork",
                format!("SteamGridDB image server returned {}.", response.status()),
            ));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(http_error)? {
            if bytes.len() + chunk.len() > MAX_IMAGE_BYTES {
                return Err(DeckError::new("artwork", "The artwork exceeds 20 MiB."));
            }
            bytes.extend_from_slice(&chunk);
        }
        self.cache(&bytes).await.map(Some)
    }

    async fn get<T: DeserializeOwned>(&self, path: &str, key: &str) -> Result<T> {
        let response = self
            .client
            .get(format!("{API}{path}"))
            .bearer_auth(key)
            .send()
            .await
            .map_err(http_error)?;
        let status = response.status();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(DeckError::new(
                "artKey",
                "SteamGridDB rejected the API key.",
            ));
        }
        if !status.is_success() {
            return Err(DeckError::new(
                "artwork",
                format!("SteamGridDB returned HTTP {status}."),
            ));
        }
        let data: ApiResponse<T> = response.json().await.map_err(http_error)?;
        data.success
            .then_some(data.data)
            .flatten()
            .ok_or_else(|| DeckError::new("artwork", "SteamGridDB did not return artwork data."))
    }

    pub(crate) async fn cache(&self, bytes: &[u8]) -> Result<String> {
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(DeckError::new("artwork", "The artwork exceeds 20 MiB."));
        }
        let ext = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "png"
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            "jpg"
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            "webp"
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            "gif"
        } else {
            return Err(DeckError::new(
                "artwork",
                "Use a PNG, JPEG, WebP, or GIF image.",
            ));
        };
        fs::create_dir_all(&self.directory).await?;
        let hash = hex::encode(Sha256::digest(bytes));
        let name = format!("{hash}.{ext}");
        if fs::try_exists(self.directory.join(&name)).await? {
            return Ok(name);
        }
        let temp = self.directory.join(format!("{}.tmp", Uuid::new_v4()));
        fs::write(&temp, bytes).await?;
        if let Err(error) = fs::rename(&temp, self.directory.join(&name)).await {
            let _ = fs::remove_file(&temp).await;
            return Err(error.into());
        }
        Ok(name)
    }
}

fn resolve_local_path(value: &str) -> Result<PathBuf> {
    let resolved = if value.starts_with("file:") {
        Url::parse(value)
            .ok()
            .and_then(|url| url.to_file_path().ok())
    } else if let Some(relative) = value.strip_prefix("~/") {
        Some(crate::home()?.join(relative))
    } else {
        let path = PathBuf::from(value);
        path.is_absolute().then_some(path)
    };
    resolved.ok_or_else(|| {
        DeckError::new(
            "artwork",
            "Use an absolute file path, ~/path, or a local file URL.",
        )
    })
}

fn http_error(_: reqwest::Error) -> DeckError {
    DeckError::new(
        "artNetwork",
        "Could not complete the request to SteamGridDB.",
    )
}

#[derive(Deserialize)]
struct ApiResponse<T> {
    success: bool,
    data: Option<T>,
}

#[derive(Deserialize)]
struct SearchResult {
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct Image {
    url: String,
    mime: Option<String>,
}
