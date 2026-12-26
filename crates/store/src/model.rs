//! Typed records the store reads and writes, and the limits every input is checked against.
//! Field names are `snake_case` on the wire, like the core's port types.

use atlas_core::assessment::{AssessmentKind, ItemView};
use atlas_core::limits::check_json_limits;
use atlas_core::model::check_id;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::StoreError;

/// Longest thread title or subject, in characters.
pub const MAX_TITLE_CHARS: usize = 200;
/// Longest subject or topic label, in characters.
pub const MAX_LABEL_CHARS: usize = 80;
/// Largest private note or message body, in bytes.
pub const MAX_TEXT_BYTES: usize = 64 * 1024;
/// Largest composer draft, in bytes.
pub const MAX_DRAFT_BYTES: usize = 16 * 1024;
/// Largest scene or view state, attachment or preference value, as JSON bytes.
pub const MAX_STATE_BYTES: usize = 16 * 1024;
/// Largest message attachment, as JSON bytes: a tutor reply carries its checked visuals.
pub const MAX_ATTACHMENT_BYTES: usize = 160 * 1024;
/// Deepest nesting of a scene or view state.
pub const MAX_STATE_DEPTH: usize = 8;
/// Most messages kept per thread.
pub const MAX_MESSAGES_PER_THREAD: u32 = 10_000;
/// Most skills that can be switched off.
pub const MAX_SKILLS_OFF: usize = 64;

/// Checks an opaque identifier (the core's rule: 1–64 bytes of `A-Z a-z 0-9 . _ -`).
pub(crate) fn id(field: &'static str, s: &str) -> Result<(), StoreError> {
    check_id(s).map_err(|_| StoreError::Invalid {
        field,
        reason: "must be 1-64 characters of A-Z a-z 0-9 . _ -",
    })
}

/// Plan nodes as the learner or a backup gives them: titles are labels, the prerequisite
/// list is bounded by the plan size (the core checks identifiers, count and graph).
pub(crate) fn plan_nodes(nodes: &[atlas_core::plan::PlanNode]) -> Result<(), StoreError> {
    for n in nodes {
        label("plan.node.title", &n.title, MAX_TITLE_CHARS)?;
        if n.requires.len() > atlas_core::plan::MAX_NODES {
            return Err(StoreError::Invalid {
                field: "plan.node.requires",
                reason: "lists more prerequisites than a plan can hold",
            });
        }
    }
    Ok(())
}

/// A one-line label: non-empty after trimming, bounded, no control characters.
pub(crate) fn label(field: &'static str, s: &str, max_chars: usize) -> Result<(), StoreError> {
    if s.trim().is_empty() {
        return Err(StoreError::Invalid {
            field,
            reason: "must not be empty",
        });
    }
    if s.chars().count() > max_chars {
        return Err(StoreError::Invalid {
            field,
            reason: "is too long",
        });
    }
    if s.chars().any(char::is_control) {
        return Err(StoreError::Invalid {
            field,
            reason: "must not contain control characters",
        });
    }
    Ok(())
}

/// Free text (notes, drafts, messages): bounded, no NUL, other control characters only
/// as line breaks and tabs.
pub(crate) fn text(field: &'static str, s: &str, max_bytes: usize) -> Result<(), StoreError> {
    if s.len() > max_bytes {
        return Err(StoreError::Invalid {
            field,
            reason: "is too long",
        });
    }
    if s.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(StoreError::Invalid {
            field,
            reason: "must not contain control characters",
        });
    }
    Ok(())
}

/// A small JSON state (scene, view, attachment): bounded size and depth.
pub(crate) fn state(field: &'static str, v: &Value) -> Result<String, StoreError> {
    bounded_json(field, v, MAX_STATE_BYTES)
}

/// The attachment of a message: like [`state`], with room for the visuals of a reply.
pub(crate) fn attachment(v: &Value) -> Result<String, StoreError> {
    bounded_json("attachment", v, MAX_ATTACHMENT_BYTES)
}

fn bounded_json(field: &'static str, v: &Value, max_bytes: usize) -> Result<String, StoreError> {
    let s = serde_json::to_string(v).map_err(|_| StoreError::Invalid {
        field,
        reason: "is not serializable",
    })?;
    check_json_limits(&s, max_bytes, MAX_STATE_DEPTH).map_err(|_| StoreError::Invalid {
        field,
        reason: "is too large or too deeply nested",
    })?;
    Ok(s)
}

/// What a thread is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadKind {
    /// A lesson on a pack topic.
    Lesson,
    /// A topic the learner typed that no pack covers yet (D-68): conversation only.
    Own,
}

