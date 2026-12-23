//! The three calls Monita makes to an S3-compatible bucket. The address is
//! `endpoint/bucket/key`, which MinIO, Cloudflare R2 and AWS S3 all take.
// ponytail: AWS plans to end this address style, with no date set. When it does, put the bucket in
// the host name for amazonaws.com endpoints.

use std::time::Duration;

use anyhow::{Context, bail};
use reqwest::{Method, Response, StatusCode, header};

use super::{BucketSettings, sign};
use crate::platform::{now, time};

const TIMEOUT: Duration = Duration::from_secs(30);

pub struct Bucket<'a> {
    http: &'a reqwest::Client,
    settings: &'a BucketSettings,
}

impl<'a> Bucket<'a> {
    pub fn new(http: &'a reqwest::Client, settings: &'a BucketSettings) -> Self {
        Self { http, settings }
    }

    pub async fn put(&self, key: &str, mime: &str, data: Vec<u8>) -> anyhow::Result<()> {
        let res = self.send(Method::PUT, key, Some(mime), data).await?;
        ok(res).await.map(drop)
    }

    pub async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let res = self.send(Method::GET, key, None, Vec::new()).await?;
        if res.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        Ok(Some(ok(res).await?.bytes().await?.to_vec()))
    }

    pub async fn delete(&self, key: &str) -> anyhow::Result<()> {
        let res = self.send(Method::DELETE, key, None, Vec::new()).await?;
        if res.status() == StatusCode::NOT_FOUND {
            return Ok(());
        }
        ok(res).await.map(drop)
    }

    async fn send(
        &self,
        method: Method,
        key: &str,
        mime: Option<&str>,
        body: Vec<u8>,
    ) -> anyhow::Result<Response> {
        let s = self.settings;
        let url = reqwest::Url::parse(&format!("{}/{}/{key}", s.endpoint, s.bucket))?;
        let host = match (url.host_str(), url.port()) {
            (Some(h), Some(p)) => format!("{h}:{p}"),
            (Some(h), None) => h.to_string(),
            _ => bail!("{} names no server", s.endpoint),
        };
        let time = stamp(now());
        let body_hash = sign::sha256(&body);
        let signed = [
            ("host", host.as_str()),
            ("x-amz-content-sha256", &body_hash),
            ("x-amz-date", &time),
        ];
        let authorization = sign::authorization(
            &sign::Request {
                method: method.as_str(),
                path: url.path(),
                headers: &signed,
                body_hash: &body_hash,
                time: &time,
            },
            &s.region,
            &s.access_key,
            &s.secret_key,
        );
        let mut req = self
            .http
            .request(method, url)
            .timeout(TIMEOUT)
            .header("x-amz-content-sha256", &body_hash)
            .header("x-amz-date", &time)
            .header(header::AUTHORIZATION, authorization);
        if let Some(mime) = mime {
            req = req.header(header::CONTENT_TYPE, mime).body(body);
        }
        req.send()
            .await
            .with_context(|| format!("could not reach {}", s.endpoint))
    }
}

/// The answer when it is a success, or an error that holds the store's own code and message.
async fn ok(res: Response) -> anyhow::Result<Response> {
    let status = res.status();
    if status.is_success() {
        return Ok(res);
    }
    let body = res.text().await.unwrap_or_default();
    match (tag(&body, "Code"), tag(&body, "Message")) {
        (Some(code), Some(message)) => {
            bail!("the bucket answered {status}, {code}: {message}")
        }
        _ => bail!("the bucket answered {status}"),
    }
}

/// The text of the first `<name>` in an S3 error, which is a flat XML document.
fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = xml.split_once(&format!("<{name}>"))?;
    rest.split_once(&format!("</{name}>")).map(|(text, _)| text)
}

/// `20130524T000000Z`.
fn stamp(t: i64) -> String {
    let s = t.rem_euclid(86_400);
    format!(
        "{}T{:02}{:02}{:02}Z",
        time::day(t).replace('-', ""),
        s / 3600,
        s % 3600 / 60,
        s % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_written_as_the_signature_wants_it() {
        assert_eq!(stamp(1_369_353_600), "20130524T000000Z");
        assert_eq!(stamp(1_369_353_600 + 45_296), "20130524T123456Z");
    }

    #[test]
    fn an_error_names_the_stores_own_code() {
        let xml = "<?xml version=\"1.0\"?><Error><Code>NoSuchBucket</Code><Message>The bucket does not exist</Message></Error>";
        assert_eq!(tag(xml, "Code"), Some("NoSuchBucket"));
        assert_eq!(tag("<html>", "Code"), None);
    }
}
