//! A small client for the learner's own S3-compatible bucket: path-style addressing, SigV4,
//! and only the calls sync needs. The server is untrusted: bodies are bounded, its XML is
//! parsed defensively, and nothing it says ends up in an error.

mod sigv4;
mod xml;

use std::collections::HashSet;
use std::fmt;
use std::net::IpAddr;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{AUTHORIZATION, DATE, HeaderValue};
use reqwest::{Method, Response, StatusCode, Url};
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// For a whole small request.
const TIMEOUT: Duration = Duration::from_secs(120);
/// The slowest line an upload gets time for, in bytes per second.
const SLOWEST: u64 = 8 * 1024;
/// A download may take long, but not pause longer than this.
const PAUSE: Duration = Duration::from_secs(60);
const LONGEST_DOWNLOAD: Duration = Duration::from_secs(6 * 60 * 60);
const MAX_ERROR_BODY: usize = 64 * 1024;
/// A page has at most 1000 keys of at most 1 KiB each.
const MAX_LIST_BODY: usize = 8 * 1024 * 1024;
const MAX_PAGES: usize = 10_000;

/// Why the settings were refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// Not `https` (or `http` on this computer), or with a user, query or fragment.
    #[error("the endpoint must be an https address without user, query or fragment")]
    Endpoint,
    /// Not a bucket name.
    #[error("the bucket name is not valid")]
    Bucket,
    /// Not a region name.
    #[error("the region is not valid")]
    Region,
    /// Empty, or with characters a key cannot have.
    #[error("the access key or secret is not valid")]
    Credentials,
    /// The HTTP client could not be built.
    #[error("the connection could not be set up")]
    Client,
}

/// Why a request failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum S3Error {
    /// No connection, or it broke.
    #[error("the storage cannot be reached")]
    Offline,
    /// 5xx or 429.
    #[error("the storage is busy or failing")]
    Server,
    /// 401 or 403.
    #[error("the storage refused access")]
    AccessDenied,
    /// No such bucket.
    #[error("the bucket does not exist")]
    BucketMissing,
    /// The server refused the time of the request, also after correcting it.
    #[error("the computer's clock differs too much from the storage")]
    ClockSkew,
    /// The object is larger than the caller accepts.
    #[error("the object is too large")]
    TooLarge,
    /// An answer this client does not understand.
    #[error("unexpected answer from the storage")]
    Unexpected,
}

impl S3Error {
    /// Stable code (docs/sync.md, "Failures").
    pub fn code(self) -> &'static str {
        match self {
            S3Error::Offline => "offline",
            S3Error::Server => "server",
            S3Error::AccessDenied => "access_denied",
            S3Error::BucketMissing => "bucket_missing",
            S3Error::ClockSkew => "clock_skew",
            S3Error::TooLarge => "too_large",
            S3Error::Unexpected => "unexpected",
        }
    }
}

/// What `put_new` found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PutOutcome {
    /// The object was stored.
    Created,
    /// The name is taken, or another write to it was in progress: read it back to learn
    /// whether it holds these bytes before treating them as stored.
    Exists,
}

/// Where the storage is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// `scheme://host[:port]`.
    origin: String,
    /// `host[:port]`, as signed and sent.
    host: String,
    /// Empty, or `/a/b` without a trailing slash.
    path: String,
}

impl Endpoint {
    /// Accepts `https`, and `http` only towards this computer.
    pub fn parse(text: &str) -> Result<Endpoint, ConfigError> {
        let url = Url::parse(text).map_err(|_| ConfigError::Endpoint)?;
        let host = url.host_str().ok_or(ConfigError::Endpoint)?;
        let secure = match url.scheme() {
            "https" => true,
            "http" => is_loopback(host),
            _ => false,
        };
        if !secure
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(ConfigError::Endpoint);
        }
        let path = url.path().trim_end_matches('/');
        // A path prefix is signed as written, so it may only hold what needs no encoding.
        let plain = |s: &str| !s.is_empty() && s.bytes().all(sigv4::is_unreserved);
        if !path.split('/').skip(1).all(plain) {
            return Err(ConfigError::Endpoint);
        }
        let host = match url.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        };
        Ok(Endpoint {
            origin: format!("{}://{host}", url.scheme()),
            host,
            path: path.to_owned(),
        })
    }
}

