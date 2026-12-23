//! HTTP plumbing shared by the API adapters: one client per adapter with redirects off,
//! no proxy (a proxy would be a destination the learner did not approve), a connect
//! timeout, and streamed bodies read through [`LineSplitter`].

use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use super::{AdapterError, LineSplitter};
use crate::secret::Secret;

/// Builds the client used by one adapter.
pub(crate) fn client() -> Result<reqwest::Client, AdapterError> {
    // reqwest is built without a crypto provider; install ring once per process. An error
    // means a provider is already installed, which is fine.
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("atlas-tutor/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| AdapterError::Network)
}

/// `endpoint` + `path`, with exactly one slash between them.
pub(crate) fn join(endpoint: &str, path: &str) -> String {
    format!("{}{}", endpoint.trim_end_matches('/'), path)
}

/// A header carrying a secret, marked sensitive so the HTTP stack never prints it.
pub(crate) fn secret_header(
    headers: &mut HeaderMap,
    name: &'static str,
    prefix: &str,
    secret: &Secret,
) -> Result<(), AdapterError> {
    let mut v = HeaderValue::from_str(&format!("{prefix}{}", secret.expose()))
        .map_err(|_| AdapterError::MissingKey)?;
    v.set_sensitive(true);
    headers.insert(HeaderName::from_static(name), v);
    Ok(())
}

/// Posts a JSON body and returns the streaming response, or a fixed error. The response
/// body of a failed request is never read (it may echo the request).
pub(crate) async fn post(
    client: &reqwest::Client,
    url: &str,
    headers: HeaderMap,
    body: String,
) -> Result<reqwest::Response, AdapterError> {
    let resp = client
        .post(url)
        .headers(headers)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|_| AdapterError::Network)?;
    let status = resp.status();
    if status.is_redirection() {
        return Err(AdapterError::Redirect);
    }
    if !status.is_success() {
        return Err(AdapterError::Status {
            status: status.as_u16(),
        });
    }
    Ok(resp)
}

/// Largest response body read from an API (SSE framing and usage events included).
pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

/// Reads the body line by line, at most [`MAX_RESPONSE_BYTES`]. `f` returns `Ok(true)` to stop early (end marker seen).
pub(crate) async fn lines(
    resp: reqwest::Response,
    mut f: impl FnMut(String) -> Result<bool, AdapterError>,
) -> Result<(), AdapterError> {
    let mut split = LineSplitter::new();
    let mut body = resp.bytes_stream();
    let mut total = 0usize;
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|_| AdapterError::Network)?;
        total = total.saturating_add(chunk.len());
        if total > MAX_RESPONSE_BYTES {
            return Err(AdapterError::TooLarge);
        }
        for line in split.push(&chunk)? {
            if f(line)? {
                return Ok(());
            }
        }
    }
    if let Some(rest) = split.finish()? {
        f(rest)?;
    }
    // An empty line flushes a pending SSE event at the end of the stream.
    f(String::new())?;
    Ok(())
}
