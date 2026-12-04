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

/// Colours taken from a game's art, for the background behind it (`--game-accent`).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Palette {
    /// The art's most vivid common colour, at a lightness that reads on a dark screen.
    pub accent: String,
    /// Its main colour, darkened for the glow.
    pub base: String,
    /// Nearly black, in the main colour's hue.
    pub deep: String,
}

fn hsl(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let light = (max + min) / 2.0;
    if max - min < 1e-4 {
        return [0.0, 0.0, light];
    }
    let delta = max - min;
    let sat = delta / (1.0 - (2.0 * light - 1.0).abs());
    let hue = if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    [hue, sat.min(1.0), light]
}

fn hex([hue, sat, light]: [f32; 3]) -> String {
    let chroma = (1.0 - (2.0 * light - 1.0).abs()) * sat;
    let x = chroma * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match (hue / 60.0) as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = light - chroma / 2.0;
    let byte = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
}

/// Picks the palette from an image's colours, grouped into 4096 bins on a small copy.
pub fn palette(bytes: &[u8]) -> Option<Palette> {
    let small = image::load_from_memory(bytes)
        .ok()?
        .thumbnail(64, 64)
        .to_rgb8();
    let mut bins = std::collections::HashMap::<u16, (u32, [u32; 3])>::new();
    for pixel in small.pixels() {
        let [r, g, b] = pixel.0;
        let key = (u16::from(r >> 4) << 8) | (u16::from(g >> 4) << 4) | u16::from(b >> 4);
        let bin = bins.entry(key).or_default();
        bin.0 += 1;
        bin.1[0] += u32::from(r);
        bin.1[1] += u32::from(g);
        bin.1[2] += u32::from(b);
    }
    let colours: Vec<(u32, [f32; 3])> = bins
        .values()
        .map(|(count, sum)| {
            let mean = sum.map(|channel| channel as f32 / *count as f32 / 255.0);
            (*count, hsl(mean))
        })
        .collect();
    let base = colours
        .iter()
        .filter(|(_, [_, _, light])| (0.08..0.85).contains(light))
        .max_by_key(|(count, _)| *count)
        .or_else(|| colours.iter().max_by_key(|(count, _)| *count))?
        .1;
    let accent = colours
        .iter()
        .filter(|(_, [_, sat, light])| *sat > 0.25 && (0.2..0.85).contains(light))
        .max_by(|(a_count, a), (b_count, b)| {
            // Vivid beats common: chroma counts more than area.
            let score = |count: u32, [_, sat, light]: [f32; 3]| {
                let chroma = (1.0 - (2.0 * light - 1.0).abs()) * sat;
                (count as f32).sqrt() * chroma * chroma
            };
            score(*a_count, *a).total_cmp(&score(*b_count, *b))
        })
        .map(|(_, colour)| *colour)
        .unwrap_or(base);
    let [hue, sat, light] = accent;
    let [base_hue, base_sat, _] = base;
    Some(Palette {
        accent: hex([hue, sat.clamp(0.35, 0.85), light.clamp(0.45, 0.62)]),
        base: hex([base_hue, base_sat.min(0.6), 0.2]),
        deep: hex([base_hue, (base_sat * 0.7).min(0.5), 0.07]),
    })
}

/// Palettes by file, modified time and size.
type PaletteCache = std::collections::HashMap<(PathBuf, u64, u64), Palette>;
static PALETTES: std::sync::Mutex<Option<PaletteCache>> = std::sync::Mutex::new(None);

impl Artwork {
    /// The palette of a cached art file, given the URL the app shows it at. Only files in the
    /// art folder are read; results are kept until the file changes.
    pub fn palette_for(&self, url: &str) -> Option<Palette> {
        let encoded = url
            .strip_prefix("asset://localhost/")
            .or_else(|| url.strip_prefix("http://asset.localhost/"))?;
        let path = PathBuf::from(
            percent_encoding::percent_decode_str(encoded)
                .decode_utf8()
                .ok()?
                .as_ref(),
        );
        let real = path.canonicalize().ok()?;
        if !real.starts_with(self.directory.canonicalize().ok()?) {
            return None;
        }
        let meta = std::fs::metadata(&real).ok()?;
        if meta.len() as usize > MAX_IMAGE_BYTES {
            return None;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs());
        let key = (real.clone(), modified, meta.len());
        if let Some(found) = PALETTES
            .lock()
            .ok()?
            .as_ref()
            .and_then(|cache| cache.get(&key).cloned())
        {
            return Some(found);
        }
        let found = palette(&std::fs::read(&real).ok()?)?;
        PALETTES
            .lock()
            .ok()?
            .get_or_insert_with(Default::default)
            .insert(key, found.clone());
        Some(found)
    }
}

#[cfg(test)]
mod palette_tests {
    use super::*;

    #[test]
    fn picks_colours_from_art() {
        // Mostly dark blue, with a smaller vivid red area.
        let mut image = image::RgbImage::from_pixel(80, 80, image::Rgb([20, 30, 90]));
        for x in 0..30 {
            for y in 0..30 {
                image.put_pixel(x, y, image::Rgb([220, 40, 40]));
            }
        }
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(image)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let found = palette(&png).unwrap();
        let channels = |hex: &str| {
            (1..7)
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect::<Vec<_>>()
        };
        let accent = channels(&found.accent);
        assert!(
            accent[0] > accent[1] && accent[0] > accent[2],
            "accent {}",
            found.accent
        );
        let base = channels(&found.base);
        assert!(base[2] > base[0], "base {}", found.base);
        assert!(
            channels(&found.deep).iter().all(|c| *c < 40),
            "deep {}",
            found.deep
        );
        assert_eq!(hex(hsl([1.0, 0.5, 0.0])), "#ff8000");
        assert!(palette(b"not an image").is_none());
    }
}
