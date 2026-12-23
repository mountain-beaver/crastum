//! The client against a small in-process server on 127.0.0.1, which checks every
//! signature the way a real one does.

use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

use super::*;

const KEY: &str = "AKIDTEST";
const SECRET: &str = "secret/with+marks";

#[derive(Debug, Clone)]
struct Seen {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

struct Answer {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
    framing: Framing,
}

enum Framing {
    Length,
    Chunked,
    /// Promises more than it sends, then hangs up.
    Cut,
}

fn answer(status: u16, body: impl Into<Vec<u8>>) -> Answer {
    Answer {
        status,
        headers: Vec::new(),
        body: body.into(),
        framing: Framing::Length,
    }
}

fn error(status: u16, code: &str) -> Answer {
    answer(
        status,
        format!("<?xml version=\"1.0\"?><Error><Code>{code}</Code><Message>x</Message></Error>"),
    )
}

fn listing(keys: &[&str], prefixes: &[&str], next: Option<&str>) -> Answer {
    let mut xml = String::from("<ListBucketResult><Prefix>ignored/</Prefix>");
    for key in keys {
        xml += &format!("<Contents><Key>{key}</Key><Size>1</Size></Contents>");
    }
    for prefix in prefixes {
        xml += &format!("<CommonPrefixes><Prefix>{prefix}</Prefix></CommonPrefixes>");
    }
    xml += &format!("<IsTruncated>{}</IsTruncated>", next.is_some());
    if let Some(next) = next {
        xml += &format!("<NextContinuationToken>{next}</NextContinuationToken>");
    }
    answer(200, xml + "</ListBucketResult>")
}

fn decode(text: &str) -> String {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next().unwrap(), bytes.next().unwrap()];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap());
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).unwrap()
}

/// Rebuilds the canonical request from what arrived, as S3 does.
fn signature_holds(seen: &Seen) -> bool {
    let auth = seen.header("authorization").unwrap_or_default();
    let Some((_, rest)) = auth.split_once("SignedHeaders=") else {
        return false;
    };
    let Some((names, _)) = rest.split_once(",Signature=") else {
        return false;
    };
    let headers: Vec<(&str, &str)> = names
        .split(';')
        .map(|n| (n, seen.header(n).unwrap_or_default()))
        .collect();
    let path = sigv4::uri_encode(&decode(&seen.path), true);
    let params: Vec<(&str, &str)> = seen
        .query
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let hash = crate::hex(&Sha256::digest(&seen.body));
    let expected = sigv4::Canonical {
        method: &seen.method,
        path: &path,
        query: &sigv4::canonical_query(&params),
        headers: &headers,
        payload_hash: &hash,
    }
    .authorization(
        seen.header("x-amz-date").unwrap_or_default(),
        "auto",
        KEY,
        SECRET,
    );
    ["host", "x-amz-date", "x-amz-content-sha256"]
        .iter()
        .all(|n| names.split(';').any(|s| s == *n))
        && seen.header("x-amz-content-sha256") == Some(hash.as_str())
        && expected.as_deref() == Some(auth)
}

type Log = Arc<Mutex<Vec<Seen>>>;

