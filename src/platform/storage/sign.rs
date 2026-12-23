//! AWS Signature Version 4, the `Authorization` header every S3-compatible store checks. Pure.
//! https://docs.aws.amazon.com/AmazonS3/latest/API/sig-v4-header-based-auth.html

use sha2::{Digest, Sha256};

const BLOCK: usize = 64;

/// One request to sign.
pub struct Request<'a> {
    pub method: &'a str,
    /// The path, already escaped.
    pub path: &'a str,
    /// Lower-case names, sorted. `host`, `x-amz-content-sha256` and `x-amz-date` are required.
    pub headers: &'a [(&'a str, &'a str)],
    /// SHA-256 of the body, as `hex` writes it.
    pub body_hash: &'a str,
    /// `20130524T000000Z`.
    pub time: &'a str,
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// RFC 2104.
fn hmac(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; BLOCK];
    if key.len() > BLOCK {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let inner = Sha256::new()
        .chain_update(k.map(|b| b ^ 0x36))
        .chain_update(msg)
        .finalize();
    Sha256::new()
        .chain_update(k.map(|b| b ^ 0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

pub fn authorization(r: &Request<'_>, region: &str, access_key: &str, secret_key: &str) -> String {
    let names = r.headers.iter().map(|h| h.0).collect::<Vec<_>>().join(";");
    let lines: String = r
        .headers
        .iter()
        .map(|(name, value)| format!("{name}:{value}\n"))
        .collect();
    // The empty line between path and headers is the query, which Monita never sends.
    let canonical = format!(
        "{}\n{}\n\n{lines}\n{names}\n{}",
        r.method, r.path, r.body_hash
    );
    let day = &r.time[..8];
    let scope = format!("{day}/{region}/s3/aws4_request");
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{scope}\n{}",
        r.time,
        sha256(canonical.as_bytes())
    );
    let key = [region, "s3", "aws4_request"].iter().fold(
        hmac(format!("AWS4{secret_key}").as_bytes(), day.as_bytes()),
        |k, part| hmac(&k, part.as_bytes()),
    );
    let signature = hex(&hmac(&key, to_sign.as_bytes()));
    format!(
        "AWS4-HMAC-SHA256 Credential={access_key}/{scope},SignedHeaders={names},Signature={signature}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The "GET Object" example of the page named at the top.
    #[test]
    fn the_signature_matches_the_example_aws_publishes() {
        let empty = sha256(b"");
        assert_eq!(
            empty,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let header = authorization(
            &Request {
                method: "GET",
                path: "/test.txt",
                headers: &[
                    ("host", "examplebucket.s3.amazonaws.com"),
                    ("range", "bytes=0-9"),
                    ("x-amz-content-sha256", &empty),
                    ("x-amz-date", "20130524T000000Z"),
                ],
                body_hash: &empty,
                time: "20130524T000000Z",
            },
            "us-east-1",
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        );
        assert_eq!(
            header,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request,SignedHeaders=host;range;x-amz-content-sha256;x-amz-date,Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }
}
