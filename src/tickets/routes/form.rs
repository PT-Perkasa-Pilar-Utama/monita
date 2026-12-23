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
use tokio::sync::Semaphore;

use super::*;
use crate::{
    app::MAX_BODY,
    platform::caps,
    tickets::images::{self, ImageError},
};

/// Four images at their cap, and the fields. A proxy in front needs the same room.
const MAX_FORM: usize = caps::IMAGES_PER_TICKET * caps::IMAGE_BYTES + 2 * 1024 * 1024;
/// How long a refused form may go on sending before its answer goes out.
const DRAIN: Duration = Duration::from_secs(60);
/// How long one image may take to arrive: 10 MB at 0.7 Mbit/s.
const ARRIVE: Duration = Duration::from_secs(120);
/// Images in memory at once, over every request (Q67). The next one waits for its turn.
static HELD: Semaphore = Semaphore::const_new(4);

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
    mut req: Request,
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
    DefaultBodyLimit::max(MAX_FORM).apply(&mut req);
    let mut parts = Multipart::from_request(req, state)
        .await
        .map_err(|e| FormError::Unreadable(e.body_text()))?;
    let form = read_parts(state, filing, &mut parts).await;
    if form.is_err() {
        // A browser that is still sending when the answer comes shows a network error instead of
        // the answer, so the rest is read and dropped.
        let rest = async { while let Ok(Some(_)) = parts.next_field().await {} };
        let _ = tokio::time::timeout(DRAIN, rest).await;
    }
    form
}

async fn read_parts(
    state: &AppState,
    filing: Filing,
    parts: &mut Multipart,
) -> Result<TicketForm, FormError> {
    let mut form = TicketForm::default();
    let mut ref_id = None;
    let mut text = 0;
    while let Some(mut part) = parts.next_field().await? {
        let name = part.name().unwrap_or_default().to_string();
        if name != "images" {
            if !form.images.is_empty() {
                return Err(bad_images("Send the images after every other field."));
            }
            let value = bytes(&mut part, MAX_BODY - text)
                .await?
                .ok_or(FormError::TooLarge)?;
            text += value.len();
            let value = String::from_utf8(value)
                .map_err(|_| FormError::Unreadable(format!("{name} is not UTF-8 text")))?;
            form.set(&name, value);
            continue;
        }
        if form.images.is_empty() {
            ref_id = check(state, &filing, &form).await?;
        }
        if form.images.len() == caps::IMAGES_PER_TICKET {
            return Err(bad_images("A ticket takes up to 4 images."));
        }
        let _held = HELD
            .acquire()
            .await
            .map_err(|e| TicketError::Other(e.into()))?;
        let image = tokio::time::timeout(ARRIVE, bytes(&mut part, caps::IMAGE_BYTES))
            .await
            .map_err(|_| bad_images("An image took too long to arrive, so try again."))??
            .ok_or_else(|| bad_images("Each image must be 10 MB or less."))?;
        // A browser sends an empty part for a file field left blank.
        if image.is_empty() {
            continue;
        }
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
