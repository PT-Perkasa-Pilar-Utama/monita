//! maintenance module: planned work on a project (v1.1 decision Q18, issue #11).
//! While a window is active, a failure of a covered monitor or heartbeat opens no incident and
//! sends no alert; `incidents::observe` asks `covers`. The state follows from the times:
//!
//! | State     | While                   | Leaves by                          | Actor                 |
//! |-----------|-------------------------|------------------------------------|-----------------------|
//! | scheduled | now < starts_at         | time; Delete                       | tech lead, super admin|
//! | active    | starts_at <= now < ends | time; End now (ends_at = now)      | tech lead, super admin|
//! | ended     | ends_at <= now          | never (terminal, read only)        | none                  |
//!
//! Edit (Q50) keeps the state unless the new times change it, and the state is read again inside
//! the write. A scheduled window changes every field. An active one changes its title, message and
//! end only: checks already stored in it carry `in_window`, so its start and items stay. An ended
//! window refuses an edit.

pub mod api;
mod form;
mod store;

use form::{validate, validate_active};

use crate::platform::sql::Connection;
use serde::{Deserialize, Serialize};

use crate::{
    incidents::{ItemRef, SourceKind},
    platform::{caps, db::Db},
};

pub use store::Window;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Scheduled,
    Active,
    Ended,
}

pub fn state(starts_at: i64, ends_at: i64, now: i64) -> State {
    if now < starts_at {
        State::Scheduled
    } else if now < ends_at {
        State::Active
    } else {
        State::Ended
    }
}

/// The form. `items` are `kind:id` values, as on the manual incident form.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct WindowInput {
    pub title: String,
    pub message: String,
    pub starts_at: Option<i64>,
    pub ends_at: Option<i64>,
    pub items: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum MaintenanceError {
    /// Every bad field of the form, in the form's order.
    #[error("{}", .0.first().map_or("Fix the fields marked below.", |f| f.1))]
    Invalid(Vec<(&'static str, &'static str)>),
    #[error(
        "{} windows are scheduled or active, which is the limit, so delete or end one first.",
        caps::OPEN_WINDOWS_PER_PROJECT
    )]
    Full,
    #[error("This window has started, so end it instead.")]
    Started,
    #[error("Only an active window can end now.")]
    NotActive,
    #[error("This window has ended, so it stays as a record.")]
    Ended,
    #[error("This window does not exist.")]
    NotFound,
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// A checked edit: title, message, start, end, and the new items (None keeps them).
type Edit = (String, String, i64, i64, Option<Vec<ItemRef>>);

/// Checks an edit of window `id` against its state at `now` on the caller's connection.
fn check_edit(
    c: &Connection,
    project_id: i64,
    id: i64,
    f: &WindowInput,
    now: i64,
) -> Result<Edit, MaintenanceError> {
    let Some((s, e)) = store::times(c, project_id, id)? else {
        return Err(MaintenanceError::NotFound);
    };
    match state(s, e, now) {
        State::Ended => Err(MaintenanceError::Ended),
        State::Active => {
            let (title, message, end) = validate_active(f, s, now)?;
            Ok((title, message, s, end, None))
        }
        State::Scheduled => {
            let names = crate::checks::source_names(c, project_id)?;
            let (title, message, s, e, items) = validate(f, &names, now)?;
            Ok((title, message, s, e, Some(items)))
        }
    }
}

/// Edits a window (Q50). Checked on a read connection first, so a refused form never takes the
/// writer, then again inside the write, where a scheduled window may have started meanwhile.
pub async fn update(
    db: &Db,
    project_id: i64,
    id: i64,
    f: &WindowInput,
    now: i64,
) -> Result<(), MaintenanceError> {
    check_edit(&db.read()?, project_id, id, f, now)?;
    db.write(|c| match check_edit(c, project_id, id, f, now) {
        Ok((title, message, s, e, items)) => {
            store::update(c, id, &title, &message, s, e, items.as_deref())?;
            Ok(Ok(()))
        }
        Err(err) => Ok(Err(err)),
    })
    .await?
}

/// One window of the project, or None.
pub fn one(db: &Db, project_id: i64, id: i64) -> anyhow::Result<Option<Window>> {
    store::one(&db.read()?, project_id, id)
}

/// Plans a window. The form is checked on a read connection first, so a refused form never takes
/// the writer; the items are read again inside the write, so a source deleted meanwhile is skipped.
pub async fn create(
    db: &Db,
    project_id: i64,
    f: &WindowInput,
    now: i64,
) -> Result<i64, MaintenanceError> {
    let read = db.read()?;
    validate(f, &crate::checks::source_names(&read, project_id)?, now)?;
    if store::open_count(&read, project_id, now)? >= caps::OPEN_WINDOWS_PER_PROJECT {
        return Err(MaintenanceError::Full);
    }
    drop(read);
    db.write(|c| {
        if store::open_count(c, project_id, now)? >= caps::OPEN_WINDOWS_PER_PROJECT {
            return Ok(Err(MaintenanceError::Full));
        }
        match validate(f, &crate::checks::source_names(c, project_id)?, now) {
            Ok((title, message, s, e, items)) => Ok(Ok(store::insert(
                c, project_id, &title, &message, s, e, &items, now,
            )?)),
            Err(err) => Ok(Err(err)),
        }
    })
    .await?
}

