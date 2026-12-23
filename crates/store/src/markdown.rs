//! Markdown export of one thread (LearnHarness research row, docs/export-schema.md): the
//! conversation, the private note, the draft and every attempt with the learner's answer.
//! Learner text is never interpreted: titles and subjects are escaped inline, notes,
//! drafts and messages sit in fenced blocks no content can close. Exam correctness stays
//! withheld exactly as in the view.

use atlas_core::model::{FeedbackTiming, UtcMillis};

use crate::learning::load_session;
use crate::model::{self, MessageKind, MessageStatus};
use crate::{Store, StoreError, threads};

/// `YYYY-MM-DD HH:MM UTC` for UTC milliseconds (proleptic Gregorian calendar).
pub(crate) fn utc_text(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60
    )
}

/// `\r\n` and lone `\r` become `\n`, so no renderer sees a line break the export did not
/// account for.
fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Untrusted text inside a line of Markdown (titles, subjects): one line, HTML special
/// characters as entities, Markdown punctuation backslash-escaped, a leading `#` escaped.
/// The result renders as the literal text and can never open a tag, link, image, code
/// span, emphasis or table cell.
pub(crate) fn inline(text: &str) -> String {
    let one_line = normalize_newlines(text).replace('\n', " ");
    let mut out = String::with_capacity(one_line.len());
    for c in one_line.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\\' | '`' | '[' | ']' | '!' | '*' | '_' | '|' | '#' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

/// Untrusted multi-line text (notes, drafts, messages) as a fenced code block whose fence
/// is longer than any backtick run inside, so the text is shown exactly as typed and
/// nothing in it can close the block or become markup.
pub(crate) fn fenced(text: &str) -> String {
    let body = normalize_newlines(text);
    let mut longest = 0usize;
    let mut run = 0usize;
    for c in body.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat((longest + 1).max(3));
    let body = body.strip_suffix('\n').unwrap_or(&body);
    format!("{fence}text\n{body}\n{fence}\n")
}

/// Inline code that cannot be broken out of (backticks are replaced).
fn code(text: &str) -> String {
    format!(
        "`{}`",
        normalize_newlines(text)
            .replace('\n', " ")
            .replace('`', "'")
            .replace('|', "\\|")
    )
}

