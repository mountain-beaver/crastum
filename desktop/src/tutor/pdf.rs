//! PDF text import for the library (stage 05ui): a file the learner picks in the native
//! open dialog, read with a size cap, its text extracted with `lopdf`, cleaned of control
//! characters and capped. The text is untrusted learner material: it is shown in the
//! import preview and only leaves the device when the learner sends a request.

use std::io::Read;
use std::path::Path;

use serde::Serialize;

/// Largest PDF read (bytes).
pub const MAX_PDF_BYTES: u64 = 32 * 1024 * 1024;
/// Largest text returned (characters); longer text is cut and `truncated` set.
pub const MAX_PDF_TEXT_CHARS: usize = 100_000;
/// Most pages read.
pub const MAX_PDF_PAGES: usize = 2000;

/// Text of an imported PDF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PdfText {
    /// File name only (never the folder).
    pub file_name: String,
    /// Pages in the document.
    pub pages: u32,
    /// Extracted text (control characters removed, at most [`MAX_PDF_TEXT_CHARS`]).
    pub text: String,
    /// The text was cut: longer than the cap, or pages were left unread.
    pub truncated: bool,
    /// Size of the file in bytes.
    pub bytes: u64,
}

/// Why a PDF could not be imported (reason codes of the stage 05ui contract).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfError {
    /// Not a readable PDF.
    NotPdf,
    /// A PDF without extractable text (for example a scan).
    NoText,
    /// Larger than [`MAX_PDF_BYTES`].
    TooLarge,
    /// The file could not be read.
    Io(std::io::ErrorKind),
}

impl PdfError {
    /// The reason code.
    pub fn code(self) -> &'static str {
        match self {
            PdfError::NotPdf => "not_pdf",
            PdfError::NoText => "no_text",
            PdfError::TooLarge => "too_large",
            PdfError::Io(_) => "file_failed",
        }
    }
}