/// `handler` gets the number of the request, from 0.
async fn serve(handler: impl Fn(usize, &Seen) -> Answer + Send + Sync + 'static) -> (String, Log) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let log = Log::default();
    let handler = Arc::new(handler);
    let shared = log.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (handler, log) = (handler.clone(), shared.clone());
            tokio::spawn(async move {
                let mut stream = BufReader::new(stream);
                loop {
                    let mut line = String::new();
                    if stream.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    let mut words = line.split(' ');
                    let method = words.next().unwrap().to_owned();
                    let target = words.next().unwrap().to_owned();
                    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
                    let mut seen = Seen {
                        method,
                        path: path.to_owned(),
                        query: query
                            .split('&')
                            .filter(|p| !p.is_empty())
                            .map(|p| p.split_once('=').unwrap_or((p, "")))
                            .map(|(k, v)| (decode(k), decode(v)))
                            .collect(),
                        headers: Vec::new(),
                        body: Vec::new(),
                    };
                    loop {
                        let mut line = String::new();
                        stream.read_line(&mut line).await.unwrap();
                        let Some((name, value)) = line.trim_end().split_once(':') else {
                            break;
                        };
                        seen.headers
                            .push((name.to_ascii_lowercase(), value.trim().to_owned()));
                    }
                    let length = seen
                        .header("content-length")
                        .map_or(0, |v| v.parse().unwrap());
                    seen.body = vec![0; length];
                    stream.read_exact(&mut seen.body).await.unwrap();
                    let number = {
                        let mut log = log.lock().unwrap();
                        log.push(seen.clone());
                        log.len() - 1
                    };
                    let reply = if signature_holds(&seen) {
                        handler(number, &seen)
                    } else {
                        error(403, "SignatureDoesNotMatch")
                    };
                    let mut head = format!("HTTP/1.1 {} X\r\n", reply.status);
                    for (name, value) in &reply.headers {
                        head += &format!("{name}: {value}\r\n");
                    }
                    let mut body = if seen.method == "HEAD" {
                        Vec::new()
                    } else {
                        reply.body.clone()
                    };
                    match reply.framing {
                        Framing::Length => {
                            head += &format!("content-length: {}\r\n", reply.body.len());
                        }
                        Framing::Chunked => {
                            head += "transfer-encoding: chunked\r\n";
                            let mut chunked = format!("{:x}\r\n", body.len()).into_bytes();
                            chunked.extend_from_slice(&body);
                            chunked.extend_from_slice(b"\r\n0\r\n\r\n");
                            body = chunked;
                        }
                        Framing::Cut => {
                            head += &format!("content-length: {}\r\n", body.len() + 10);
                        }
                    }
                    let mut out = (head + "\r\n").into_bytes();
                    out.extend(body);
                    if stream.write_all(&out).await.is_err() {
                        return;
                    }
                    if matches!(reply.framing, Framing::Cut) {
                        return;
                    }
                }
            });
        }
    });
    (url, log)
}

fn bucket(url: &str) -> Bucket {
    Bucket::new(
        Endpoint::parse(url).unwrap(),
        "my-bucket",
        "auto",
        Credentials {
            access_key_id: KEY.into(),
            secret_access_key: SECRET.into(),
        },
    )
    .unwrap()
}

fn seen(log: &Log) -> Vec<Seen> {
    log.lock().unwrap().clone()
}

#[test]
fn endpoints() {
    for ok in [
        "https://account.r2.cloudflarestorage.com",
        "https://account.r2.cloudflarestorage.com/",
        "https://host:9000/s3/v1/",
        "http://127.0.0.1:9000",
        "http://localhost",
        "http://[::1]:9000",
    ] {
        assert!(Endpoint::parse(ok).is_ok(), "{ok}");
    }
    for bad in [
        "",
        "account.r2.cloudflarestorage.com",
        "http://example.com",
        "http://10.0.0.1",
        "http://127.0.0.1.example.com",
        "ftp://127.0.0.1",
        "file:///tmp",
        "https://user@host",
        "https://user:pw@host",
        "https://host?x=1",
        "https://host?",
        "https://host#f",
        "https://host/a b",
        "https://host/a//b",
    ] {
        assert_eq!(Endpoint::parse(bad), Err(ConfigError::Endpoint), "{bad}");
    }
    let e = Endpoint::parse("https://Host.example:443/p/").unwrap();
    assert_eq!(
        (e.origin.as_str(), e.host.as_str(), e.path.as_str()),
        ("https://host.example", "host.example", "/p")
    );
}

