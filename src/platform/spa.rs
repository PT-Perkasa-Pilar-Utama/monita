//! The React frontend, built by `make web` into `web/dist` and embedded here. Every page path
//! that no route claims gets `index.html`, or `status.html` under `/status/`; the page's router
//! takes it from there.

use axum::{
    extract::Path,
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rust_embed::Embed;

use super::compress;

#[derive(Embed)]
#[folder = "web/dist/"]
struct Web;

/// `/assets/<name>-<hash>.<ext>`: the name carries the content hash, so caching is safe for a year.
/// `web/build.ts` leaves only the `.gz` copy, which goes out as it is to a client that takes gzip.
pub async fn asset(Path(path): Path<String>, headers: HeaderMap) -> Response {
    let Some(file) = Web::get(&format!("assets/{path}.gz")) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let head = [
        (header::CONTENT_TYPE, super::assets::content_type(&path)),
        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        (header::VARY, "accept-encoding"),
    ];
    if compress::accepts(&headers, "gzip") {
        return (head, [(header::CONTENT_ENCODING, "gzip")], file.data).into_response();
    }
    match compress::gunzip(&file.data) {
        Ok(plain) => (head, plain).into_response(),
        Err(e) => {
            tracing::error!(error = %e, path, "an embedded web file does not unpack");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The page shell for any GET no route claims. API and machine paths stay 404.
pub async fn fallback(method: Method, uri: Uri) -> Response {
    let path = uri.path();
    let machine = ["/api/", "/ping/", "/static/", "/assets/"]
        .iter()
        .any(|p| path.starts_with(p));
    if machine {
        return super::api_error(StatusCode::NOT_FOUND, "not_found", "No such endpoint.");
    }
    // A write to a path no route claims is 404, not 405: an unregistered route, such as
    // reset-state in prod (SEC-17), must look absent.
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::NOT_FOUND.into_response();
    }
    // A status page visitor gets the public app alone, not the team's pages (web/build.ts).
    let shell = if path.starts_with("/status/") {
        "status.html"
    } else {
        "index.html"
    };
    match Web::get(shell) {
        Some(file) => (
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
                (header::CACHE_CONTROL, "no-cache".to_string()),
            ],
            file.data,
        )
            .into_response(),
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            "The web frontend is not built, so run `make web` and build Monita again.",
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without `make web` there are no files, and the loop has nothing to check.
    #[tokio::test]
    async fn an_asset_goes_out_packed_or_plain_as_the_client_asks() {
        for file in Web::iter().filter_map(|f| f.strip_prefix("assets/").map(str::to_owned)) {
            let name = file
                .strip_suffix(".gz")
                .expect("web/build.ts keeps only the gzip copy")
                .to_owned();
            let get = async |headers: HeaderMap| {
                let res = asset(Path(name.clone()), headers).await;
                assert_eq!(res.status(), StatusCode::OK);
                assert_ne!(res.headers()["content-type"], "application/octet-stream");
                assert_eq!(res.headers()["vary"], "accept-encoding");
                let coding = res.headers().get("content-encoding").cloned();
                let body = axum::body::to_bytes(res.into_body(), usize::MAX).await;
                (coding, body.unwrap())
            };
            let mut gzip = HeaderMap::new();
            gzip.insert("accept-encoding", "gzip, br".parse().unwrap());
            let (coding, packed) = get(gzip).await;
            assert_eq!(coding.unwrap(), "gzip");
            let (coding, plain) = get(HeaderMap::new()).await;
            assert!(coding.is_none());
            assert_eq!(plain, compress::gunzip(&packed).unwrap());
        }
    }
}
