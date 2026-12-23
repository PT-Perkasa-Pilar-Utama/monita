//! SQL for ticket_images.

use crate::platform::{
    caps,
    db::{query_all, query_i64},
    lossless::Picture,
    sql::{Connection, Result as SqlResult, Row},
    storage::Place,
};

/// An image as the ticket's page lists it. Its bytes have their own route.
#[derive(serde::Serialize)]
pub struct ImageRow {
    pub id: i64,
    pub width: i64,
    pub height: i64,
}

/// Where an image's bytes are.
pub struct File {
    pub key: String,
    pub place: Place,
    pub mime: String,
}

pub async fn insert(
    c: &Connection,
    key: &str,
    place: &Place,
    ref_id: Option<i64>,
    p: &Picture,
    at: i64,
) -> anyhow::Result<i64> {
    c.execute(
        "INSERT INTO ticket_images (key, place, ref_id, mime, width, height, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        (key, place.as_str(), ref_id, p.mime, i64::from(p.width), i64::from(p.height), at),
    )
    .await?;
    Ok(c.last_insert_rowid())
}

pub async fn count_since_for_ref(c: &Connection, ref_id: i64, since: i64) -> anyhow::Result<i64> {
    Ok(query_i64(
        c,
        "SELECT count(*) FROM ticket_images WHERE ref_id = ?1 AND created_at >= ?2",
        (ref_id, since),
    )
    .await?
    .unwrap_or(0))
}

/// Over every ref ID of the project that `ref_id` belongs to.
pub async fn count_since_for_project(
    c: &Connection,
    ref_id: i64,
    since: i64,
) -> anyhow::Result<i64> {
    Ok(query_i64(
        c,
        "SELECT count(*) FROM ticket_images i JOIN ref_ids r ON r.id = i.ref_id WHERE r.project_id = (SELECT project_id FROM ref_ids WHERE id = ?1) AND i.created_at >= ?2",
        (ref_id, since),
    )
    .await?
    .unwrap_or(0))
}

/// Gives pending images to a ticket, in the transaction that writes it. An image that is gone,
/// already taken or sent with another ref ID fails the whole write, so a ticket never loses one
/// without saying so.
pub async fn attach(
    c: &Connection,
    ticket_id: i64,
    ref_id: Option<i64>,
    images: &[i64],
    saved_after: i64,
) -> anyhow::Result<()> {
    for id in images {
        let n = c
            .execute(
                "UPDATE ticket_images SET ticket_id = ?1 WHERE id = ?2 AND ticket_id IS NULL AND created_at >= ?3 AND ref_id IS ?4",
                (ticket_id, *id, saved_after, ref_id),
            )
            .await?;
        anyhow::ensure!(n == 1, "image {id} is not waiting for a ticket");
    }
    Ok(())
}

/// A ticket's images in the order they were sent.
pub async fn list(c: &Connection, project_id: i64, number: i64) -> anyhow::Result<Vec<ImageRow>> {
    query_all(
        c,
        "SELECT i.id, i.width, i.height FROM ticket_images i JOIN tickets t ON t.id = i.ticket_id WHERE t.project_id = ?1 AND t.number = ?2 ORDER BY i.id LIMIT ?3",
        (project_id, number, caps::IMAGES_PER_TICKET as i64),
        |r| Ok(ImageRow { id: r.get(0)?, width: r.get(1)?, height: r.get(2)? }),
    )
    .await
}

/// `key`, `place` and `mime`, from column `first` on.
fn file(r: &Row, first: usize) -> SqlResult<File> {
    let place: String = r.get(first + 1)?;
    Ok(File {
        key: r.get(first)?,
        place: Place::parse(place),
        mime: r.get(first + 2)?,
    })
}

pub async fn find(
    c: &Connection,
    project_id: i64,
    number: i64,
    id: i64,
) -> anyhow::Result<Option<File>> {
    Ok(query_all(
        c,
        "SELECT i.key, i.place, i.mime FROM ticket_images i JOIN tickets t ON t.id = i.ticket_id WHERE i.id = ?1 AND t.project_id = ?2 AND t.number = ?3",
        (id, project_id, number),
        |r| file(r, 0),
    )
    .await?
    .pop())
}

/// One batch of images with no ticket, made before `before`, by id from `after` on.
pub async fn orphans(c: &Connection, before: i64, after: i64) -> anyhow::Result<Vec<(i64, File)>> {
    query_all(
        c,
        "SELECT id, key, place, mime FROM ticket_images WHERE ticket_id IS NULL AND created_at < ?1 AND id > ?2 ORDER BY id LIMIT ?3",
        (before, after, caps::JOB_BATCH),
        |r| Ok((r.get(0)?, file(r, 1)?)),
    )
    .await
}

pub async fn delete(c: &Connection, id: i64) -> anyhow::Result<()> {
    c.execute("DELETE FROM ticket_images WHERE id = ?1", [id])
        .await?;
    Ok(())
}