impl ThreadKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ThreadKind::Lesson => "lesson",
            ThreadKind::Own => "own",
        }
    }

    pub(crate) fn parse(s: &str) -> Result<ThreadKind, StoreError> {
        match s {
            "lesson" => Ok(ThreadKind::Lesson),
            "own" => Ok(ThreadKind::Own),
            _ => Err(StoreError::Corrupt {
                detail: "unknown thread kind",
            }),
        }
    }
}

/// How the tutor answers in a thread's free chat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadMode {
    /// Full, direct explanations (default).
    #[default]
    Explain,
    /// One step and a question to think about.
    Guided,
    /// The learner works; hints only on request.
    Solo,
}

impl ThreadMode {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ThreadMode::Explain => "explain",
            ThreadMode::Guided => "guided",
            ThreadMode::Solo => "solo",
        }
    }

    pub(crate) fn parse(s: &str) -> Result<ThreadMode, StoreError> {
        match s {
            "explain" => Ok(ThreadMode::Explain),
            "guided" => Ok(ThreadMode::Guided),
            "solo" => Ok(ThreadMode::Solo),
            _ => Err(StoreError::Corrupt {
                detail: "unknown chat mode",
            }),
        }
    }

    fn is_default(&self) -> bool {
        *self == ThreadMode::default()
    }
}

/// A thread to create.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewThread {
    /// Opaque identifier chosen by the caller.
    pub id: String,
    /// Subject label (any subject, D-68), for example `math` or `mine`.
    pub subject: String,
    /// Title shown in the sidebar.
    pub title: String,
    /// Lesson or own topic.
    pub kind: ThreadKind,
    /// The built-in topic or pack of a lesson; `None` for an own topic.
    #[serde(default)]
    pub topic: Option<String>,
}

impl NewThread {
    /// A thread stored before topics existed (migrated from schema 2) is a lesson thread
    /// without a topic; a backup may carry it. New lesson threads must name their topic.
    pub(crate) fn validate_stored(&self) -> Result<(), StoreError> {
        if self.kind == ThreadKind::Lesson && self.topic.is_none() {
            id("thread.id", &self.id)?;
            label("thread.subject", &self.subject, MAX_LABEL_CHARS)?;
            return label("thread.title", &self.title, MAX_TITLE_CHARS);
        }
        self.validate()
    }

    pub(crate) fn validate(&self) -> Result<(), StoreError> {
        id("thread.id", &self.id)?;
        label("thread.subject", &self.subject, MAX_LABEL_CHARS)?;
        label("thread.title", &self.title, MAX_TITLE_CHARS)?;
        match (self.kind, &self.topic) {
            (ThreadKind::Lesson, Some(t)) => id("thread.topic", t),
            (ThreadKind::Lesson, None) => Err(StoreError::Invalid {
                field: "thread.topic",
                reason: "a lesson thread names its topic",
            }),
            (ThreadKind::Own, None) => Ok(()),
            (ThreadKind::Own, Some(_)) => Err(StoreError::Invalid {
                field: "thread.topic",
                reason: "an own topic has no built-in topic",
            }),
        }
    }
}

/// A thread as listed in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadSummary {
    /// Identifier.
    pub id: String,
    /// Subject label.
    pub subject: String,
    /// Title.
    pub title: String,
    /// Lesson or own topic.
    pub kind: ThreadKind,
    /// Built-in topic of a lesson.
    pub topic: Option<String>,
    /// Creation time, UTC milliseconds.
    pub created_utc: i64,
    /// Last activity, UTC milliseconds.
    pub updated_utc: i64,
    /// Archived threads are hidden from the default list.
    pub archived: bool,
    /// Pinned threads come first. Left out while false, so the digest of a backup written
    /// before pins existed still matches.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// Mode of the free chat. Left out while `explain`, for the same reason.
    #[serde(default, skip_serializing_if = "ThreadMode::is_default")]
    pub chat_mode: ThreadMode,
}

/// The saved working state of one thread: private note, composer draft, scene and view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadState {
    /// Thread.
    pub thread_id: String,
    /// The thread's current learning session, if any.
    pub session_id: Option<String>,
    /// The learner's private note.
    pub note: String,
    /// Unsent composer text.
    pub draft: String,
    /// Scene parameters as the view shows them (for example `{"angle": 58}`).
    pub scene: Value,
    /// View state (open panels, scroll anchors).
    pub view: Value,
    /// Strictly increasing save sequence; an older or equal one is refused as stale.
    pub seq: u64,
    /// Time of the save, UTC milliseconds.
    pub updated_utc: i64,
}