/// Reads and extracts a PDF file.
pub fn read_pdf(path: &Path) -> Result<PdfText, PdfError> {
    let f = std::fs::File::open(path).map_err(|e| PdfError::Io(e.kind()))?;
    let len = f.metadata().map_err(|e| PdfError::Io(e.kind()))?.len();
    if len > MAX_PDF_BYTES {
        return Err(PdfError::TooLarge);
    }
    let mut buf = Vec::new();
    f.take(MAX_PDF_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| PdfError::Io(e.kind()))?;
    if buf.len() as u64 > MAX_PDF_BYTES {
        return Err(PdfError::TooLarge);
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("document.pdf")
        .to_owned();
    extract(&buf, &name)
}

/// Extracts the text of PDF bytes.
pub fn extract(bytes: &[u8], file_name: &str) -> Result<PdfText, PdfError> {
    if bytes.len() as u64 > MAX_PDF_BYTES {
        return Err(PdfError::TooLarge);
    }
    // The header may follow a little leading garbage (PDF 1.7 §7.5.2 allows it in the
    // first kilobyte); anything else is not a PDF.
    let head = &bytes[..bytes.len().min(1024)];
    if !head.windows(5).any(|w| w == b"%PDF-") {
        return Err(PdfError::NotPdf);
    }
    // A malformed document must never take the host down: a parser panic is a refusal.
    let parsed = std::panic::catch_unwind(|| {
        let doc = lopdf::Document::load_mem(bytes).map_err(|_| PdfError::NotPdf)?;
        let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
        let count = u32::try_from(pages.len()).unwrap_or(u32::MAX);
        // A page whose content cannot be decoded is skipped, not fatal.
        let (text, stopped) = gather(&pages, |p| doc.extract_text(&[p]).ok());
        Ok::<_, PdfError>((count, text, stopped))
    })
    .map_err(|_| PdfError::NotPdf)??;
    let (pages, raw, stopped) = parsed;
    let clean: String = raw
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect();
    let clean = clean.trim().to_owned();
    if clean.is_empty() {
        return Err(PdfError::NoText);
    }
    let truncated = stopped || clean.chars().count() > MAX_PDF_TEXT_CHARS;
    let text = if truncated {
        clean.chars().take(MAX_PDF_TEXT_CHARS).collect()
    } else {
        clean
    };
    Ok(PdfText {
        file_name: file_name.to_owned(),
        pages,
        text,
        truncated,
        bytes: bytes.len() as u64,
    })
}

/// Reads the text of `pages` in order, at most [`MAX_PDF_PAGES`] of them, and stops once more
/// than [`MAX_PDF_TEXT_CHARS`] characters are in. The flag is set when a page was left
/// unread (over the page cap, or after the stop), so the import says the text is cut.
fn gather(pages: &[u32], mut extract: impl FnMut(u32) -> Option<String>) -> (String, bool) {
    let mut text = String::new();
    let mut chars = 0usize;
    for (i, p) in pages.iter().enumerate() {
        if i == MAX_PDF_PAGES {
            return (text, true);
        }
        if let Some(t) = extract(*p) {
            chars += t.chars().count() + 1;
            text.push_str(&t);
            text.push('\n');
        }
        if chars > MAX_PDF_TEXT_CHARS {
            return (text, i + 1 < pages.len());
        }
    }
    (text, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PDF of `n` pages, each with one short Helvetica line (as tests/fixtures/make_pdfs.py).
    fn pages_pdf(n: usize) -> Vec<u8> {
        let font = 3 + 2 * n;
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + 2 * i)).collect();
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")),
        ];
        for i in 0..n {
            let stream = format!("BT /F1 12 Tf 72 720 Td (Page {}) Tj ET", i + 1);
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {} 0 R /Resources << /Font << /F1 {font} 0 R >> >> >>",
                4 + 2 * i
            ));
            objects.push(format!(
                "<< /Length {} >>\nstream\n{stream}\nendstream",
                stream.len()
            ));
        }
        objects.push(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_owned(),
        );
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
        );
        for off in offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    #[test]
    fn a_pdf_with_more_pages_than_the_cap_is_marked_truncated() {
        let short = extract(&pages_pdf(3), "short.pdf").unwrap();
        assert_eq!(short.pages, 3);
        assert!(!short.truncated);
        assert!(short.text.contains("Page 3"));
        let long = extract(&pages_pdf(MAX_PDF_PAGES + 1), "long.pdf").unwrap();
        assert_eq!(long.pages as usize, MAX_PDF_PAGES + 1);
        assert!(
            long.text.chars().count() < MAX_PDF_TEXT_CHARS,
            "the text alone is under the cap"
        );
        assert!(
            long.truncated,
            "the last page was dropped without saying so"
        );
    }

    #[test]
    fn pages_over_the_cap_mark_the_text_cut() {
        let pages: Vec<u32> = (1..=u32::try_from(MAX_PDF_PAGES).unwrap() + 1).collect();
        let mut read = 0;
        let (text, stopped) = gather(&pages, |p| {
            read += 1;
            Some(format!("p{p}"))
        });
        assert!(stopped, "a page over the cap was dropped silently");
        assert_eq!(read, MAX_PDF_PAGES);
        assert!(text.contains("p2000") && !text.contains("p2001"));
        // Exactly at the cap nothing is dropped.
        let (_, stopped) = gather(&pages[..MAX_PDF_PAGES], |p| Some(format!("p{p}")));
        assert!(!stopped);
    }

    #[test]
    fn stopping_on_the_raw_length_marks_the_text_cut_even_if_cleaning_shrinks_it() {
        // Control characters count while reading but are removed afterwards, so the clean
        // text alone would look complete.
        let pages = [1, 2, 3];
        let (text, stopped) = gather(&pages, |p| {
            (p == 1).then(|| "\u{1}".repeat(MAX_PDF_TEXT_CHARS + 1))
        });
        assert!(stopped, "pages 2 and 3 were never read");
        assert!(text.chars().filter(|c| !c.is_control()).count() < MAX_PDF_TEXT_CHARS);
        // Stopping on the last page drops nothing: the character cap alone decides.
        let (_, stopped) = gather(&pages[..1], |_| Some("x".repeat(MAX_PDF_TEXT_CHARS + 1)));
        assert!(!stopped);
    }
}
