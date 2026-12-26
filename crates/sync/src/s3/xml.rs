//! The two XML answers the client reads. The input is untrusted: its size is bounded by the
//! caller, nothing but the predefined entities is resolved, and a document that is not
//! complete is no document.

use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::Event;

const MAX_DEPTH: usize = 16;

/// One page of ListObjectsV2.
#[derive(Debug, Default)]
pub(super) struct Page {
    pub keys: Vec<String>,
    pub prefixes: Vec<String>,
    /// The token of the next page, when there is one.
    pub next: Option<String>,
}

pub(super) fn list_page(body: &[u8]) -> Option<Page> {
    let mut page = Page::default();
    let mut truncated = None;
    let mut token = None;
    let mut is_listing = false;
    walk(body, |path, text| match path {
        "ListBucketResult" => is_listing = true,
        "ListBucketResult/Contents/Key" => page.keys.push(text),
        "ListBucketResult/CommonPrefixes/Prefix" => page.prefixes.push(text),
        "ListBucketResult/IsTruncated" => truncated = text.trim().parse::<bool>().ok(),
        "ListBucketResult/NextContinuationToken" => token = Some(text),
        _ => {}
    })?;
    if !is_listing {
        return None;
    }
    // Guessing "no more pages" would hide objects.
    if truncated? {
        page.next = Some(token.filter(|t| !t.is_empty())?);
    }
    Some(page)
}

/// `<Error><Code>…</Code></Error>`.
pub(super) fn error_code(body: &[u8]) -> Option<String> {
    let mut code = None;
    walk(body, |path, text| {
        if path == "Error/Code" {
            code = Some(text);
        }
    })?;
    code
}

/// Calls `element` with the path and the text of every element as it closes.
fn walk(body: &[u8], mut element: impl FnMut(&str, String)) -> Option<()> {
    let mut reader = Reader::from_str(std::str::from_utf8(body).ok()?);
    let mut path = String::new();
    let mut lengths = Vec::new();
    let mut text = String::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(start) => {
                if lengths.len() == MAX_DEPTH {
                    return None;
                }
                lengths.push(path.len());
                if !path.is_empty() {
                    path.push('/');
                }
                path.push_str(start.local_name().as_ref());
                text.clear();
            }
            Event::Empty(empty) => {
                let name = empty.local_name();
                let separator = if path.is_empty() { "" } else { "/" };
                element(
                    &format!("{path}{separator}{}", name.as_ref()),
                    String::new(),
                );
            }
            Event::End(_) => {
                element(&path, std::mem::take(&mut text));
                path.truncate(lengths.pop()?);
            }
            Event::Text(part) => text.push_str(&part.xml10_content()),
            Event::CData(part) => text.push_str(&part.xml10_content()),
            Event::GeneralRef(entity) => match entity.resolve_char_ref().ok()? {
                Some(c) => text.push(c),
                None => text.push_str(resolve_predefined_entity(&entity)?),
            },
            // S3 never sends one, and it is where XML attacks start.
            Event::DocType(_) => return None,
            Event::Eof => return lengths.is_empty().then_some(()),
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entities_are_decoded() {
        let page = list_page(
            b"<?xml version=\"1.0\"?><ListBucketResult xmlns=\"x\"><Prefix>p</Prefix><IsTruncated>false</IsTruncated><Contents><Key>a&amp;b&lt;&#x41;&#66; c</Key></Contents><Contents><Key><![CDATA[<d>]]></Key></Contents></ListBucketResult>",
        )
        .unwrap();
        assert_eq!(page.keys, ["a&b<AB c", "<d>"]);
        assert!(page.prefixes.is_empty() && page.next.is_none());
    }

    #[test]
    fn anything_incomplete_or_odd_is_refused() {
        let deep = "<a>".repeat(100);
        for body in [
            "",
            "plain text",
            "<html><body>Sign in to the network</body></html>",
            "<ListBucketResult><IsTruncated>false</IsTruncated>",
            "<ListBucketResult><Contents><Key>a</Key></Contents></ListBucketResult>",
            "<ListBucketResult><IsTruncated>true</IsTruncated></ListBucketResult>",
            "<ListBucketResult><IsTruncated>false</IsTruncated></Other>",
            "<ListBucketResult><IsTruncated>false</IsTruncated><Contents><Key>&nope;</Key></Contents></ListBucketResult>",
            "<!DOCTYPE x [<!ENTITY a \"b\">]><ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>",
            "</a>",
            deep.as_str(),
        ] {
            assert!(list_page(body.as_bytes()).is_none(), "{body}");
        }
        assert!(list_page(&[0xff, 0xfe]).is_none());
    }
}