/// A save of a thread's working state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadStateSave {
    /// Thread.
    pub thread_id: String,
    /// Sequence, strictly greater than the stored one.
    pub seq: u64,
    /// Private note.
    pub note: String,
    /// Composer draft.
    pub draft: String,
    /// Scene parameters.
    pub scene: Value,
    /// View state.
    pub view: Value,
}

impl ThreadStateSave {
    pub(crate) fn validate(&self) -> Result<(String, String), StoreError> {
        id("thread_id", &self.thread_id)?;
        text("note", &self.note, MAX_TEXT_BYTES)?;
        text("draft", &self.draft, MAX_DRAFT_BYTES)?;
        Ok((state("scene", &self.scene)?, state("view", &self.view)?))
    }
}

/// Who wrote a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    /// The learner.
    Learner,
    /// The tutor (local or model).
    Tutor,
    /// The application (attempt results, notices).
    System,
}

impl MessageKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            MessageKind::Learner => "learner",
            MessageKind::Tutor => "tutor",
            MessageKind::System => "system",
        }
    }
    pub(crate) fn parse(s: &str) -> Result<MessageKind, StoreError> {
        match s {
            "learner" => Ok(MessageKind::Learner),
            "tutor" => Ok(MessageKind::Tutor),
            "system" => Ok(MessageKind::System),
            _ => Err(StoreError::Corrupt {
                detail: "unknown message kind",
            }),
        }
    }
}

/// Whether a message is complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageStatus {
    /// Final.
    Complete,
    /// A stream that stopped early (navigation, cancel, shutdown).
    Interrupted,
}

impl MessageStatus {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            MessageStatus::Complete => "complete",
            MessageStatus::Interrupted => "interrupted",
        }
    }
    pub(crate) fn parse(s: &str) -> Result<MessageStatus, StoreError> {
        match s {
            "complete" => Ok(MessageStatus::Complete),
            "interrupted" => Ok(MessageStatus::Interrupted),
            _ => Err(StoreError::Corrupt {
                detail: "unknown message status",
            }),
        }
    }
}

/// A message to append.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewMessage {
    /// Identifier chosen by the caller; appending the same message twice is a no-op.
    pub id: String,
    /// Thread.
    pub thread_id: String,
    /// Author.
    pub kind: MessageKind,
    /// Text.
    pub body: String,
    /// A captured snapshot attached to the message (never a live pointer), for example the
    /// scene at the moment of the question.
    #[serde(default)]
    pub attachment: Option<Value>,
    /// Complete or interrupted.
    pub status: MessageStatus,
}

/// A stored message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    /// Identifier.
    pub id: String,
    /// Thread.
    pub thread_id: String,
    /// Position in the thread, from 1.
    pub ordinal: u32,
    /// Author.
    pub kind: MessageKind,
    /// Text.
    pub body: String,
    /// Captured attachment.
    pub attachment: Option<Value>,
    /// Complete or interrupted.
    pub status: MessageStatus,
    /// The attempt this message reports, if any.
    pub attempt_id: Option<String>,
    /// Creation time, UTC milliseconds.
    pub created_utc: i64,
}

/// A private library note, about a topic or a thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    /// Identifier chosen by the caller.
    pub id: String,
    /// Topic the note is about.
    #[serde(default)]
    pub topic: Option<String>,
    /// Thread the note belongs to.
    #[serde(default)]
    pub thread_id: Option<String>,
    /// Text.
    pub body: String,
    /// Last change, UTC milliseconds (set by the store on save).
    #[serde(default)]
    pub updated_utc: i64,
}

impl Note {
    pub(crate) fn validate(&self) -> Result<(), StoreError> {
        id("note.id", &self.id)?;
        if let Some(t) = &self.topic {
            id("note.topic", t)?;
        }
        if let Some(t) = &self.thread_id {
            id("note.thread_id", t)?;
        }
        text("note.body", &self.body, MAX_TEXT_BYTES)
    }
}

/// Colour theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Dark graphite (default).
    Dark,
    /// Light.
    Light,
    /// Follows the system.
    Auto,
}

/// Default study mode for new sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudyMode {
    /// Hints and tutor available.
    Guided,
    /// On your own.
    Solo,
}

/// How My plan › Curriculum shows the path (stage 04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanView {
    /// Weekly rows.
    List,
    /// Prerequisite graph.
    Graph,
}

/// Language of the interface. Lessons and replies follow the learner's own words instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Locale {
    /// The system's language, English when there is no translation (default).
    Auto,
    /// English.
    En,
    /// Russian.
    Ru,
    /// German.
    De,
    /// Spanish.
    Es,
    /// Brazilian Portuguese.
    #[serde(rename = "pt-BR")]
    PtBr,
}

