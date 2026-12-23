//! Images on tickets (docs/decisions/2026-12-23-ticket-images.md). An image is saved before its
//! ticket is written, because no transaction stays open across a network call. Its row is then
//! pending, attached to a ticket, or, once an hour old with no ticket, an orphan that `sweep`
//! deletes.

mod store;

use anyhow::Context;
use tokio::sync::Semaphore;

use crate::{
    app::AppState,
    platform::{
        caps,
        lossless::{self, PictureError},
        now, settings,
        sql::Connection,
        storage::{self, Storage},
        time, token,
    },
};

pub use store::{ImageRow, attach, list};

/// How long a pending image waits for its ticket. A form takes seconds.
const PENDING_S: i64 = 3_600;

/// Unpacking a large PNG takes about 100 MB, so one image is compressed at a time (Q67).
static COMPRESSING: Semaphore = Semaphore::const_new(1);

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error(transparent)]
    Refused(#[from] PictureError),
    /// The folder or the bucket did not take the file.
    #[error("the image could not be saved")]
    NotSaved(#[source] anyhow::Error),
    /// The reporter or the project sent as many images today as its tickets could hold.
    #[error("the daily limit of images is reached")]
    DailyCap,
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Compresses one image and saves it with no ticket yet. Returns its row's id. `ref_id` is the
/// reporter's; the team's images have none and no cap.
pub async fn add(state: &AppState, ref_id: Option<i64>, data: Vec<u8>) -> Result<i64, ImageError> {
    let turn = COMPRESSING.acquire().await.context("compression closed")?;
    // The turn moves into the thread: a client that hangs up drops this future, not the work.
    let picture = tokio::task::spawn_blocking(move || {
        let _turn = turn;
        lossless::compress(&data)
    })
    .await
    .context("compression stopped")??;
    let storage = Storage::open(state).await?;
    let key = format!(
        "{}/{}.{}",
        storage::IMAGES,
        token::random_token(),
        picture.ext
    );
    // The row comes first: a file that no row names could never be cleaned up.
    let id = state
        .db
        .write(async |c| {
            let at = now();
            if let Some(r) = ref_id
                && !has_room(c, r, at).await?
            {
                return Ok(None);
            }
            store::insert(c, &key, storage.place(), ref_id, &picture, at)
                .await
                .map(Some)
        })
        .await?
        .ok_or(ImageError::DailyCap)?;
    storage
        .put(&key, picture.mime, picture.data)
        .await
        .map_err(ImageError::NotSaved)?;
    Ok(id)
}

/// Whether the ref ID may save one more image today: the ticket caps times the images of a ticket.
/// Images count when they are saved, so a form that never becomes a ticket cannot fill the disk.
async fn has_room(c: &Connection, ref_id: i64, at: i64) -> anyhow::Result<bool> {
    let today = time::day_start(at);
    let per_ticket = caps::IMAGES_PER_TICKET as i64;
    let per_ref = settings::get(c, "tickets_per_ref_per_day").await? * per_ticket;
    let per_project = settings::get(c, "tickets_per_project_per_day").await? * per_ticket;
    Ok(
        store::count_since_for_ref(c, ref_id, today).await? < per_ref
            && store::count_since_for_project(c, ref_id, today).await? < per_project,
    )
}

/// One image of a ticket: its type and its bytes. `None` when the ticket has no such image, or
/// its file is gone.
pub async fn open(
    state: &AppState,
    project_id: i64,
    number: i64,
    id: i64,
) -> anyhow::Result<Option<(String, Vec<u8>)>> {
    let Some(file) = store::file(&state.db.read().await?, project_id, number, id).await? else {
        return Ok(None);
    };
    let data = Storage::open(state)
        .await?
        .get(file.place, &file.key)
        .await?;
    if data.is_none() {
        tracing::warn!(key = file.key, "a ticket's image is missing from storage");
    }
    Ok(data.map(|d| (file.mime, d)))
}

/// Deletes the images that no ticket took, and those of deleted projects. A store that does not
/// answer stops the job, which then runs again in ten minutes.
pub async fn sweep(state: &AppState, at: i64) -> anyhow::Result<()> {
    let storage = Storage::open(state).await?;
    loop {
        let batch = store::orphans(&state.db.read().await?, at - PENDING_S).await?;
        for file in &batch {
            storage.delete(file.place, &file.key).await?;
            state
                .db
                .write(async |c| store::delete(c, &file.key).await)
                .await?;
        }
        if (batch.len() as i64) < caps::JOB_BATCH {
            return Ok(());
        }
    }
}