fn is_loopback(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost" || bare.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// The learner's keys of the bucket. Wiped on drop; never printed.
pub struct Credentials {
    /// Public half.
    pub access_key_id: String,
    /// Secret half.
    pub secret_access_key: String,
}

impl Drop for Credentials {
    fn drop(&mut self) {
        self.access_key_id.zeroize();
        self.secret_access_key.zeroize();
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Credentials(***)")
    }
}

/// One bucket and the way to reach it.
pub struct Bucket {
    client: reqwest::Client,
    /// For objects: ends when nothing arrives any more, not after a fixed time.
    reader: reqwest::Client,
    origin: String,
    host: String,
    /// `[/prefix]/bucket`.
    path: String,
    region: String,
    credentials: Credentials,
    /// Server time minus local time, in seconds, learned from a refusal.
    clock_offset: AtomicI64,
}

impl fmt::Debug for Bucket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bucket").finish_non_exhaustive()
    }
}

/// An answer: a success to read, or a refusal already read.
enum Reply {
    Done(Response),
    Refused { status: StatusCode, code: String },
}

impl Reply {
    /// The response of a plain 200; any other answer as an error.
    fn ok(self) -> Result<Response, S3Error> {
        match self {
            Reply::Done(response) if response.status() == StatusCode::OK => Ok(response),
            other => Err(other.error()),
        }
    }

    fn error(&self) -> S3Error {
        let Reply::Refused { status, code } = self else {
            return S3Error::Unexpected;
        };
        match status.as_u16() {
            401 | 403 => S3Error::AccessDenied,
            404 if code == "NoSuchBucket" => S3Error::BucketMissing,
            400 if code == "RequestTimeout" => S3Error::Server,
            408 | 429 | 500..=599 => S3Error::Server,
            _ => S3Error::Unexpected,
        }
    }
}