impl Locale {
    /// Every choice, in the order of the interface (`ui/src/lib/i18n/languages.ts`).
    pub const ALL: [Locale; 6] = [
        Locale::Auto,
        Locale::En,
        Locale::Ru,
        Locale::De,
        Locale::Es,
        Locale::PtBr,
    ];

    /// Whether older builds refuse this value: then it stays on this computer
    /// (`crate::device`). A language added later belongs here too.
    pub(crate) fn only_here(self) -> bool {
        !matches!(self, Locale::Auto | Locale::En | Locale::Ru)
    }
}

/// Non-secret preferences. Credentials are never stored here (D-32).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    /// Theme.
    pub theme: Theme,
    /// Grid in scenes.
    pub grid: bool,
    /// Default mode.
    pub mode: StudyMode,
    /// Skills switched off (the audit skill cannot be).
    pub skills_off: Vec<String>,
    /// Curriculum view.
    pub plan_view: PlanView,
    /// Interface language.
    pub locale: Locale,
}

impl Default for Preferences {
    fn default() -> Preferences {
        Preferences {
            theme: Theme::Dark,
            grid: true,
            mode: StudyMode::Guided,
            skills_off: Vec::new(),
            plan_view: PlanView::List,
            locale: Locale::Auto,
        }
    }
}

/// A change to some preferences. Absent fields stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreferencePatch {
    /// Theme.
    #[serde(default)]
    pub theme: Option<Theme>,
    /// Grid.
    #[serde(default)]
    pub grid: Option<bool>,
    /// Default mode.
    #[serde(default)]
    pub mode: Option<StudyMode>,
    /// Skills switched off (replaces the list).
    #[serde(default)]
    pub skills_off: Option<Vec<String>>,
    /// Curriculum view. Absent from the patch unless the learner chose one, so a backup
    /// without it stays readable by earlier builds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_view: Option<PlanView>,
    /// Interface language; absent like `plan_view` unless the learner chose one. A backup and
    /// the sync carry only `auto`, `en` and `ru` (`crate::device`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<Locale>,
}

impl PreferencePatch {
    pub(crate) fn validate(&self) -> Result<(), StoreError> {
        if let Some(list) = &self.skills_off {
            if list.len() > MAX_SKILLS_OFF {
                return Err(StoreError::Invalid {
                    field: "skills_off",
                    reason: "lists too many skills",
                });
            }
            for s in list {
                id("skills_off", s)?;
                if s == "audit" {
                    return Err(StoreError::Invalid {
                        field: "skills_off",
                        reason: "the audit skill cannot be switched off",
                    });
                }
            }
        }
        Ok(())
    }
}

/// An assessment run as the view resumes it. Never contains answer keys before finish.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunStatus {
    /// Run identifier.
    pub run_id: String,
    /// Thread the run belongs to, if any.
    pub thread_id: Option<String>,
    /// Kind.
    pub kind: AssessmentKind,
    /// Answered items.
    pub cursor: usize,
    /// Items in the run.
    pub total: usize,
    /// Whether the run is finished.
    pub finished: bool,
    /// The current item with the saved partial input, until the run is finished.
    pub current: Option<ItemView>,
    /// Last change, UTC milliseconds.
    pub updated_utc: i64,
}

