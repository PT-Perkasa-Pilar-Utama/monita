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

/// Kept free for the database. A full disk stops Monita from storing checks and incidents, so it
/// refuses an image first.
const KEEP_FREE: u64 = 1024 * 1024 * 1024;

/// The bytes that this user may still write in `dir`; `None` where the system does not say.
#[cfg(unix)]
fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let dir = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `dir` ends with a NUL and `s` has room for the answer, which is read only after a
    // call that says it wrote one.
    let s = unsafe {
        if libc::statvfs(dir.as_ptr(), s.as_mut_ptr()) != 0 {
            return None;
        }
        s.assume_init()
    };
    // The two fields have other widths on other systems.
    #[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
    Some((s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

#[cfg(not(unix))]
fn free_bytes(_: &Path) -> Option<u64> {
    None
}

/// True when `len` more bytes leave `KEEP_FREE`, or the system does not say.
fn fits(free: Option<u64>, len: usize) -> bool {
    free.is_none_or(|free| free >= KEEP_FREE.saturating_add(len as u64))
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
                if !fits(free_bytes(dir), data.len()) {
                    return Err(std::io::Error::new(
                        ErrorKind::StorageFull,
                        "less than 1 GB would stay free on this disk",
                    ));
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_leaves_a_gigabyte_free() {
        assert!(fits(Some(KEEP_FREE + 10), 10));
        assert!(!fits(Some(KEEP_FREE + 9), 10));
        assert!(!fits(Some(0), 0));
        assert!(fits(None, 10), "Windows does not say");
    }

    #[cfg(unix)]
    #[test]
    fn the_system_says_how_much_is_free() {
        assert!(free_bytes(Path::new("/")).is_some());
        assert_eq!(free_bytes(Path::new("/no/such/folder")), None);
    }
}
