//! A bucket in memory on loopback, for the sync tests and for trying the form without a real
//! one: `cargo run -p atlas-desktop --example fake_bucket` prints the address. It answers the
//! five requests the client makes and checks no signature.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};

/// One request as the bucket sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// `GET`, `PUT` or `HEAD`.
    pub method: String,
    /// Object name; empty for a listing.
    pub key: String,
    /// The prefix of a listing.
    pub prefix: String,
}

/// What a fault does with a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Answers this status and S3 error code; nothing is stored.
    Refuse(u16, &'static str),
    /// Closes the connection before anything is stored.
    Drop,
    /// Stores the object, then closes the connection: the answer is lost.
    StoreAndDrop,
}

type Rule = Box<dyn FnMut(&Seen) -> Option<Fault> + Send>;

#[derive(Default)]
struct State {
    objects: BTreeMap<String, Vec<u8>>,
    seen: Vec<Seen>,
    rule: Option<Rule>,
}

/// The bucket. Its name is `test`; clones share it.
#[derive(Clone)]
#[allow(missing_debug_implementations)]
pub struct FakeBucket {
    /// `http://127.0.0.1:<port>`.
    pub endpoint: String,
    state: Arc<Mutex<State>>,
}

impl FakeBucket {
    /// Starts an empty bucket.
    pub fn start() -> FakeBucket {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let state = shared.clone();
                std::thread::spawn(move || serve(stream, &state));
            }
        });
        FakeBucket { endpoint, state }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Every object by name.
    pub fn objects(&self) -> BTreeMap<String, Vec<u8>> {
        self.lock().objects.clone()
    }

    /// Changes the stored objects directly.
    pub fn edit(&self, f: impl FnOnce(&mut BTreeMap<String, Vec<u8>>)) {
        f(&mut self.lock().objects);
    }

    /// The requests since the last call.
    pub fn take_seen(&self) -> Vec<Seen> {
        std::mem::take(&mut self.lock().seen)
    }

    /// Asked for every request until replaced; `None` lets it through.
    pub fn on_request(&self, rule: impl FnMut(&Seen) -> Option<Fault> + Send + 'static) {
        self.lock().rule = Some(Box::new(rule));
    }

    /// Lets everything through again.
    pub fn heal(&self) {
        self.lock().rule = None;
    }
}

fn decode(text: &str) -> String {
    let (mut out, mut rest) = (Vec::new(), text.as_bytes());
    while let Some((&b, tail)) = rest.split_first() {
        let hex = (b == b'%' && tail.len() >= 2)
            .then(|| std::str::from_utf8(&tail[..2]).ok())
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b));
        rest = if hex.is_some() { &tail[2..] } else { tail };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn serve(stream: TcpStream, state: &Mutex<State>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut stream = stream;
    // The client keeps connections open.
    while let Some(()) = one(&mut reader, &mut stream, state) {}
}

fn one(
    reader: &mut BufReader<TcpStream>,
    stream: &mut TcpStream,
    state: &Mutex<State>,
) -> Option<()> {
    let mut line = String::new();
    if reader.read_line(&mut line).ok()? == 0 {
        return None;
    }
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next()?.to_owned(), parts.next()?.to_owned());
    let (mut length, mut only_new) = (0, false);
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim().to_ascii_lowercase();
        if header.is_empty() {
            break;
        }
        if let Some(n) = header.strip_prefix("content-length:") {
            length = n.trim().parse().ok()?;
        }
        only_new |= header.starts_with("if-none-match:");
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let path = decode(path);
    let bucket = path.strip_prefix("/test");
    let key = bucket.unwrap_or("").trim_start_matches('/').to_owned();
    let query: BTreeMap<String, String> = query
        .split('&')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (decode(k), decode(v)))
        .collect();
    let get = |name: &str| query.get(name).cloned().unwrap_or_default();
    let seen = Seen {
        method: method.clone(),
        key: key.clone(),
        prefix: get("prefix"),
    };
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    state.seen.push(seen.clone());
    let fault = state.rule.as_mut().and_then(|rule| rule(&seen));
    let (status, answer) = match (fault, method.as_str()) {
        (Some(Fault::Drop), _) => return None,
        (Some(Fault::Refuse(status, code)), _) => (status, error(code)),
        _ if bucket.is_none() => (404, error("NoSuchBucket")),
        (_, "PUT") if only_new && state.objects.contains_key(&key) => {
            (412, error("PreconditionFailed"))
        }
        (_, "PUT") => {
            state.objects.insert(key, body);
            (200, Vec::new())
        }
        (_, "GET") if key.is_empty() => (200, list(&state.objects, &query)),
        (_, "GET" | "HEAD") => match state.objects.get(&key) {
            Some(bytes) => (200, bytes.clone()),
            None => (404, error("NoSuchKey")),
        },
        _ => (405, error("MethodNotAllowed")),
    };
    drop(state);
    if fault == Some(Fault::StoreAndDrop) {
        return None;
    }
    write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\n\r\n",
        answer.len()
    )
    .ok()?;
    if method != "HEAD" {
        stream.write_all(&answer).ok()?;
    }
    stream.flush().ok()
}

fn error(code: &str) -> Vec<u8> {
    format!("<Error><Code>{code}</Code></Error>").into_bytes()
}

/// ListObjectsV2 in one page. Object names here never need escaping in XML.
fn list(objects: &BTreeMap<String, Vec<u8>>, query: &BTreeMap<String, String>) -> Vec<u8> {
    let get = |name: &str| query.get(name).map(String::as_str).unwrap_or_default();
    let (prefix, after) = (get("prefix"), get("start-after"));
    let (mut keys, mut dirs) = (String::new(), BTreeSet::new());
    for key in objects.keys().filter(|k| k.starts_with(prefix)) {
        if key.as_str() <= after {
            continue;
        }
        match key[prefix.len()..].split_once('/') {
            Some((dir, _)) if !get("delimiter").is_empty() => {
                dirs.insert(format!("{prefix}{dir}/"));
            }
            _ => keys += &format!("<Contents><Key>{key}</Key></Contents>"),
        }
    }
    for dir in dirs {
        keys += &format!("<CommonPrefixes><Prefix>{dir}</Prefix></CommonPrefixes>");
    }
    format!("<ListBucketResult><IsTruncated>false</IsTruncated>{keys}</ListBucketResult>")
        .into_bytes()
}

fn main() {
    let bucket = FakeBucket::start();
    println!("fake-bucket listening {} bucket test", bucket.endpoint);
    let _ = std::io::stdout().flush();
    loop {
        std::thread::park();
    }
}
