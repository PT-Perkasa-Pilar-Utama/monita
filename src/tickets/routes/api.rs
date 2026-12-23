//! JSON for project backends and browsers: ref IDs, ticket submit, the reporter's list.

use super::*;

fn cors(mut res: Response) -> Response {
    let h = res.headers_mut();
    h.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("content-type, x-ref-id"),
    );
    h.insert(
        header::ACCESS_CONTROL_MAX_AGE,
        HeaderValue::from_static("86400"),
    );
    res
}

pub(super) async fn preflight() -> Response {
    cors(StatusCode::NO_CONTENT.into_response())
}

fn ticket_error(e: TicketError) -> Response {
    match e {
        TicketError::Invalid(_) | TicketError::Images(_) => {
            api_error(StatusCode::BAD_REQUEST, "invalid_request", &e.to_string())
        }
        TicketError::ImagesNotSaved(ref cause) => {
            tracing::error!(
                error = format!("{cause:#}"),
                "saving a ticket's image failed"
            );
            api_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "storage_unavailable",
                &e.to_string(),
            )
        }
        TicketError::RefIdInvalid => api_error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "ref_id_invalid",
            &e.to_string(),
        ),
        TicketError::DailyCap => api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "daily_cap_reached",
            &e.to_string(),
        ),
        TicketError::NeedReason => {
            api_error(StatusCode::BAD_REQUEST, "invalid_request", &e.to_string())
        }
        TicketError::Other(e) => {
            tracing::error!(error = %e, "ticket api failed");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Unexpected failure.",
            )
        }
    }
}

#[derive(Deserialize, Default)]
pub(super) struct RefIdRequest {
    #[serde(default)]
    single_use: bool,
}

pub(super) async fn issue_ref_id(
    State(state): State<AppState>,
    ApiProject(project, scope): ApiProject,
    body: Bytes,
) -> Response {
    if scope == projects::KeyScope::Read {
        return api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "A read-only key cannot issue ref IDs.",
        );
    }
    // The body is optional: no body, `null` and `{}` all mean the defaults.
    let req = if body.iter().all(u8::is_ascii_whitespace) {
        RefIdRequest::default()
    } else {
        match serde_json::from_slice::<Option<RefIdRequest>>(&body) {
            Ok(r) => r.unwrap_or_default(),
            Err(_) => {
                return api_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "Body must be JSON like {\"single_use\": true}.",
                );
            }
        }
    };
    match crate::tickets::issue_ref_id(&state.db, project.id, req.single_use).await {
        Ok((ref_id, created_at)) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "data": { "ref_id": ref_id, "single_use": req.single_use, "created_at": created_at } })),
        )
            .into_response(),
        Err(e) => ticket_error(TicketError::Other(e)),
    }
}

pub(super) async fn api_submit(State(state): State<AppState>, req: Request) -> Response {
    cors(match submit(&state, req).await {
        Ok(c) => (StatusCode::CREATED, Json(serde_json::json!({ "data": { "number": c.number, "stage": "triage", "created_at": c.created_at } }))).into_response(),
        Err(FormError::Unreadable(_)) => api_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Body must be JSON, or multipart/form-data with images, with ref_id, title and description.",
        ),
        Err(FormError::TooLarge) => api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            "The request body is over 128 KiB of text, or over 42 MB with images.",
        ),
        Err(FormError::Ticket(e)) => ticket_error(e),
    })
}

async fn submit(state: &AppState, req: Request) -> Result<crate::tickets::Created, FormError> {
    let f = form::read(state, Filing::Reporter { project: None }, req).await?;
    let base = &state.config.base_url;
    Ok(crate::tickets::submit(&state.db, base, None, &f.ref_id, &f.ticket()).await?)
}

pub(super) async fn api_mine(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(ref_id) = headers
        .get("x-ref-id")
        .and_then(|v| v.to_str().ok())
        .filter(|v| !v.is_empty())
    else {
        return cors(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Send the ref ID in the X-Ref-Id header.",
        ));
    };
    cors(match crate::tickets::mine(&state.db, ref_id, None).await {
        Ok(list) => Json(serde_json::json!({ "data": list })).into_response(),
        Err(e) => ticket_error(e),
    })
}