#[test]
fn settings_are_checked_and_secrets_never_print() {
    let endpoint = Endpoint::parse("https://host").unwrap();
    let make = |name: &str, region: &str, key: &str, secret: &str| {
        Bucket::new(
            endpoint.clone(),
            name,
            region,
            Credentials {
                access_key_id: key.into(),
                secret_access_key: secret.into(),
            },
        )
    };
    let ok = make("a.b-1", "us-east-1", "KEYID", "hidden-value").unwrap();
    assert!(!format!("{ok:?} {:?}", ok.credentials).contains("hidden-value"));
    assert!(!format!("{ok:?} {:?}", ok.credentials).contains("KEYID"));
    for name in [
        "ab",
        "Ab1",
        "-ab",
        "ab-",
        "a..b",
        "a/b",
        "a_b",
        &"a".repeat(64),
    ] {
        assert_eq!(
            make(name, "auto", "k", "s").unwrap_err(),
            ConfigError::Bucket
        );
    }
    for region in ["", "a/b", "a b"] {
        assert_eq!(
            make("abc", region, "k", "s").unwrap_err(),
            ConfigError::Region
        );
    }
    for (key, secret) in [
        ("", "s"),
        ("k", ""),
        ("a/b", "s"),
        ("a,b", "s"),
        ("k", "s\n"),
    ] {
        assert_eq!(
            make("abc", "auto", key, secret).unwrap_err(),
            ConfigError::Credentials
        );
    }
}

#[tokio::test]
async fn get_reads_within_the_limit() {
    let (url, log) = serve(|_, _| answer(200, "0123456789")).await;
    let b = bucket(&url);
    assert_eq!(
        b.get("ops/d/a b+$é.bin", 10).await,
        Ok(Some(b"0123456789".to_vec()))
    );
    assert_eq!(b.get("k", 9).await, Err(S3Error::TooLarge));
    let first = &seen(&log)[0];
    assert_eq!(first.path, "/my-bucket/ops/d/a%20b%2B%24%C3%A9.bin");
    assert_eq!(first.header("user-agent"), Some("Crastum"));
}

#[tokio::test]
async fn the_limit_holds_without_a_declared_length() {
    let (url, _) = serve(|_, _| Answer {
        framing: Framing::Chunked,
        ..answer(200, vec![b'x'; 100_000])
    })
    .await;
    let b = bucket(&url);
    assert_eq!(b.get("k", 99_999).await, Err(S3Error::TooLarge));
    assert_eq!(b.get("k", 100_000).await.unwrap().unwrap().len(), 100_000);
}

#[tokio::test]
async fn a_cut_body_is_not_an_object() {
    let (url, _) = serve(|_, _| Answer {
        framing: Framing::Cut,
        ..answer(200, "half")
    })
    .await;
    assert_eq!(bucket(&url).get("k", 100).await, Err(S3Error::Offline));
}

#[test]
fn a_slow_line_gets_time_for_a_full_batch() {
    assert_eq!(upload_time(0), Duration::from_secs(120));
    // 4 MiB at 64 kbit/s.
    assert!(upload_time(4 * 1024 * 1024) >= Duration::from_secs(512));
}

#[tokio::test]
async fn refusals_are_told_apart() {
    let (url, _) = serve(|_, seen| match seen.path.rsplit('/').next().unwrap() {
        "no-key" => error(404, "NoSuchKey"),
        "no-bucket" => error(404, "NoSuchBucket"),
        "no-code" => answer(404, "<html>not found</html>"),
        "denied" => error(403, "AccessDenied"),
        "token" => error(401, "Unauthorized"),
        "busy" => error(503, "SlowDown"),
        "broken" => answer(500, ""),
        "many" => answer(429, ""),
        "moved" => Answer {
            headers: vec![("location", "/elsewhere".into())],
            ..answer(307, "")
        },
        _ => answer(204, ""),
    })
    .await;
    let b = bucket(&url);
    assert_eq!(b.get("no-key", 10).await, Ok(None));
    for (key, want) in [
        ("no-bucket", S3Error::BucketMissing),
        ("no-code", S3Error::Unexpected),
        ("denied", S3Error::AccessDenied),
        ("token", S3Error::AccessDenied),
        ("busy", S3Error::Server),
        ("broken", S3Error::Server),
        ("many", S3Error::Server),
        ("moved", S3Error::Unexpected),
        ("empty", S3Error::Unexpected),
    ] {
        assert_eq!(b.get(key, 10).await, Err(want), "{key}");
    }
    assert_eq!(b.put_new("denied", b"x").await, Err(S3Error::AccessDenied));
    assert_eq!(
        b.put_new("no-bucket", b"x").await,
        Err(S3Error::BucketMissing)
    );
    assert_eq!(b.get("a/../b", 10).await, Err(S3Error::Unexpected));
}

