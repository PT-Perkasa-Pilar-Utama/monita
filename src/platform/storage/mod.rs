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

/// Where one file is. The text is what a table stores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Local,
    Bucket,
}

impl Place {
    pub fn as_str(self) -> &'static str {
        match self {
            Place::Local => "local",
            Place::Bucket => "bucket",
        }
    }

    pub fn parse(s: &str) -> anyhow::Result<Self> {
        match s {
            "local" => Ok(Place::Local),
            "bucket" => Ok(Place::Bucket),
            other => anyhow::bail!("unknown storage place {other:?}"),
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

/// Where new files go.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "place", rename_all = "lowercase")]
pub enum StorageSettings {
    /// `earlier` is the bucket used before. The files in it still open through it.
    Local {
        earlier: Option<BucketSettings>,
    },
    Bucket {
        bucket: BucketSettings,
    },
}

impl StorageSettings {
    pub fn place(&self) -> Place {
        match self {
            StorageSettings::Local { .. } => Place::Local,
            StorageSettings::Bucket { .. } => Place::Bucket,
        }
    }

    pub fn bucket(&self) -> Option<&BucketSettings> {
        match self {
            StorageSettings::Local { earlier } => earlier.as_ref(),
            StorageSettings::Bucket { bucket } => Some(bucket),
        }
    }
}

/// The folder of ticket images, in the data folder and in the bucket.
pub const IMAGES: &str = "ticket-images";

const KEY: &str = "storage";

/// The saved setting; the data folder until an admin saves one.
pub async fn saved(c: &Connection) -> anyhow::Result<StorageSettings> {
    Ok(match settings::get_raw(c, KEY).await? {
        Some(v) => serde_json::from_str(&v)?,
        None => StorageSettings::Local { earlier: None },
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
            Place::Bucket => self.bucket()?.put(key, mime, data).await,
        }
    }

    /// `None` when the file is gone.
    pub async fn get(&self, place: Place, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match place {
            Place::Local => local::get(self.folder.join(key)).await,
            Place::Bucket => self.bucket()?.get(key).await,
        }
    }

    /// A file that is already gone counts as deleted.
    pub async fn delete(&self, place: Place, key: &str) -> anyhow::Result<()> {
        match place {
            Place::Local => local::delete(self.folder.join(key)).await,
            Place::Bucket => self.bucket()?.delete(key).await,
        }
    }

    fn bucket(&self) -> anyhow::Result<Bucket<'_>> {
        let settings = self
            .settings
            .bucket()
            .context("the file is in a bucket, but no bucket is set")?;
        Ok(Bucket::new(&self.http, settings))
    }
}
