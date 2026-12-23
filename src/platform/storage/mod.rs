//! Files kept outside the database: in the data folder, or in one S3-compatible bucket that a
//! super admin sets (decision Q68). A caller records the `Place` a file went to, so a change of
//! setting never loses an old file.

pub mod api;
mod local;
mod s3;
mod sign;

use std::path::PathBuf;

use anyhow::Context;

use super::{settings, sql::Connection};
use crate::app::AppState;
use s3::Bucket;

/// Where one file is. The text is what a table stores: `local`, or the bucket's address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Local,
    Bucket(String),
}

const LOCAL: &str = "local";

impl Place {
    pub fn as_str(&self) -> &str {
        match self {
            Place::Local => LOCAL,
            Place::Bucket(address) => address,
        }
    }

    /// An address starts with `http`, so it is never `local`.
    pub fn parse(s: String) -> Self {
        if s == LOCAL {
            Place::Local
        } else {
            Place::Bucket(s)
        }
    }
}

/// The bucket's address and key. The secret is stored as entered, because Monita signs each
/// request with it. It never leaves the server, and `Debug` prints `(set)` in its place.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BucketSettings {
    /// An origin such as `https://s3.ap-southeast-3.amazonaws.com`, with no path.
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
}

impl std::fmt::Debug for BucketSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BucketSettings")
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("access_key", &self.access_key)
            .field("secret_key", &"(set)")
            .finish()
    }
}

impl BucketSettings {
    /// What tells one bucket from another.
    pub fn address(&self) -> String {
        format!("{}/{}", self.endpoint, self.bucket)
    }
}

/// Where new files go, and every bucket used so far, so the files in an old one still open.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StorageSettings {
    /// The address of the bucket in use; `None` is the data folder.
    in_use: Option<String>,
    /// One for each address, the one saved last at the end.
    buckets: Vec<BucketSettings>,
}

impl StorageSettings {
    pub fn place(&self) -> Place {
        self.in_use.clone().map_or(Place::Local, Place::Bucket)
    }

    pub fn bucket(&self, address: &str) -> Option<&BucketSettings> {
        self.buckets.iter().find(|b| b.address() == address)
    }

    /// The bucket saved last, in use or not.
    pub fn latest(&self) -> Option<&BucketSettings> {
        self.buckets.last()
    }

    pub fn use_local(mut self) -> Self {
        self.in_use = None;
        self
    }

    /// Uses the bucket. Its new key replaces the one saved for the same address.
    pub fn use_bucket(mut self, bucket: BucketSettings) -> Self {
        let address = bucket.address();
        self.buckets.retain(|b| b.address() != address);
        self.buckets.push(bucket);
        self.in_use = Some(address);
        self
    }
}

/// The folder of ticket images, in the data folder and in the bucket.
pub const IMAGES: &str = "ticket-images";

const KEY: &str = "storage";

/// The saved setting; the data folder until an admin saves one.
pub async fn saved(c: &Connection) -> anyhow::Result<StorageSettings> {
    Ok(match settings::get_raw(c, KEY).await? {
        Some(v) => serde_json::from_str(&v)?,
        None => StorageSettings::default(),
    })
}

pub async fn save(c: &Connection, s: &StorageSettings) -> anyhow::Result<()> {
    settings::set_raw(c, KEY, &serde_json::to_string(s)?).await
}

/// The stores as they are set now. A key is a relative path such as `ticket-images/abc.png`, made
/// by Monita from letters, digits, `-`, `.` and `/`, and names the same file in either place.
pub struct Storage {
    settings: StorageSettings,
    folder: PathBuf,
    http: reqwest::Client,
}

/// The folder that holds the database, which the service may write.
pub fn data_folder(state: &AppState) -> PathBuf {
    match state.config.db_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Deletes every ticket image in the data folder, for reset-state, which drops the rows.
pub fn clear_images(state: &AppState) -> std::io::Result<()> {
    match std::fs::remove_dir_all(data_folder(state).join(IMAGES)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

impl Storage {
    pub async fn open(state: &AppState) -> anyhow::Result<Self> {
        Ok(Self {
            settings: saved(&state.db.read().await?).await?,
            folder: data_folder(state),
            http: state.http.webhook().clone(),
        })
    }

    /// Where `put` saves a new file.
    pub fn place(&self) -> Place {
        self.settings.place()
    }

    pub async fn put(&self, key: &str, mime: &str, data: Vec<u8>) -> anyhow::Result<()> {
        match self.place() {
            Place::Local => local::put(self.folder.join(key), data).await,
            Place::Bucket(address) => self.bucket(&address)?.put(key, mime, data).await,
        }
    }

    /// `None` when the file is gone.
    pub async fn get(&self, place: &Place, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match place {
            Place::Local => local::get(self.folder.join(key)).await,
            Place::Bucket(address) => self.bucket(address)?.get(key).await,
        }
    }

    /// A file that is already gone counts as deleted.
    pub async fn delete(&self, place: &Place, key: &str) -> anyhow::Result<()> {
        match place {
            Place::Local => local::delete(self.folder.join(key)).await,
            Place::Bucket(address) => self.bucket(address)?.delete(key).await,
        }
    }

    fn bucket(&self, address: &str) -> anyhow::Result<Bucket<'_>> {
        let settings = self
            .settings
            .bucket(address)
            .with_context(|| format!("no key is saved for the bucket {address}"))?;
        Ok(Bucket::new(&self.http, settings))
    }
}