#[tokio::test]
async fn no_server_is_offline() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let b = bucket(&url);
    assert_eq!(b.get("k", 10).await, Err(S3Error::Offline));
    assert_eq!(b.put_new("k", b"x").await, Err(S3Error::Offline));
    assert_eq!(b.list("ops/", None).await, Err(S3Error::Offline));
}

#[tokio::test]
async fn put_new_never_overwrites() {
    let (url, log) = serve(|_, seen| match seen.path.rsplit('/').next().unwrap() {
        "taken" => error(412, "PreconditionFailed"),
        "racing" => error(409, "ConditionalRequestConflict"),
        _ => answer(200, ""),
    })
    .await;
    let b = bucket(&url);
    assert_eq!(b.put_new("free", b"data").await, Ok(PutOutcome::Created));
    assert_eq!(b.put_new("taken", b"data").await, Ok(PutOutcome::Exists));
    assert_eq!(b.put_new("racing", b"data").await, Ok(PutOutcome::Exists));
    let log = seen(&log);
    assert_eq!(log.len(), 3);
    assert_eq!(log[0].header("if-none-match"), Some("*"));
    assert_eq!(log[0].body, b"data");
}

#[tokio::test]
async fn without_the_header_it_looks_before_writing() {
    let (url, log) = serve(|_, seen| {
        let key = seen.path.rsplit('/').next().unwrap();
        match seen.method.as_str() {
            "PUT" if seen.header("if-none-match").is_some() => error(501, "NotImplemented"),
            "HEAD" if key == "there" => answer(200, ""),
            "HEAD" if key == "hidden" => answer(403, ""),
            "HEAD" => answer(404, ""),
            _ => answer(200, ""),
        }
    })
    .await;
    let b = bucket(&url);
    let methods = |log: &Log| {
        let all = log.lock().unwrap().drain(..).collect::<Vec<_>>();
        all.into_iter().map(|s| s.method).collect::<Vec<_>>()
    };
    assert_eq!(b.put_new("there", b"x").await, Ok(PutOutcome::Exists));
    assert_eq!(methods(&log), ["PUT", "HEAD"]);
    assert_eq!(b.put_new("hidden", b"x").await, Err(S3Error::AccessDenied));
    assert_eq!(methods(&log), ["PUT", "HEAD"]);
    assert_eq!(b.put_new("free", b"x").await, Ok(PutOutcome::Created));
    let last = seen(&log).pop().unwrap();
    assert_eq!(last.header("if-none-match"), None);
    assert_eq!(last.body, b"x");
    assert_eq!(methods(&log), ["PUT", "HEAD", "PUT"]);
}

fn skewed() -> Answer {
    Answer {
        headers: vec![("date", "Fri, 24 May 2013 00:00:00 GMT".into())],
        ..error(403, "RequestTimeTooSkewed")
    }
}

#[tokio::test]
async fn a_wrong_clock_is_corrected_once_and_remembered() {
    let (url, log) = serve(|n, _| if n == 0 { skewed() } else { answer(200, "ok") }).await;
    let b = bucket(&url);
    assert_eq!(b.get("k", 10).await, Ok(Some(b"ok".to_vec())));
    assert_eq!(b.get("k", 10).await, Ok(Some(b"ok".to_vec())));
    let dates: Vec<String> = seen(&log)
        .iter()
        .map(|s| s.header("x-amz-date").unwrap().to_owned())
        .collect();
    assert_eq!(dates.len(), 3);
    assert!(!dates[0].starts_with("2013"));
    assert!(dates[1].starts_with("20130524T0000"), "{dates:?}");
    assert!(dates[2].starts_with("20130524T0000"), "{dates:?}");
}

