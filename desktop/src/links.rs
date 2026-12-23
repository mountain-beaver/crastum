//! Links of a reply open in the learner's browser or mail program. A reply is a model's text,
//! so the host opens only `https` and `mailto`, and the page has no permission of its own.

use serde::Deserialize;

use crate::commands::{CommandError, logged};

/// Longest address that is opened.
const MAX_URL_BYTES: usize = 2048;

/// `{ url }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkRequest {
    /// The address.
    pub url: String,
}

/// The address as it is opened, or why it is not.
pub fn checked(url: &str) -> Result<String, CommandError> {
    let refused = || CommandError::invalid("url", "only https and mailto addresses are opened");
    if url.len() > MAX_URL_BYTES {
        return Err(refused());
    }
    let mut u = tauri::Url::parse(url).map_err(|_| refused())?;
    let ok = match u.scheme() {
        // A user name before the host makes an address look like another site.
        "https" => u.host_str().is_some() && u.username().is_empty() && u.password().is_none(),
        "mailto" => u.path().contains('@'),
        _ => false,
    };
    if u.scheme() == "mailto" {
        // Some mail programs take `attach=/path`: only a subject and a text go along.
        let kept: Vec<(String, String)> = u
            .query_pairs()
            .filter(|(k, _)| k.eq_ignore_ascii_case("subject") || k.eq_ignore_ascii_case("body"))
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        u.set_query(None);
        if !kept.is_empty() {
            // Mail programs read `+` as a plus sign, not as a space.
            let q = tauri::Url::parse_with_params("mailto:x", &kept).map_err(|_| refused())?;
            u.set_query(q.query().map(|q| q.replace('+', "%20")).as_deref());
        }
    }
    // The parsed form: whitespace and control characters are gone or escaped.
    if ok { Ok(u.into()) } else { Err(refused()) }
}

/// Opens an address outside the app.
#[tauri::command]
pub async fn open_link(request: LinkRequest) -> Result<(), CommandError> {
    let r = checked(&request.url).and_then(|url| {
        tauri_plugin_opener::open_url(url, None::<&str>).map_err(|_| CommandError::internal())
    });
    logged("open_link", r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mail_link_keeps_only_subject_and_text() {
        let url = "mailto:a@b.example?attach=/etc/passwd&subject=Hi%20there&cc=c@d.example";
        assert_eq!(
            checked(url).unwrap(),
            "mailto:a@b.example?subject=Hi%20there"
        );
        assert_eq!(
            checked("mailto:a@b.example?attachment=/x").unwrap(),
            "mailto:a@b.example"
        );
    }

    #[test]
    fn only_https_and_mail_addresses_are_opened() {
        for url in [
            "https://example.org/a?b=c#d",
            "HTTPS://example.org",
            "mailto:someone@example.org",
        ] {
            assert!(checked(url).is_ok(), "{url}");
        }
        for url in [
            "http://example.org",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,x",
            "smb://host/share",
            "vscode://open",
            "https://user:secret@example.org",
            "https://paypal.com@evil.example",
            "mailto:",
            "/usr/bin/true",
            "--help",
            "",
        ] {
            assert!(checked(url).is_err(), "{url}");
        }
        assert!(checked(&format!("https://e.org/{}", "a".repeat(3000))).is_err());
        assert_eq!(
            checked("https://e.org/a b\n").unwrap(),
            "https://e.org/a%20b"
        );
    }
}
