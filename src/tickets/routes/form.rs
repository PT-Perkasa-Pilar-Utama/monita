//! The ticket form as the three filing routes read it: JSON, or `multipart/form-data` when it
//! carries images. The images come last, so every other field and the ref ID are checked before a
//! byte of an image is kept.

use std::time::Duration;

use axum::{
    body::Bytes,
    extract::{
        DefaultBodyLimit, FromRequest, Multipart, Request,
        multipart::{Field, MultipartError},
    },
};

use super::{
    gate::{Gate, Stop},
    *,
};
use crate::{
    app::MAX_BODY,
    platform::caps,
    tickets::images::{self, ImageError},
};

/// The images at their cap, and the fields. The sample nginx config lets the same through.
const MAX_FORM: usize = 16 * 1024 * 1024;
const _: () = assert!(caps::TICKET_IMAGE_BYTES + 4 * AROUND + MAX_BODY < MAX_FORM);
const TOO_MUCH: &str = "The images of a ticket must be 15 MB or less together.";
/// What comes with a part besides its content: its headers and the line between parts.
const AROUND: usize = 64 * 1024;
/// How long one part may take to arrive: 10 MB at 0.7 Mbit/s.
const ARRIVE: Duration = Duration::from_secs(120);
/// How long a refused form may go on sending before its answer goes out.
const DRAIN: Duration = Duration::from_secs(60);

/// Every field of the three forms. A route reads the ones it asks for.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct TicketForm {
    pub ref_id: String,
    pub title: String,
    pub description: String,
    pub page_url: Option<String>,
    pub stage: String,
    #[serde(skip)]
    images: Vec<i64>,
}

impl TicketForm {
    pub fn ticket(&self) -> NewTicket {
        NewTicket {
            title: self.title.clone(),
            description: self.description.clone(),
            page_url: self
                .page_url
                .as_deref()
                .map(|u| u.trim().to_string())
                .filter(|u| !u.is_empty()),
            images: self.images.clone(),
        }
    }

    fn set(&mut self, name: &str, value: String) {
        match name {
            "ref_id" => self.ref_id = value,
            "title" => self.title = value,
            "description" => self.description = value,
            "page_url" => self.page_url = Some(value),
            "stage" => self.stage = value,
            // As in JSON, an unknown field does not count.
            _ => {}
        }
    }
}

/// Who files the ticket, which says what is checked before an image is kept.
pub(super) enum Filing {
    /// A ref ID, of this project when one is named.
    Reporter { project: Option<i64> },
    /// A signed-in member, whom the route has checked.
    Team,
}

pub(super) enum FormError {
    /// The body is not what the form sends.
    Unreadable(String),
    TooLarge,
    Ticket(TicketError),
}

impl From<TicketError> for FormError {
    fn from(e: TicketError) -> Self {
        FormError::Ticket(e)
    }
}

impl From<MultipartError> for FormError {
    fn from(e: MultipartError) -> Self {
        if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
            FormError::TooLarge
        } else {
            FormError::Unreadable(e.body_text())
        }
    }
}

impl From<FormError> for UiError {
    fn from(e: FormError) -> Self {
        match e {
            FormError::Unreadable(m) => {
                UiError::invalid(format!("The request body is not what this form sends: {m}"))
            }
            FormError::TooLarge => UiError::TooLarge,
            FormError::Ticket(e) => e.into(),
        }
    }
}

fn bad_images(message: impl Into<std::borrow::Cow<'static, str>>) -> FormError {
    FormError::Ticket(TicketError::Images(message.into()))
}

pub(super) async fn read(
    state: &AppState,
    filing: Filing,
    req: Request,
) -> Result<TicketForm, FormError> {
    let multipart = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("multipart/form-data"));
    if !multipart {
        // The router's own body cap applies here.
        let body = Bytes::from_request(req, state).await.map_err(|e| {
            if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
                FormError::TooLarge
            } else {
                FormError::Unreadable(e.body_text())
            }
        })?;
        return serde_json::from_slice(&body).map_err(|e| FormError::Unreadable(e.to_string()));
    }
    let (parts, body) = req.into_parts();
    let (gate, body) = Gate::new(body, MAX_FORM);
    let mut req = Request::from_parts(parts, body);
    DefaultBodyLimit::disable().apply(&mut req);
    let mut parts = Multipart::from_request(req, state)
        .await
        .map_err(|e| FormError::Unreadable(e.body_text()))?;
    let form = read_parts(state, filing, &gate, &mut parts).await;
    if form.is_err() {
        // A browser that is still sending when the answer comes shows a network error instead of
        // the answer, so the rest is read and dropped.
        gate.discard();
        let rest = async { while let Ok(Some(_)) = parts.next_field().await {} };
        let _ = tokio::time::timeout(DRAIN, rest).await;
    }
    form
}

fn stopped(stop: Stop) -> FormError {
    match stop {
        Stop::Full => FormError::TooLarge,
        Stop::Late => bad_images("The images took too long to arrive, so try again."),
    }
}