#[tokio::test]
async fn a_second_clock_refusal_is_reported() {
    let (url, log) = serve(|_, _| skewed()).await;
    assert_eq!(
        bucket(&url).put_new("k", b"x").await,
        Err(S3Error::ClockSkew)
    );
    assert_eq!(seen(&log).len(), 2);
}

#[tokio::test]
async fn a_listing_follows_every_page() {
    let (url, log) = serve(|_, seen| match seen.param("continuation-token") {
        None => listing(&["ops/d/1", "ops/d/2&amp;"], &[], Some("t+1/=")),
        Some("t+1/=") => listing(&["ops/d/3"], &[], None),
        _ => answer(400, ""),
    })
    .await;
    let b = bucket(&url);
    assert_eq!(
        b.list("ops/d/", Some("ops/d/0")).await.unwrap(),
        ["ops/d/1", "ops/d/2&", "ops/d/3"]
    );
    let log = seen(&log);
    assert_eq!(log[0].path, "/my-bucket");
    assert_eq!(log[0].param("list-type"), Some("2"));
    assert_eq!(log[0].param("prefix"), Some("ops/d/"));
    assert_eq!(log[0].param("start-after"), Some("ops/d/0"));
    assert_eq!(log[0].param("delimiter"), None);
    assert_eq!(log[1].param("prefix"), Some("ops/d/"));
}

#[tokio::test]
async fn folders_are_listed_page_by_page() {
    let (url, log) = serve(|n, _| match n {
        0 => listing(&["ops/stray"], &["ops/a/"], Some("next")),
        _ => listing(&[], &["ops/b/"], None),
    })
    .await;
    assert_eq!(
        bucket(&url).list_dirs("ops/").await.unwrap(),
        ["ops/a/", "ops/b/"]
    );
    assert_eq!(seen(&log)[0].param("delimiter"), Some("/"));
    assert_eq!(seen(&log)[1].param("delimiter"), Some("/"));
}

#[tokio::test]
async fn a_broken_listing_is_never_partial() {
    let (url, _) = serve(|_, seen| match seen.param("prefix").unwrap() {
        "again" => listing(&["a"], &[], Some("same")),
        "half" if seen.param("continuation-token").is_none() => listing(&["a"], &[], Some("t")),
        "half" => error(500, "InternalError"),
        "portal" => answer(200, "<html>Sign in</html>"),
        "gone" => error(404, "NoSuchBucket"),
        _ => answer(200, vec![b' '; MAX_LIST_BODY + 1]),
    })
    .await;
    let b = bucket(&url);
    for (prefix, want) in [
        ("again", S3Error::Unexpected),
        ("half", S3Error::Server),
        ("portal", S3Error::Unexpected),
        ("gone", S3Error::BucketMissing),
        ("huge", S3Error::TooLarge),
    ] {
        assert_eq!(b.list(prefix, None).await, Err(want), "{prefix}");
    }
}

#[tokio::test]
async fn a_listing_without_end_is_cut_off() {
    let (url, log) = serve(|n, _| listing(&[], &[], Some(&n.to_string()))).await;
    assert_eq!(
        bucket(&url).list("ops/", None).await,
        Err(S3Error::Unexpected)
    );
    assert_eq!(seen(&log).len(), MAX_PAGES);
}

/// The host runs these on a multi-threaded runtime.
#[test]
fn futures_can_cross_threads() {
    fn send<T: Send>(_: T) {}
    let b = bucket("https://host");
    send(b.get("k", 1));
    send(b.put_new("k", b""));
    send(b.list("", None));
    send(b.list_dirs(""));
}

#[test]
fn codes_are_the_documented_ones() {
    assert_eq!(
        [
            S3Error::Offline,
            S3Error::Server,
            S3Error::AccessDenied,
            S3Error::BucketMissing,
            S3Error::ClockSkew,
        ]
        .map(S3Error::code),
        [
            "offline",
            "server",
            "access_denied",
            "bucket_missing",
            "clock_skew"
        ]
    );
}