impl Store {
    /// The thread as a Markdown document.
    pub fn thread_markdown(
        &mut self,
        thread_id: &str,
        now: UtcMillis,
    ) -> Result<String, StoreError> {
        model::id("thread_id", thread_id)?;
        self.read(|c| {
            let t = threads::require_thread(c, thread_id)?;
            let state = threads::state_get(c, thread_id)?;
            let messages = threads::messages_of(c, thread_id)?;
            let mut out = String::new();
            out.push_str(&format!("# {}\n\n", inline(&t.title)));
            out.push_str(&format!(
                "- Subject: {}\n- Started: {}\n- Last activity: {}\n- Exported: {}\n\n",
                inline(&t.subject),
                utc_text(t.created_utc),
                utc_text(t.updated_utc),
                utc_text(now.0)
            ));
            if let Some(s) = &state {
                if !s.note.is_empty() {
                    out.push_str("## Private note\n\n");
                    out.push_str(&fenced(&s.note));
                    out.push('\n');
                }
                if !s.draft.is_empty() {
                    out.push_str("## Unsent draft\n\n");
                    out.push_str(&fenced(&s.draft));
                    out.push('\n');
                }
            }
            out.push_str("## Conversation\n\n");
            let mut any = false;
            for m in messages.iter().filter(|m| m.attempt_id.is_none()) {
                any = true;
                let who = match m.kind {
                    MessageKind::Learner => "Learner",
                    MessageKind::Tutor => "Tutor",
                    MessageKind::System => "Crastum",
                };
                let cut = if m.status == MessageStatus::Interrupted {
                    " (interrupted)"
                } else {
                    ""
                };
                out.push_str(&format!("**{who}**{cut} · {}\n\n", utc_text(m.created_utc)));
                out.push_str(&fenced(&m.body));
                out.push('\n');
            }
            if !any {
                out.push_str("No messages.\n\n");
            }
            // Every session of the thread, oldest first: switching tasks starts a new
            // session, and the earlier attempts belong in the export too.
            let sessions: Vec<String> = {
                let mut st = c.prepare(
                    "SELECT id FROM session WHERE thread_id=?1 ORDER BY started_utc, id",
                )?;
                st.query_map([thread_id], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?
            };
            if !sessions.is_empty() {
                out.push_str("## Attempts\n\n");
            }
            for sid in &sessions {
                let l = load_session(c, sid)?;
                let view = l.session.view();
                let withheld = view.policy.feedback == FeedbackTiming::AfterFinish;
                out.push_str(&format!(
                    "### Task {} of pack {} (revision {}), mode {}\n\n",
                    code(view.task.as_str()),
                    code(view.pack.id.as_str()),
                    view.pack.rev.0,
                    serde_json::to_value(view.mode)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_default()
                ));
                if l.session.attempts().is_empty() {
                    out.push_str("No attempts yet.\n\n");
                } else {
                    out.push_str(
                        "| # | Time | Answer | Result | Hints before |\n|---|---|---|---|---|\n",
                    );
                    for a in l.session.attempts() {
                        let result = if withheld {
                            "recorded (shown after the run)"
                        } else if a.correct {
                            "correct"
                        } else {
                            "not yet"
                        };
                        let answer = serde_json::to_string(&a.answer).unwrap_or_default();
                        out.push_str(&format!(
                            "| {} | {} | {} | {} | {}{} |\n",
                            a.ordinal,
                            utc_text(a.submitted_utc.0),
                            code(&answer),
                            result,
                            a.hints,
                            if a.solution_seen {
                                " (solution seen)"
                            } else {
                                ""
                            }
                        ));
                    }
                    out.push('\n');
                }
            }
            Ok(out)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_text_formats_known_instants() {
        assert_eq!(utc_text(0), "1970-01-01 00:00 UTC");
        assert_eq!(utc_text(951_782_400_000), "2000-02-29 00:00 UTC");
        assert_eq!(
            utc_text(1_765_843_200_000 + 3_723_000),
            "2025-12-16 01:02 UTC"
        );
        assert_eq!(utc_text(-1000), "1969-12-31 23:59 UTC");
    }

    #[test]
    fn inline_text_cannot_become_markup() {
        assert_eq!(
            inline("<img src=x onerror=alert(1)>"),
            "&lt;img src=x onerror=alert(1)&gt;"
        );
        assert_eq!(inline("# not a heading"), "\\# not a heading");
        assert_eq!(
            inline("![x](http://e/a.png) [l](u) `c` *e* _u_ a|b \\"),
            "\\!\\[x\\](http://e/a.png) \\[l\\](u) \\`c\\` \\*e\\* \\_u\\_ a\\|b \\\\"
        );
        assert_eq!(inline("a & b"), "a &amp; b");
        assert_eq!(inline("one\r\ntwo\rthree\nfour"), "one two three four");
    }

    #[test]
    fn fenced_text_cannot_close_its_fence() {
        assert_eq!(fenced("plain"), "```text\nplain\n```\n");
        assert_eq!(fenced("a ``` b"), "````text\na ``` b\n````\n");
        assert_eq!(fenced("`````"), "``````text\n`````\n``````\n");
        assert_eq!(fenced("x\r\ny\rz\n"), "```text\nx\ny\nz\n```\n");
        assert_eq!(fenced(""), "```text\n\n```\n");
    }

    #[test]
    fn code_spans_stay_on_one_line() {
        assert_eq!(code("a`b|c"), "`a'b\\|c`");
        assert_eq!(code("a\r\nb"), "`a b`");
    }
}
