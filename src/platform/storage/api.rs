//! Admin, Image storage: where uploaded images are saved, and a test of the bucket.
//! Contract: docs/api-specs/09-system.md.

use std::collections::BTreeMap;

use anyhow::Context;
use axum::{
    Router,
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use serde::Deserialize;

use super::{BucketSettings, Storage, StorageSettings, data_folder};
use crate::{
    accounts::AdminUser,
    app::AppState,
    platform::{
        has_userinfo, token,
        ui::{Body, UiError, UiResult, data},
        valid_http_url,
    },
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/ui/admin/image-storage", get(view).put(save))
        .route("/api/ui/admin/image-storage/test", post(test))
}

/// The form as sent. A blank secret keeps the saved one.
#[derive(Deserialize, Default)]
#[serde(default)]
struct StorageInput {
    place: String,
    endpoint: String,
    region: String,
    bucket: String,
    access_key: String,
    secret_key: String,
}

impl StorageInput {
    /// The bucket fields to save, or each refused field with what to do. A blank secret is the one
    /// saved for this bucket, or else for the bucket saved last, which often shares its key.
    fn bucket(&self, saved: &StorageSettings) -> Result<BucketSettings, BTreeMap<String, String>> {
        let mut e = BTreeMap::new();
        let mut bad = |k: &str, m: &str| {
            e.insert(k.to_string(), m.to_string());
        };
        let endpoint = self.endpoint.trim().trim_end_matches('/');
        // The path of a bare origin parses as `/`.
        let origin = valid_http_url(endpoint)
            && !has_userinfo(endpoint)
            && reqwest::Url::parse(endpoint)
                .is_ok_and(|u| u.path() == "/" && u.query().is_none() && u.fragment().is_none());
        if !origin {
            bad(
                "endpoint",
                "Enter the store's address without the bucket, for example https://s3.company.co.id.",
            );
        }
        let region = self.region.trim();
        if region.is_empty()
            || !region
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            bad("region", "Enter the region, for example us-east-1.");
        }
        let bucket = self.bucket.trim();
        let allowed =
            |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.';
        if !(3..=63).contains(&bucket.len())
            || !bucket.chars().all(allowed)
            || !bucket.starts_with(|c: char| c.is_ascii_alphanumeric())
        {
            bad(
                "bucket",
                "Enter the bucket's name: 3 to 63 lowercase letters, digits, dashes or dots.",
            );
        }
        // Both go into a header, which takes no space or control character.
        let clean = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_graphic());
        let access_key = self.access_key.trim();
        if !clean(access_key) {
            bad("access_key", "Enter the access key ID.");
        }
        let secret_key = match self.secret_key.trim() {
            "" => saved
                .bucket(&format!("{endpoint}/{bucket}"))
                .or(saved.latest())
                .map_or("", |s| s.secret_key.as_str()),
            typed => typed,
        };
        if !clean(secret_key) {
            bad("secret_key", "Enter the secret access key.");
        }
        if !e.is_empty() {
            return Err(e);
        }
        Ok(BucketSettings {
            endpoint: endpoint.to_string(),
            region: region.to_string(),
            bucket: bucket.to_string(),
            access_key: access_key.to_string(),
            secret_key: secret_key.to_string(),
        })
    }

    fn settings(
        &self,
        saved: &StorageSettings,
    ) -> Result<StorageSettings, BTreeMap<String, String>> {
        match self.place.as_str() {
            "local" => Ok(saved.clone().use_local()),
            "bucket" => Ok(saved.clone().use_bucket(self.bucket(saved)?)),
            _ => Err(BTreeMap::from([(
                "place".to_string(),
                "Pick where images are saved.".to_string(),
            )])),
        }
    }
}

/// What the page shows. The secret never leaves the server; `has_secret` says whether one is saved.
/// A supervisor does not get the key's ID, as they get no other sign-in name.
async fn view(State(state): State<AppState>, AdminUser(user): AdminUser) -> UiResult {
    let saved = super::saved(&state.db.read().await?).await?;
    let b = saved.latest();
    Ok(data(serde_json::json!({
        "place": if saved.place() == super::Place::Local { "local" } else { "bucket" },
        "folder": data_folder(&state).join(super::IMAGES),
        "endpoint": b.map(|b| &b.endpoint),
        "region": b.map(|b| &b.region),
        "bucket": b.map(|b| &b.bucket),
        "access_key": b.filter(|_| user.is_admin()).map(|b| &b.access_key),
        "has_secret": b.is_some(),
    })))
}