async fn read_parts(
    state: &AppState,
    filing: Filing,
    gate: &Gate,
    parts: &mut Multipart,
) -> Result<TicketForm, FormError> {
    let mut form = TicketForm::default();
    let mut text = 0;
    // Blank ones count too, or a sender could hold its turn with them for as long as it likes.
    let mut image_parts = 0;
    let mut image_bytes = 0;
    // The reporter's ref ID, whose turn lasts until the form is read.
    let mut sending = None;
    while let Some(mut part) = gate
        .read(AROUND, ARRIVE, parts.next_field())
        .await
        .map_err(stopped)??
    {
        let name = part.name().unwrap_or_default().to_string();
        if name != "images" {
            // The ref ID that was checked is the one the ticket is filed under.
            if image_parts > 0 {
                return Err(bad_images("Send the images after every other field."));
            }
            let room = MAX_BODY - text;
            let value = gate
                .read(room + AROUND, ARRIVE, bytes(&mut part, room))
                .await
                .map_err(stopped)??
                .ok_or(FormError::TooLarge)?;
            text += value.len();
            let value = String::from_utf8(value)
                .map_err(|_| FormError::Unreadable(format!("{name} is not UTF-8 text")))?;
            form.set(&name, value);
            continue;
        }
        image_parts += 1;
        if image_parts > caps::IMAGES_PER_TICKET {
            return Err(bad_images("A ticket takes up to 4 images."));
        }
        if image_parts == 1
            && let Some(ref_id) = check(state, &filing, &form).await?
        {
            let turn = state.image_turns.start(ref_id).ok_or_else(|| {
                bad_images("Another report with this ref ID is still sending its images, so try again in a moment.")
            })?;
            sending = Some(turn);
        }
        let turns = match filing {
            Filing::Reporter { .. } => &state.image_turns.reports,
            Filing::Team => &state.image_turns.team,
        };
        let _turn = turns
            .acquire()
            .await
            .map_err(|e| TicketError::Other(e.into()))?;
        let image = gate
            .read(
                caps::IMAGE_BYTES + AROUND,
                ARRIVE,
                bytes(&mut part, caps::IMAGE_BYTES),
            )
            .await
            .map_err(|stop| match stop {
                // The form is at its limit, and only images take that much.
                Stop::Full => bad_images(TOO_MUCH),
                Stop::Late => stopped(stop),
            })??
            .ok_or_else(|| bad_images("Each image must be 10 MB or less."))?;
        // A browser sends an empty part for a file field left blank.
        if image.is_empty() {
            continue;
        }
        image_bytes += image.len();
        if image_bytes > caps::TICKET_IMAGE_BYTES {
            return Err(bad_images(TOO_MUCH));
        }
        let ref_id = sending.as_ref().map(|s| s.ref_id);
        let id = images::add(state, ref_id, image)
            .await
            .map_err(|e| match e {
                ImageError::Refused(e) => bad_images(e.to_string()),
                ImageError::NotSaved(e) => TicketError::ImagesNotSaved(e).into(),
                ImageError::DailyCap => TicketError::DailyCap.into(),
                ImageError::Other(e) => TicketError::Other(e).into(),
            })?;
        form.images.push(id);
    }
    Ok(form)
}

/// What the ticket itself would be refused for, before its images are kept. Returns the reporter's
/// ref ID, which the images count against.
async fn check(
    state: &AppState,
    filing: &Filing,
    form: &TicketForm,
) -> Result<Option<i64>, TicketError> {
    match filing {
        Filing::Reporter { project } => {
            crate::tickets::check_report(&state.db, *project, &form.ref_id, &form.ticket())
                .await
                .map(Some)
        }
        Filing::Team => crate::tickets::check_filing(&form.stage, &form.ticket()).map(|()| None),
    }
}

/// The part's bytes, or `None` once they pass `max`.
async fn bytes(part: &mut Field<'_>, max: usize) -> Result<Option<Vec<u8>>, FormError> {
    let mut all = Vec::new();
    while let Some(chunk) = part.chunk().await? {
        if all.len() + chunk.len() > max {
            return Ok(None);
        }
        all.extend_from_slice(&chunk);
    }
    Ok(Some(all))
}

#[cfg(test)]
mod tests {
    use crate::platform::lossless::{MAX_MEGAPIXELS, MAX_MEGAPIXELS_SPLIT, MAX_MEGAPIXELS_WHOLE};

    /// The Ticket page finds a refusal's Indonesian by its English, so a new or reworded sentence
    /// would show in English there.
    #[test]
    fn every_refusal_of_the_public_form_has_an_indonesian_text() {
        const SOURCES: [&str; 4] = [
            include_str!("form.rs"),
            include_str!("../filing.rs"),
            include_str!("../mod.rs"),
            include_str!("../../platform/lossless/mod.rs"),
        ];
        // What only the team's forms or another program's request can be told.
        const NOT_THERE: [&str; 6] = [
            "Fix the fields marked below.",
            "Pick a close reason.",
            "Pick a column.",
            "Pick Triage, Backlog or In progress.",
            "Send the images after every other field.",
            "The public title needs at most 120 characters.",
        ];
        const FAILED: &str =
            "Try again in a moment, and if it keeps failing, the error is in the server log.";
        assert!(include_str!("../../platform/ui.rs").contains(FAILED));
        let mut sentences = vec![FAILED.to_string()];
        for source in SOURCES {
            let code = source.split("#[cfg(test)]").next().unwrap();
            for line in code.lines().filter(|l| !l.trim().starts_with("//")) {
                let quoted = line.split('"').skip(1).step_by(2);
                sentences.extend(
                    quoted
                        .filter(|q| q.starts_with(char::is_uppercase) && q.ends_with('.'))
                        .filter(|q| !NOT_THERE.contains(q))
                        .map(str::to_string),
                );
            }
        }
        assert!(sentences.len() > 12, "the search found only {sentences:?}");
        let texts = include_str!("../../../web/src/lib/i18n.id.ts");
        for sentence in sentences {
            for megapixels in [MAX_MEGAPIXELS, MAX_MEGAPIXELS_WHOLE, MAX_MEGAPIXELS_SPLIT] {
                let said = sentence.replace("{0}", &megapixels.to_string());
                assert!(texts.contains(&format!("\"{said}\": ")), "{said}");
            }
        }
    }
}
