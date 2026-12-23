//! Files in the data folder, readable by the service user alone (SEC-18).

use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::Context;

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    tokio::task::spawn_blocking(f).await?
}

fn partial(path: &Path) -> PathBuf {
    path.with_extension("partial")
}

/// Writes a file beside the target and renames it, so a stopped process never leaves half a file
/// under the real name.
pub async fn put(path: PathBuf, data: Vec<u8>) -> anyhow::Result<()> {
    blocking(move || {
        let write = || -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
                crate::platform::restrict(dir, 0o700)?;
            }
            let partial = partial(&path);
            std::fs::write(&partial, &data)?;
            crate::platform::restrict(&partial, 0o600)?;
            std::fs::rename(&partial, &path)
        };
        write().with_context(|| format!("could not write {}", path.display()))
    })
    .await
}

pub async fn get(path: PathBuf) -> anyhow::Result<Option<Vec<u8>>> {
    blocking(move || match std::fs::read(&path) {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("could not read {}", path.display())),
    })
    .await
}

pub async fn delete(path: PathBuf) -> anyhow::Result<()> {
    blocking(move || {
        // A process that stopped inside `put` leaves the partial file.
        for file in [partial(&path), path] {
            match std::fs::remove_file(&file) {
                Err(e) if e.kind() != ErrorKind::NotFound => {
                    return Err(e).with_context(|| format!("could not delete {}", file.display()));
                }
                _ => {}
            }
        }
        Ok(())
    })
    .await
}