async fn save(
    State(state): State<AppState>,
    _: AdminUser,
    Body(f): Body<StorageInput>,
) -> UiResult {
    let saved = super::saved(&state.db.read().await?).await?;
    let new = f.settings(&saved).map_err(UiError::fields)?;
    state.db.write(async |c| super::save(c, &new).await).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Writes, reads and deletes a small file in the form's bucket, saved or not. 200 either way; the
/// body says whether all three worked and, if not, why.
async fn test(
    State(state): State<AppState>,
    _: AdminUser,
    Body(f): Body<StorageInput>,
) -> UiResult {
    let saved = super::saved(&state.db.read().await?).await?;
    let bucket = f.bucket(&saved).map_err(UiError::fields)?;
    let storage = Storage {
        settings: StorageSettings::default().use_bucket(bucket),
        ..Storage::open(&state).await?
    };
    Ok(data(match round_trip(&storage).await {
        Ok(()) => serde_json::json!({ "ok": true }),
        Err(e) => serde_json::json!({ "ok": false, "error": format!("{e:#}") }),
    }))
}

async fn round_trip(storage: &Storage) -> anyhow::Result<()> {
    let key = format!("monita-test-{}.txt", token::random_token());
    let text = b"Monita wrote this file to test the bucket.".to_vec();
    storage
        .put(&key, "text/plain", text.clone())
        .await
        .context("Writing a test file failed")?;
    let read = storage
        .get(&storage.place(), &key)
        .await
        .context("Reading the test file failed")?;
    storage
        .delete(&storage.place(), &key)
        .await
        .context("Deleting the test file failed")?;
    anyhow::ensure!(
        read == Some(text),
        "The test file did not come back as it was written"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> StorageInput {
        StorageInput {
            place: "bucket".into(),
            endpoint: " https://s3.company.co.id/ ".into(),
            region: "us-east-1".into(),
            bucket: "monita-images".into(),
            access_key: "AKIA1".into(),
            secret_key: "s3cret".into(),
        }
    }

    #[test]
    fn a_blank_secret_keeps_the_saved_one_and_debug_hides_it() {
        let none = StorageSettings::default();
        let bucket = form().bucket(&none).unwrap();
        assert_eq!(bucket.address(), "https://s3.company.co.id/monita-images");
        let blank = StorageInput {
            secret_key: String::new(),
            ..form()
        };
        assert!(
            blank.bucket(&none).unwrap_err().contains_key("secret_key"),
            "nothing to keep"
        );
        let saved = none.use_bucket(bucket.clone());
        assert_eq!(blank.bucket(&saved).unwrap(), bucket);
        assert!(!format!("{saved:?}").contains("s3cret"));
    }

    #[test]
    fn every_bucket_used_before_stays_known() {
        let first = form().settings(&StorageSettings::default()).unwrap();
        let other = StorageInput {
            bucket: "monita-new".into(),
            secret_key: "another".into(),
            ..form()
        };
        let second = other.settings(&first).unwrap();
        let old = "https://s3.company.co.id/monita-images";
        assert_eq!(second.bucket(old).unwrap().secret_key, "s3cret");
        assert_eq!(second.latest().unwrap().bucket, "monita-new");
        // A new key for a known bucket replaces its old one.
        let rekeyed = StorageInput {
            secret_key: "rotated".into(),
            ..form()
        }
        .settings(&second)
        .unwrap();
        assert_eq!(rekeyed.bucket(old).unwrap().secret_key, "rotated");
        assert_eq!(rekeyed.buckets.len(), 2);
        let local = StorageInput {
            place: "local".into(),
            ..StorageInput::default()
        };
        let back = local.settings(&rekeyed).unwrap();
        assert_eq!(back.place(), super::super::Place::Local);
        assert!(back.bucket(old).is_some());
    }

    #[test]
    fn each_bad_field_is_named() {
        let bad = StorageInput {
            endpoint: "https://s3.company.co.id/monita-images".into(),
            region: "eu west".into(),
            bucket: "Images/..".into(),
            access_key: "a b".into(),
            secret_key: String::new(),
            place: "bucket".into(),
        };
        let e = bad.bucket(&StorageSettings::default()).unwrap_err();
        let keys: Vec<&str> = e.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            ["access_key", "bucket", "endpoint", "region", "secret_key"]
        );
    }
}