/// Counts and versions for the status line and the restore dialog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inventory {
    /// Threads.
    pub threads: u32,
    /// Threads with a saved working state.
    pub thread_states: u32,
    /// Messages.
    pub messages: u32,
    /// Library notes.
    pub notes: u32,
    /// Learning sessions.
    pub sessions: u32,
    /// Attempts.
    pub attempts: u32,
    /// Assessment runs.
    pub assessment_runs: u32,
    /// Unfinished assessment runs.
    pub open_runs: u32,
    /// Plan revisions.
    pub plan_revisions: u32,
    /// Preferences that differ from the default or are set.
    pub preferences: u32,
    /// Folders. Left out while there are none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub folders: u32,
    /// Goals. Left out while there are none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub goals: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Store health and contents for the status line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreStatus {
    /// Schema version of the open database.
    pub schema_version: u32,
    /// Newest schema this build knows.
    pub supported_version: u32,
    /// Change counter: increases with every committed write.
    pub data_rev: u64,
    /// Time of the last committed write, UTC milliseconds (0 = never).
    pub last_saved_utc: i64,
    /// What the store holds.
    pub inventory: Inventory,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn identifiers_follow_the_core_rule() {
        assert!(id("x", "t-1.a_B").is_ok());
        for bad in ["", "has space", "slash/", "é", &"x".repeat(65)] {
            assert_eq!(id("x", bad).unwrap_err().code(), "invalid", "{bad:?}");
        }
    }

    #[test]
    fn labels_are_one_bounded_line() {
        assert!(label("t", "Bird migration", 80).is_ok());
        assert!(label("t", "Ünïcödé ✓", 80).is_ok());
        for bad in ["", "   ", "a\nb", "a\u{7}b"] {
            assert!(label("t", bad, 80).is_err(), "{bad:?}");
        }
        assert!(
            label("t", &"é".repeat(80), 80).is_ok(),
            "counted in characters"
        );
        assert!(label("t", &"é".repeat(81), 80).is_err());
    }

    #[test]
    fn free_text_allows_line_breaks_but_not_other_controls() {
        assert!(text("n", "line 1\nline 2\r\n\tindented", 100).is_ok());
        assert!(text("n", "", 100).is_ok());
        assert!(text("n", "nul\u{0}", 100).is_err());
        assert!(text("n", "esc\u{1b}[31m", 100).is_err());
        assert!(text("n", &"x".repeat(101), 100).is_err());
    }

    #[test]
    fn small_states_are_bounded_in_size_and_depth() {
        assert_eq!(
            state("s", &json!({"angle": 58})).unwrap(),
            r#"{"angle":58}"#
        );
        let deep = (0..MAX_STATE_DEPTH + 1).fold(json!(1), |v, _| json!([v]));
        assert!(state("s", &deep).is_err());
        let wide = json!({"x": "y".repeat(MAX_STATE_BYTES)});
        assert!(state("s", &wide).is_err());
    }

    #[test]
    fn lesson_and_own_threads_validate_their_topic() {
        let t = NewThread {
            id: "t".into(),
            subject: "math".into(),
            title: "Sine".into(),
            kind: ThreadKind::Lesson,
            topic: Some("sine".into()),
        };
        assert!(t.validate().is_ok());
        assert!(
            NewThread {
                topic: None,
                ..t.clone()
            }
            .validate()
            .is_err()
        );
        assert!(
            NewThread {
                kind: ThreadKind::Own,
                ..t.clone()
            }
            .validate()
            .is_err()
        );
        assert!(
            NewThread {
                kind: ThreadKind::Own,
                topic: None,
                ..t.clone()
            }
            .validate()
            .is_ok()
        );
        let with_path = json!({
            "id": "t", "subject": "m", "title": "x", "kind": "lesson", "topic": "s", "path": "/etc"
        });
        assert!(
            serde_json::from_value::<NewThread>(with_path).is_err(),
            "unknown fields are refused"
        );
    }

    #[test]
    fn enums_round_trip_their_stored_names() {
        for k in [ThreadKind::Lesson, ThreadKind::Own] {
            assert_eq!(ThreadKind::parse(k.as_str()).unwrap(), k);
        }
        for k in [
            MessageKind::Learner,
            MessageKind::Tutor,
            MessageKind::System,
        ] {
            assert_eq!(MessageKind::parse(k.as_str()).unwrap(), k);
        }
        for k in [MessageStatus::Complete, MessageStatus::Interrupted] {
            assert_eq!(MessageStatus::parse(k.as_str()).unwrap(), k);
        }
        assert_eq!(ThreadKind::parse("x").unwrap_err().code(), "corrupt");
    }

    #[test]
    fn preference_patches_protect_the_audit_skill_and_bound_the_list() {
        let ok = PreferencePatch {
            skills_off: Some(vec!["hints".into()]),
            ..Default::default()
        };
        assert!(ok.validate().is_ok());
        let audit = PreferencePatch {
            skills_off: Some(vec!["audit".into()]),
            ..Default::default()
        };
        assert!(audit.validate().is_err());
        let many = PreferencePatch {
            skills_off: Some((0..=MAX_SKILLS_OFF).map(|i| format!("s{i}")).collect()),
            ..Default::default()
        };
        assert!(many.validate().is_err());
        assert!(serde_json::from_value::<PreferencePatch>(json!({"theme": "sepia"})).is_err());
        let graph: PreferencePatch = serde_json::from_value(json!({"plan_view": "graph"})).unwrap();
        assert_eq!(graph.plan_view, Some(PlanView::Graph));
        assert!(serde_json::from_value::<PreferencePatch>(json!({"plan_view": "tree"})).is_err());
        // An unset view is left out of a stored patch (earlier builds refuse unknown fields).
        let none = serde_json::to_value(PreferencePatch::default()).unwrap();
        assert!(none.get("plan_view").is_none());
    }
}
