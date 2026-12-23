//! Credentials (D-32): session memory by default. [`SecretStore`] is the seam for the
//! optional OS keyring of a later stage, which needs its own consent; this crate ships
//! only [`MemoryStore`]. A [`Secret`] never prints, and every error text that could carry
//! one passes [`redact`] first.

use std::collections::BTreeMap;
use std::fmt;

/// A credential held in memory. `Debug` and `Display` print `Secret(***)`; the bytes are
/// overwritten on drop (best effort: copies made by the HTTP stack are outside our reach).
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Vec<u8>);

impl Secret {
    /// Wraps a credential. Surrounding whitespace (a pasted newline) is removed.
    pub fn new(value: impl Into<String>) -> Secret {
        Secret(value.into().trim().as_bytes().to_vec())
    }

    /// The credential, for the one place that sends it (a request header or a child
    /// environment variable).
    pub fn expose(&self) -> &str {
        // Built from a `String`, so always UTF-8.
        std::str::from_utf8(&self.0).unwrap_or("")
    }

    /// Whether the secret is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        for b in self.0.iter_mut() {
            *b = 0;
        }
        std::hint::black_box(&self.0);
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

/// Where credentials live. Keys are provider profile IDs chosen by the host.
pub trait SecretStore: Send + Sync {
    /// The credential of a profile.
    fn get(&self, profile: &str) -> Option<Secret>;
    /// Stores a credential.
    fn set(&mut self, profile: &str, secret: Secret);
    /// Forgets a credential.
    fn remove(&mut self, profile: &str);
    /// Whether credentials survive a restart. `false` for [`MemoryStore`]; a keyring store
    /// returns `true` and may only be used after the learner's separate consent (D-32).
    fn persistent(&self) -> bool;
}

/// Session memory: forgotten when the app quits.
#[derive(Default)]
pub struct MemoryStore {
    items: BTreeMap<String, Secret>,
}

impl fmt::Debug for MemoryStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryStore")
            .field("profiles", &self.items.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl SecretStore for MemoryStore {
    fn get(&self, profile: &str) -> Option<Secret> {
        self.items.get(profile).cloned()
    }
    fn set(&mut self, profile: &str, secret: Secret) {
        self.items.insert(profile.to_string(), secret);
    }
    fn remove(&mut self, profile: &str) {
        self.items.remove(profile);
    }
    fn persistent(&self) -> bool {
        false
    }
}

const REDACTED: &str = "[redacted]";

/// Removes every given secret and anything that looks like a bearer token or an API key
/// (`sk-…`, `sk-ant-…`, `AIza…`, `Bearer …`) from `text`.
pub fn redact(text: &str, secrets: &[&Secret]) -> String {
    let mut out = text.to_string();
    for s in secrets {
        let v = s.expose();
        if v.len() >= 4 {
            out = out.replace(v, REDACTED);
        }
    }
    redact_patterns(&out)
}

fn redact_patterns(text: &str) -> String {
    let token_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    'outer: while !rest.is_empty() {
        // Keys: a run of letters, digits, `-` and `_`.
        for prefix in ["sk-", "AIza"] {
            if rest.starts_with(prefix) {
                let after = &rest[prefix.len()..];
                let n = after.find(|c: char| !token_char(c)).unwrap_or(after.len());
                if n >= 8 {
                    out.push_str(REDACTED);
                    rest = &after[n..];
                    continue 'outer;
                }
            }
        }
        // Bearer tokens and key headers: to the next whitespace, so a JWT is consumed
        // through all its dots (stage 05 follow-up 4), whatever characters it holds.
        for prefix in ["Bearer ", "bearer ", "x-api-key: "] {
            if rest.starts_with(prefix) {
                let after = &rest[prefix.len()..];
                let n = after.find(char::is_whitespace).unwrap_or(after.len());
                if n >= 8 {
                    out.push_str(REDACTED);
                    rest = &after[n..];
                    continue 'outer;
                }
            }
        }
        // A bare JWT (`eyJ...` header, payload and signature joined by dots).
        if rest.starts_with("eyJ") {
            let n = rest
                .find(|c: char| !(token_char(c) || c == '.'))
                .unwrap_or(rest.len());
            if n >= 8 && rest[..n].matches('.').count() >= 2 {
                out.push_str(REDACTED);
                rest = &rest[n..];
                continue 'outer;
            }
        }
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            out.push(c);
        }
        rest = chars.as_str();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_never_prints() {
        let s = Secret::new(" sk-ant-api03-ABCDEFGHIJKLMNOP\n");
        assert_eq!(format!("{s:?} {s}"), "Secret(***) ***");
        assert_eq!(s.expose(), "sk-ant-api03-ABCDEFGHIJKLMNOP");
    }

    #[test]
    fn redaction() {
        let s = Secret::new("hunter2-secret");
        let t = redact(
            "key hunter2-secret and sk-proj-1234567890abc, Bearer abcdefghijk, sk-x",
            &[&s],
        );
        assert!(!t.contains("hunter2"));
        assert!(!t.contains("sk-proj"));
        assert!(!t.contains("abcdefghijk"));
        assert!(t.contains("sk-x"), "short fragments stay: {t}");
    }

    #[test]
    fn a_jwt_is_consumed_through_its_dots() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
        let t = redact(&format!("Authorization: Bearer {jwt} next"), &[]);
        assert_eq!(t, "Authorization: [redacted] next");
        let t = redact(&format!("x-api-key: {jwt}\nrest"), &[]);
        assert_eq!(t, "[redacted]\nrest");
        // Without the prefix, the dotted token shape is still recognised.
        let t = redact(&format!("token={jwt};"), &[]);
        assert_eq!(t, "token=[redacted];");
        let t = redact(&format!("Bearer {jwt}"), &[]);
        for part in jwt.split('.') {
            assert!(!t.contains(part));
        }
        // Plain words and short dotted text stay.
        assert_eq!(
            redact("eyJ.a.b and e.g. Bearer x", &[]),
            "eyJ.a.b and e.g. Bearer x"
        );
    }

    #[test]
    fn memory_store_is_not_persistent() {
        let mut m = MemoryStore::default();
        m.set("anthropic", Secret::new("k-123456"));
        assert_eq!(
            m.get("anthropic").map(|s| s.expose().to_string()),
            Some("k-123456".into())
        );
        assert!(!format!("{m:?}").contains("k-123456"));
        m.remove("anthropic");
        assert!(m.get("anthropic").is_none());
        assert!(!m.persistent());
    }
}
