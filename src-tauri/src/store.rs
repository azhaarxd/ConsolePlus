use crate::model::{DeckError, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{fs, process::Command, sync::Mutex};
use url::Url;
use uuid::Uuid;

const STEAM_API: &str = "https://store.steampowered.com/api/";
const CHEAPSHARK_API: &str = "https://www.cheapshark.com/api/1.0/";

#[derive(Deserialize, Serialize)]
struct CachedResponse {
    cached_at: u64,
    data: Value,
}

pub struct StoreService {
    client: reqwest::Client,
    cache_dir: PathBuf,
    image_dir: PathBuf,
    wishlist_path: PathBuf,
    wishlist_write: Mutex<()>,
}

impl StoreService {
    pub fn new(cache_dir: PathBuf, wishlist_path: PathBuf) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent("ConsolePlus/0.1")
            .build()
            .map_err(|error| DeckError::new("storeNetwork", error.to_string()))?;
        Ok(Self {
            client,
            image_dir: cache_dir.join("images"),
            cache_dir,
            wishlist_path,
            wishlist_write: Mutex::new(()),
        })
    }

    pub fn image_directory(&self) -> &Path {
        &self.image_dir
    }

    pub async fn steam_featured(&self) -> Result<Value> {
        let mut url = api_url(STEAM_API, "featuredcategories")?;
        url.query_pairs_mut().append_pair("cc", "in");
        self.fetch(url, Duration::from_secs(2 * 60 * 60)).await
    }

    pub async fn steam_search(&self, term: &str) -> Result<Value> {
        let term = term.trim();
        if term.len() > 120 {
            return Err(DeckError::new("storeQuery", "Search text is too long."));
        }
        let mut url = api_url(STEAM_API, "storesearch/")?;
        url.query_pairs_mut()
            .append_pair("term", term)
            .append_pair("l", "english")
            .append_pair("cc", "in");
        self.fetch(url, Duration::from_secs(60 * 60)).await
    }

    pub async fn steam_details(&self, app_id: &str) -> Result<Value> {
        if !valid_id(app_id) {
            return Err(DeckError::new("storeQuery", "Invalid Steam app ID."));
        }
        let mut url = api_url(STEAM_API, "appdetails")?;
        url.query_pairs_mut()
            .append_pair("appids", app_id)
            .append_pair("cc", "in");
        self.fetch(url, Duration::from_secs(6 * 60 * 60)).await
    }

    pub async fn cheapshark_deals(&self) -> Result<Value> {
        let mut url = api_url(CHEAPSHARK_API, "deals")?;
        url.query_pairs_mut()
            .append_pair("pageSize", "20")
            .append_pair("sortBy", "DealRating");
        self.fetch(url, Duration::from_secs(60 * 60)).await
    }

    pub async fn cheapshark_stores(&self) -> Result<Value> {
        let url = api_url(CHEAPSHARK_API, "stores")?;
        self.fetch(url, Duration::from_secs(6 * 60 * 60)).await
    }

    pub async fn cheapshark_game(&self, game_id: &str) -> Result<Value> {
        if !valid_id(game_id) {
            return Err(DeckError::new(
                "storeQuery",
                "Invalid price-comparison game ID.",
            ));
        }
        let mut url = api_url(CHEAPSHARK_API, "games")?;
        url.query_pairs_mut().append_pair("id", game_id);
        self.fetch(url, Duration::from_secs(60 * 60)).await
    }

    pub async fn cache_image(&self, raw_url: &str) -> Result<String> {
        let url = Url::parse(raw_url)
            .map_err(|_| DeckError::new("storeImage", "Invalid artwork URL."))?;
        let image_path = self.image_path(&url)?;
        if self.cached_image(&image_path).await {
            return Ok(crate::art::Artwork::file_url(&image_path));
        }

        let response = self
            .client
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| {
                DeckError::new("storeImage", format!("Could not download artwork: {error}"))
            })?;
        if response
            .content_length()
            .is_some_and(|length| length > 20 * 1024 * 1024)
        {
            return Err(DeckError::new(
                "storeImage",
                "Artwork is larger than 20 MiB.",
            ));
        }
        let bytes = response.bytes().await.map_err(|error| {
            DeckError::new("storeImage", format!("Could not read artwork: {error}"))
        })?;
        if bytes.len() > 20 * 1024 * 1024 {
            return Err(DeckError::new(
                "storeImage",
                "Artwork is larger than 20 MiB.",
            ));
        }
        write_atomic(&image_path, &bytes).await?;
        Ok(crate::art::Artwork::file_url(&image_path))
    }

    pub async fn resolve_cached_images(&self, urls: &[String]) -> HashMap<String, String> {
        let mut resolved = HashMap::new();
        for raw_url in urls {
            let Ok(url) = Url::parse(raw_url) else {
                continue;
            };
            let Ok(path) = self.image_path(&url) else {
                continue;
            };
            if self.cached_image(&path).await {
                resolved.insert(raw_url.clone(), crate::art::Artwork::file_url(&path));
            }
        }
        resolved
    }

    async fn fetch(&self, url: Url, ttl: Duration) -> Result<Value> {
        let key = hex::encode(Sha256::digest(url.as_str().as_bytes()));
        let cache_path = self.cache_dir.join(format!("{key}.json"));
        let cached = read_cache(&cache_path).await;
        if let Some(entry) = cached.as_ref() {
            if entry.cached_at.saturating_add(ttl.as_secs()) >= now_seconds() {
                return Ok(entry.data.clone());
            }
        }

        let response = match self.client.get(url).send().await {
            Ok(response) => response.error_for_status().map_err(|error| {
                DeckError::new("storeNetwork", format!("Store request failed: {error}"))
            }),
            Err(error) => Err(DeckError::new(
                "storeNetwork",
                format!("Store request failed: {error}"),
            )),
        };
        let response = match response {
            Ok(response) => response,
            Err(_) if cached.is_some() => return Ok(cached.unwrap().data),
            Err(error) => return Err(error),
        };
        let data = response.json::<Value>().await.map_err(|error| {
            DeckError::new(
                "storeResponse",
                format!("Store returned invalid data: {error}"),
            )
        })?;
        let entry = CachedResponse {
            cached_at: now_seconds(),
            data: data.clone(),
        };
        if let Err(error) = write_cache(&self.cache_dir, &cache_path, &entry).await {
            eprintln!("Console+: storing game catalog cache: {error}");
        }
        Ok(data)
    }

    pub async fn wishlist(&self) -> Result<Vec<String>> {
        match fs::read(&self.wishlist_path).await {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(DeckError::new("wishlist", error.to_string())),
        }
    }

    pub async fn toggle_wishlist(&self, app_id: &str) -> Result<Vec<String>> {
        if !valid_id(app_id) {
            return Err(DeckError::new("wishlist", "Invalid Steam app ID."));
        }
        let _guard = self.wishlist_write.lock().await;
        let mut ids = self.wishlist().await?;
        if let Some(index) = ids.iter().position(|id| id == app_id) {
            ids.remove(index);
        } else {
            ids.push(app_id.to_owned());
            ids.sort();
        }
        write_atomic(&self.wishlist_path, &serde_json::to_vec_pretty(&ids)?).await?;
        Ok(ids)
    }

    pub async fn open_store_url(&self, raw_url: &str) -> Result<()> {
        let url =
            Url::parse(raw_url).map_err(|_| DeckError::new("storeUrl", "Invalid store URL."))?;
        if url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(DeckError::new(
                "storeUrl",
                "Only secure public store URLs can be opened.",
            ));
        }
        Command::new("xdg-open")
            .arg(url.as_str())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|error| {
                DeckError::new("storeUrl", format!("Could not open the browser: {error}"))
            })
    }

    fn image_path(&self, url: &Url) -> Result<PathBuf> {
        let host = url.host_str().unwrap_or_default();
        let extension = Path::new(url.path())
            .extension()
            .and_then(|value| value.to_str())
            .filter(|extension| matches!(*extension, "jpg" | "jpeg" | "png" | "webp"))
            .ok_or_else(|| DeckError::new("storeImage", "Unsupported artwork format."))?;
        if url.scheme() != "https"
            || !(host == "steamstatic.com" || host.ends_with(".steamstatic.com"))
            || !url.path().contains("/steam/apps/")
        {
            return Err(DeckError::new(
                "storeImage",
                "Only Steam artwork can be cached.",
            ));
        }
        let filename = format!(
            "{}.{extension}",
            hex::encode(Sha256::digest(url.as_str().as_bytes()))
        );
        Ok(self.image_dir.join(filename))
    }

    async fn cached_image(&self, path: &Path) -> bool {
        fs::metadata(path)
            .await
            .ok()
            .and_then(|metadata| metadata.modified().ok())
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age < Duration::from_secs(6 * 60 * 60))
    }
}

fn api_url(base: &str, path: &str) -> Result<Url> {
    Url::parse(&format!("{base}{path}"))
        .map_err(|error| DeckError::new("storeUrl", error.to_string()))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 16 && id.bytes().all(|byte| byte.is_ascii_digit())
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

async fn read_cache(path: &Path) -> Option<CachedResponse> {
    let bytes = fs::read(path).await.ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(entry) => Some(entry),
        Err(error) => {
            eprintln!("Console+: invalid game catalog cache: {error}");
            None
        }
    }
}

async fn write_cache(directory: &Path, path: &Path, entry: &CachedResponse) -> std::io::Result<()> {
    fs::create_dir_all(directory).await?;
    write_atomic(
        path,
        &serde_json::to_vec(entry).map_err(std::io::Error::other)?,
    )
    .await
}

async fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| std::io::Error::other("Missing data directory."))?;
    fs::create_dir_all(directory).await?;
    let temporary = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    fs::write(&temporary, bytes).await?;
    if let Err(error) = fs::rename(&temporary, path).await {
        let _ = fs::remove_file(temporary).await;
        return Err(error);
    }
    Ok(())
}
