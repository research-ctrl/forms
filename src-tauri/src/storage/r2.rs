//! Phase 2: Cloudflare R2 (S3-compatible) client.
//!
//! Implements just enough of AWS SigV4 for PUT and GET operations against an
//! R2 bucket. Used by the capture pipeline to store screenshots, audio chunks,
//! and meeting recordings.

#![allow(dead_code)] // capture pipeline (Phase 4 + 5) will exercise these

use anyhow::{anyhow, Context};
use chrono::Utc;
use hmac::{Hmac, Mac};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use reqwest::Client;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

const SERVICE: &str = "s3";
const REGION: &str = "auto"; // R2 uses "auto" as the region

#[derive(Clone)]
pub struct R2Client {
    account_id: String,
    access_key_id: String,
    secret_access_key: String,
    bucket: String,
    http: Client,
}

impl R2Client {
    pub fn from_env() -> Option<Self> {
        let account_id = std::env::var("CLOUDFLARE_R2_ACCOUNT_ID").ok()?;
        let access_key_id = std::env::var("CLOUDFLARE_R2_ACCESS_KEY_ID").ok()?;
        let secret_access_key = std::env::var("CLOUDFLARE_R2_SECRET_ACCESS_KEY").ok()?;
        let bucket = std::env::var("CLOUDFLARE_R2_BUCKET").ok()?;
        for s in [&account_id, &access_key_id, &secret_access_key, &bucket] {
            if s.is_empty() {
                return None;
            }
        }
        Some(Self {
            account_id,
            access_key_id,
            secret_access_key,
            bucket,
            http: Client::new(),
        })
    }

    fn host(&self) -> String {
        format!("{}.r2.cloudflarestorage.com", self.account_id)
    }

    fn endpoint(&self, key: &str) -> String {
        format!(
            "https://{}/{}/{}",
            self.host(),
            self.bucket,
            url_encode_path(key)
        )
    }

    /// Upload bytes to `key` with the given content type.
    pub async fn put_object(
        &self,
        key: &str,
        body: Vec<u8>,
        content_type: &str,
    ) -> anyhow::Result<()> {
        let url = self.endpoint(key);
        let path = format!("/{}/{}", self.bucket, url_encode_path(key));
        let payload_hash = sha256_hex(&body);
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();

        let mut headers: Vec<(String, String)> = vec![
            ("content-type".to_string(), content_type.to_string()),
            ("host".to_string(), self.host()),
            ("x-amz-content-sha256".to_string(), payload_hash.clone()),
            ("x-amz-date".to_string(), amz_date.clone()),
        ];
        headers.sort_by(|a, b| a.0.cmp(&b.0));

        let canonical_headers: String = headers
            .iter()
            .map(|(k, v)| format!("{}:{}\n", k, v.trim()))
            .collect();
        let signed_headers: String = headers
            .iter()
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>()
            .join(";");

        let canonical_request = format!(
            "PUT\n{path}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}",
            path = path,
            canonical_headers = canonical_headers,
            signed_headers = signed_headers,
            payload_hash = payload_hash,
        );

        let credential_scope = format!("{date_stamp}/{REGION}/{SERVICE}/aws4_request");
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{}",
            sha256_hex(canonical_request.as_bytes())
        );

        let signing_key = derive_signing_key(
            &self.secret_access_key,
            &date_stamp,
            REGION,
            SERVICE,
        );
        let signature = hmac_hex(&signing_key, string_to_sign.as_bytes());

        let auth = format!(
            "AWS4-HMAC-SHA256 Credential={}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.access_key_id
        );

        let mut hmap = HeaderMap::new();
        hmap.insert(CONTENT_TYPE, HeaderValue::from_str(content_type)?);
        hmap.insert("x-amz-content-sha256", HeaderValue::from_str(&payload_hash)?);
        hmap.insert("x-amz-date", HeaderValue::from_str(&amz_date)?);
        hmap.insert(
            HeaderName::from_static("authorization"),
            HeaderValue::from_str(&auth)?,
        );

        let resp = self
            .http
            .put(&url)
            .headers(hmap)
            .body(body)
            .send()
            .await
            .context("r2 put failed")?;
        let status = resp.status();
        if !status.is_success() {
            let raw = resp.text().await.unwrap_or_default();
            return Err(anyhow!("r2 put {key}: http {status}: {raw}"));
        }
        Ok(())
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn hmac_bytes(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(msg);
    mac.finalize().into_bytes().to_vec()
}

fn hmac_hex(key: &[u8], msg: &[u8]) -> String {
    hex::encode(hmac_bytes(key, msg))
}

fn derive_signing_key(secret: &str, date_stamp: &str, region: &str, service: &str) -> Vec<u8> {
    let k_date = hmac_bytes(format!("AWS4{secret}").as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_bytes(&k_date, region.as_bytes());
    let k_service = hmac_bytes(&k_region, service.as_bytes());
    hmac_bytes(&k_service, b"aws4_request")
}

/// Percent-encode an S3 object key (slashes are kept as path separators).
fn url_encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '.' | '_' | '~' | '/' => out.push(c),
            other => {
                let mut buf = [0u8; 4];
                for b in other.encode_utf8(&mut buf).bytes() {
                    out.push_str(&format!("%{:02X}", b));
                }
            }
        }
    }
    out
}