/// Deletes a scheduled window. An active one ends instead; an ended one stays as a record.
pub async fn delete(db: &Db, project_id: i64, id: i64, now: i64) -> Result<(), MaintenanceError> {
    db.write(|c| {
        let Some((s, e)) = store::times(c, project_id, id)? else {
            return Ok(Err(MaintenanceError::NotFound));
        };
        if state(s, e, now) != State::Scheduled {
            return Ok(Err(MaintenanceError::Started));
        }
        store::delete(c, id)?;
        Ok(Ok(()))
    })
    .await?
}

/// End now: an active window's end becomes `now`, so the next failure opens an incident.
pub async fn end_now(db: &Db, project_id: i64, id: i64, now: i64) -> Result<(), MaintenanceError> {
    db.write(|c| {
        let Some((s, e)) = store::times(c, project_id, id)? else {
            return Ok(Err(MaintenanceError::NotFound));
        };
        if state(s, e, now) != State::Active {
            return Ok(Err(MaintenanceError::NotActive));
        }
        store::set_end(c, id, now)?;
        Ok(Ok(()))
    })
    .await?
}

/// What a page of windows shows: a title search, one state or every state, and the order of
/// their starts.
#[derive(Debug, Default)]
pub struct Filter {
    pub q: String,
    pub state: Option<State>,
    pub oldest: bool,
    /// The start of the first day and the end of the last: a window shows when it overlaps them.
    pub from: Option<i64>,
    pub to: Option<i64>,
}

impl State {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "scheduled" => Some(Self::Scheduled),
            "active" => Some(Self::Active),
            "ended" => Some(Self::Ended),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::Active => "active",
            Self::Ended => "ended",
        }
    }
}

/// One page of the windows that match `f`, and how many match in all.
pub fn page(
    db: &Db,
    project_id: i64,
    page: i64,
    f: &Filter,
    now: i64,
) -> anyhow::Result<(Vec<Window>, i64)> {
    let c = db.read()?;
    let offset = (page.max(1) - 1).saturating_mul(caps::WINDOWS_PAGE);
    let state = f.state.map_or("", State::as_str);
    Ok((
        store::page(
            &c,
            project_id,
            &f.q,
            state,
            now,
            (f.from, f.to),
            f.oldest,
            caps::WINDOWS_PAGE,
            offset,
        )?,
        store::count(&c, project_id, &f.q, state, now, (f.from, f.to))?,
    ))
}

/// The end of the latest-ending active window that covers the source, on the caller's
/// connection, or None. `incidents::observe` calls it before it opens an incident.
pub fn covers(c: &Connection, kind: SourceKind, id: i64, at: i64) -> anyhow::Result<Option<i64>> {
    store::covers(c, kind, id, at)
}

/// The active window that covers one source and ends last, for its page's stamp, or None.
pub fn covering(
    db: &Db,
    project_id: i64,
    kind: SourceKind,
    id: i64,
    at: i64,
) -> anyhow::Result<Option<Window>> {
    let windows = store::active(&db.read()?, project_id, at)?;
    Ok(windows
        .into_iter()
        .filter(|w| w.items.iter().any(|i| i.kind == kind && i.id == id))
        .max_by_key(|w| w.ends_at))
}

/// The windows over one source in `[from, to)`, for its chart: (starts_at, ends_at, title).
pub fn spans(
    c: &Connection,
    kind: SourceKind,
    id: i64,
    from: i64,
    to: i64,
) -> anyhow::Result<Vec<(i64, i64, String)>> {
    store::spans(c, kind, id, from, to)
}

/// Every monitor and heartbeat an active window covers, for the list rows' tape. An open incident
/// outranks a window in the state, so a covered row can still read Down.
pub fn covered(
    db: &Db,
    project_id: i64,
    at: i64,
) -> anyhow::Result<std::collections::HashSet<(SourceKind, i64)>> {
    let windows = store::active(&db.read()?, project_id, at)?;
    Ok(windows
        .into_iter()
        .flat_map(|w| w.items)
        .map(|i| (i.kind, i.id))
        .collect())
}

/// The project's active windows with their items, at most `caps::OPEN_WINDOWS_PER_PROJECT`.
pub fn active(c: &Connection, project_id: i64, at: i64) -> anyhow::Result<Vec<Window>> {
    store::active(c, project_id, at)
}

#[cfg(test)]
mod tests;
