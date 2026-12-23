//! Filing a ticket: its fields, the ref ID and the daily caps, then the write. A form with images
//! asks for the same checks before it keeps the first image.

use super::{STAGES, TicketError, store};
use crate::platform::{db::Db, now, settings, sql::Connection, token};

pub struct NewTicket {
    pub title: String,
    pub description: String,
    pub page_url: Option<String>,
    /// Images already saved, which wait for this ticket (`images::add`).
    pub images: Vec<i64>,
}

impl NewTicket {
    /// Every bad field at once, so a form can mark them all.
    pub fn validate(&self) -> Result<(), TicketError> {
        let mut bad = Vec::new();
        if !(3..=120).contains(&self.title.trim().chars().count()) {
            bad.push(("title", "The title needs 3 to 120 characters."));
        }
        if !(1..=10_000).contains(&self.description.trim().chars().count()) {
            bad.push((
                "description",
                "The description needs 1 to 10 000 characters.",
            ));
        }
        if self
            .page_url
            .as_ref()
            .is_some_and(|u| !crate::platform::valid_http_url(u))
        {
            bad.push((
                "page_url",
                "The page URL must start with http:// or https://.",
            ));
        }
        if bad.is_empty() {
            Ok(())
        } else {
            Err(TicketError::Invalid(bad))
        }
    }
}

pub struct Created {
    pub project_id: i64,
    pub number: i64,
    pub created_at: i64,
}

/// The report's own fields, the ref ID's among them, all at once.
fn check_fields(ref_raw: &str, t: &NewTicket) -> Result<(), TicketError> {
    if !ref_raw.trim().is_empty() {
        return t.validate();
    }
    let mut bad = vec![("ref_id", "Enter your ref ID.")];
    if let Err(TicketError::Invalid(more)) = t.validate() {
        bad.extend(more);
    }
    Err(TicketError::Invalid(bad))
}

/// The ref ID when it may file one more ticket now. The ID comes before the daily caps, so a
/// revoked one never learns the volume.
async fn usable_ref(
    c: &Connection,
    only_project: Option<i64>,
    ref_raw: &str,
    now: i64,
) -> anyhow::Result<Result<store::RefRow, TicketError>> {
    let Some(r) = store::find_ref(c, &token::hash(ref_raw.trim())).await? else {
        return Ok(Err(TicketError::RefIdInvalid));
    };
    if r.revoked_at.is_some()
        || (r.single_use && r.used_at.is_some())
        || only_project.is_some_and(|p| p != r.project_id)
    {
        return Ok(Err(TicketError::RefIdInvalid));
    }
    let today = crate::platform::time::day_start(now);
    let per_ref = settings::get(c, "tickets_per_ref_per_day").await?;
    let per_project = settings::get(c, "tickets_per_project_per_day").await?;
    if store::count_since_for_ref(c, r.id, today).await? >= per_ref
        || store::count_since_for_project(c, r.project_id, today).await? >= per_project
    {
        return Ok(Err(TicketError::DailyCap));
    }
    Ok(Ok(r))
}

/// What `submit` would refuse, asked before the report's images are read. `submit` asks again.
/// Returns the ref ID's own id, which its images count against.
pub async fn check_report(
    db: &Db,
    only_project: Option<i64>,
    ref_raw: &str,
    t: &NewTicket,
) -> Result<i64, TicketError> {
    check_fields(ref_raw, t)?;
    usable_ref(&db.read().await?, only_project, ref_raw, now())
        .await?
        .map(|r| r.id)
}

/// US-24. Order of checks: fields, then the ref ID (and, from a project's own form, that it
/// belongs to that project), then the daily caps.
/// One transaction: caps, numbering, insert, the single-use mark and the ticket webhook.
pub async fn submit(
    db: &Db,
    base_url: &str,
    only_project: Option<i64>,
    ref_raw: &str,
    t: &NewTicket,
) -> Result<Created, TicketError> {
    check_fields(ref_raw, t)?;
    let now = now();
    db.write(async |c| {
        let r = match usable_ref(c, only_project, ref_raw, now).await? {
            Ok(r) => r,
            Err(e) => return Ok(Err(e)),
        };
        let number =
            store::insert_ticket(c, r.project_id, store::Filer::Ref(r.id), "triage", t, now)
                .await?;
        if r.single_use {
            store::use_ref(c, r.id, now).await?;
        }
        crate::notify::send_ticket(c, r.project_id, number, t.title.trim(), base_url).await?;
        Ok(Ok(Created {
            project_id: r.project_id,
            number,
            created_at: now,
        }))
    })
    .await?
}

/// What `file` refuses, also asked before the ticket's images are read.
pub fn check_filing(stage: &str, t: &NewTicket) -> Result<(), TicketError> {
    t.validate()?;
    if !STAGES[..3].contains(&stage) {
        return Err(TicketError::Invalid(vec![(
            "stage",
            "Pick Triage, Backlog or In progress.",
        )]));
    }
    Ok(())
}

/// A team member files a ticket in any column but Done. No caps and no webhook: those guard
/// against reporter traffic, and the team already knows. Returns the ticket's number.
pub async fn file(
    db: &Db,
    project_id: i64,
    user_id: i64,
    stage: &str,
    t: &NewTicket,
) -> Result<i64, TicketError> {
    check_filing(stage, t)?;
    let at = now();
    Ok(db
        .write(async |c| {
            store::insert_ticket(c, project_id, store::Filer::Member(user_id), stage, t, at).await
        })
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(title: &str, desc: &str, url: Option<&str>) -> NewTicket {
        NewTicket {
            title: title.into(),
            description: desc.into(),
            page_url: url.map(str::to_owned),
            images: Vec::new(),
        }
    }

    #[test]
    fn validation_limits() {
        assert!(
            t("Checkout broken", "Nothing happens", None)
                .validate()
                .is_ok()
        );
        assert!(t("ab", "x", None).validate().is_err());
        assert!(t("Fine title", " ", None).validate().is_err());
        assert!(
            t("Fine title", "x", Some("javascript:alert(1)"))
                .validate()
                .is_err()
        );
        assert!(
            t("Fine title", "x", Some("https://shop.example/cart"))
                .validate()
                .is_ok()
        );
    }
}