impl Bucket {
    /// Checks the settings; makes no request.
    pub fn new(
        endpoint: Endpoint,
        bucket: &str,
        region: &str,
        credentials: Credentials,
    ) -> Result<Bucket, ConfigError> {
        let edge = |b: Option<u8>| b.is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        let name_ok = (3..=63).contains(&bucket.len())
            && edge(bucket.bytes().next())
            && edge(bucket.bytes().next_back())
            && !bucket.contains("..")
            && bucket
                .bytes()
                .all(|b| edge(Some(b)) || b == b'-' || b == b'.');
        if !name_ok {
            return Err(ConfigError::Bucket);
        }
        let region_ok = (1..=64).contains(&region.len())
            && region
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if !region_ok {
            return Err(ConfigError::Region);
        }
        // Both go into a header or a signature; a slash or comma would break the former.
        let key = &credentials.access_key_id;
        let key_ok = (1..=256).contains(&key.len())
            && key
                .bytes()
                .all(|b| b.is_ascii_graphic() && b != b'/' && b != b',');
        let secret = &credentials.secret_access_key;
        let secret_ok =
            (1..=512).contains(&secret.len()) && secret.bytes().all(|b| b.is_ascii_graphic());
        if !key_ok || !secret_ok {
            return Err(ConfigError::Credentials);
        }
        // reqwest is built without a crypto provider; install ring once per process. An
        // error means a provider is already installed, which is fine.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = || {
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .no_proxy()
                .connect_timeout(CONNECT_TIMEOUT)
                .user_agent("Crastum")
        };
        let built = |c: reqwest::ClientBuilder| c.build().map_err(|_| ConfigError::Client);
        Ok(Bucket {
            client: built(client().timeout(TIMEOUT))?,
            reader: built(client().read_timeout(PAUSE).timeout(LONGEST_DOWNLOAD))?,
            origin: endpoint.origin,
            host: endpoint.host,
            path: format!("{}/{bucket}", endpoint.path),
            region: region.to_owned(),
            credentials,
            clock_offset: AtomicI64::new(0),
        })
    }

    /// The object, or `None` when there is none. Never holds more than `max_bytes`.
    pub async fn get(&self, key: &str, max_bytes: usize) -> Result<Option<Vec<u8>>, S3Error> {
        let path = self.object_path(key)?;
        let reply = self.send(Method::GET, &path, "", None, false).await?;
        if let Reply::Refused { status, code } = &reply
            && *status == StatusCode::NOT_FOUND
            && code == "NoSuchKey"
        {
            return Ok(None);
        }
        read_limited(reply.ok()?, max_bytes).await.map(Some)
    }

    /// Stores the object only if the name is free.
    pub async fn put_new(&self, key: &str, bytes: &[u8]) -> Result<PutOutcome, S3Error> {
        let path = self.object_path(key)?;
        let reply = self.send(Method::PUT, &path, "", Some(bytes), true).await?;
        match reply {
            Reply::Done(_) => Ok(PutOutcome::Created),
            Reply::Refused { status, .. }
                if status == StatusCode::PRECONDITION_FAILED || status == StatusCode::CONFLICT =>
            {
                Ok(PutOutcome::Exists)
            }
            Reply::Refused { status, .. } if status == StatusCode::NOT_IMPLEMENTED => {
                self.put_unconditional(&path, bytes).await
            }
            refused => Err(refused.error()),
        }
    }

    /// For a server without `If-None-Match`: look first, then write. The gap between the two
    /// matters only for names several devices write (the header, a snapshot); such a server
    /// offers nothing better.
    async fn put_unconditional(&self, path: &str, bytes: &[u8]) -> Result<PutOutcome, S3Error> {
        match self.send(Method::HEAD, path, "", None, false).await? {
            Reply::Done(_) => return Ok(PutOutcome::Exists),
            // A HEAD answer has no body: a missing bucket shows up in the PUT.
            Reply::Refused { status, .. } if status == StatusCode::NOT_FOUND => {}
            refused => return Err(refused.error()),
        }
        match self.send(Method::PUT, path, "", Some(bytes), false).await? {
            Reply::Done(_) => Ok(PutOutcome::Created),
            refused => Err(refused.error()),
        }
    }

    /// Every key under `prefix` that sorts after `start_after`.
    pub async fn list(
        &self,
        prefix: &str,
        start_after: Option<&str>,
    ) -> Result<Vec<String>, S3Error> {
        self.listing(prefix, start_after, false).await
    }

    /// The "folders" directly under `prefix`, each as a full prefix ending in `/`.
    pub async fn list_dirs(&self, prefix: &str) -> Result<Vec<String>, S3Error> {
        self.listing(prefix, None, true).await
    }

    /// ListObjectsV2 to the last page. A partial listing is never returned.
    async fn listing(
        &self,
        prefix: &str,
        start_after: Option<&str>,
        dirs: bool,
    ) -> Result<Vec<String>, S3Error> {
        let mut found = Vec::new();
        let mut token: Option<String> = None;
        let mut seen = HashSet::new();
        for _ in 0..MAX_PAGES {
            let mut params = vec![("list-type", "2"), ("prefix", prefix)];
            if dirs {
                params.push(("delimiter", "/"));
            }
            match (&token, start_after) {
                (Some(token), _) => params.push(("continuation-token", token.as_str())),
                (None, Some(after)) => params.push(("start-after", after)),
                (None, None) => {}
            }
            let query = sigv4::canonical_query(&params);
            let reply = self
                .send(Method::GET, &self.path, &query, None, false)
                .await?;
            let body = read_limited(reply.ok()?, MAX_LIST_BODY).await?;
            let page = xml::list_page(&body).ok_or(S3Error::Unexpected)?;
            found.extend(if dirs { page.prefixes } else { page.keys });
            let Some(next) = page.next else {
                return Ok(found);
            };
            if !seen.insert(next.clone()) {
                return Err(S3Error::Unexpected);
            }
            token = Some(next);
        }
        Err(S3Error::Unexpected)
    }

    fn object_path(&self, key: &str) -> Result<String, S3Error> {
        // The URL parser would resolve dot segments and so address another object.
        if key.is_empty() || key.split('/').any(|s| s == "." || s == "..") {
            return Err(S3Error::Unexpected);
        }
        Ok(format!("{}/{}", self.path, sigv4::uri_encode(key, true)))
    }

    /// Signs and sends. The one repetition: after the server says our clock is off.
    async fn send(
        &self,
        method: Method,
        path: &str,
        query: &str,
        body: Option<&[u8]>,
        only_new: bool,
    ) -> Result<Reply, S3Error> {
        let payload_hash = crate::hex(&Sha256::digest(body.unwrap_or_default()));
        let separator = if query.is_empty() { "" } else { "?" };
        let url = format!("{}{path}{separator}{query}", self.origin);
        let mut corrected = false;
        loop {
            let offset = self.clock_offset.load(Ordering::Relaxed);
            let amz_date = sigv4::amz_date(local_time().saturating_add(offset));
            let mut headers = vec![
                ("host", self.host.as_str()),
                ("x-amz-content-sha256", payload_hash.as_str()),
                ("x-amz-date", amz_date.as_str()),
            ];
            if only_new {
                headers.push(("if-none-match", "*"));
            }
            let signed = sigv4::Canonical {
                method: method.as_str(),
                path,
                query,
                headers: &headers,
                payload_hash: &payload_hash,
            };
            let authorization = signed
                .authorization(
                    &amz_date,
                    &self.region,
                    &self.credentials.access_key_id,
                    &self.credentials.secret_access_key,
                )
                .ok_or(S3Error::Unexpected)?;
            let mut authorization =
                HeaderValue::from_str(&authorization).map_err(|_| S3Error::Unexpected)?;
            authorization.set_sensitive(true);
            let object = method == Method::GET && query.is_empty();
            let client = if object { &self.reader } else { &self.client };
            let mut request = client.request(method.clone(), &url);
            // `Host` is derived from the URL by the HTTP stack.
            for (name, value) in headers.iter().filter(|(name, _)| *name != "host") {
                request = request.header(*name, *value);
            }
            request = request.header(AUTHORIZATION, authorization);
            if let Some(body) = body {
                request = request.timeout(upload_time(body.len())).body(body.to_vec());
            }
            let response = request.send().await.map_err(transport)?;
            let status = response.status();
            if status.is_success() {
                return Ok(Reply::Done(response));
            }
            let server_time = response
                .headers()
                .get(DATE)
                .and_then(|v| v.to_str().ok())
                .and_then(sigv4::parse_http_date);
            // The status already says what happened; an unreadable body adds nothing.
            let code = read_limited(response, MAX_ERROR_BODY)
                .await
                .ok()
                .and_then(|body| xml::error_code(&body))
                .unwrap_or_default();
            if status == StatusCode::FORBIDDEN && code == "RequestTimeTooSkewed" {
                match server_time {
                    Some(server) if !corrected => {
                        self.clock_offset
                            .store(server.saturating_sub(local_time()), Ordering::Relaxed);
                        corrected = true;
                        continue;
                    }
                    _ => return Err(S3Error::ClockSkew),
                }
            }
            return Ok(Reply::Refused { status, code });
        }
    }
}

/// How long an upload may take. A fixed limit would refuse the same batch forever on a slow line.
fn upload_time(bytes: usize) -> Duration {
    TIMEOUT + Duration::from_secs(u64::try_from(bytes).unwrap_or(u64::MAX) / SLOWEST)
}

fn local_time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

fn transport(error: reqwest::Error) -> S3Error {
    if error.is_builder() {
        S3Error::Unexpected
    } else {
        S3Error::Offline
    }
}

/// The body, refused as soon as it passes `max`, whatever the headers promised.
async fn read_limited(mut response: Response, max: usize) -> Result<Vec<u8>, S3Error> {
    if response
        .content_length()
        .is_some_and(|n| u64::try_from(max).is_ok_and(|max| n > max))
    {
        return Err(S3Error::TooLarge);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport)? {
        if chunk.len() > max - body.len() {
            return Err(S3Error::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests;
