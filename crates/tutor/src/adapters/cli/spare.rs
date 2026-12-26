//! A Claude Code process started while the learner still types, so that the message meets a
//! program that is already up. Off unless the host asks for it: the program contacts its
//! provider when it starts, before anything was sent.
//!
//! It knows how it will be asked (the arguments, the system text) and nothing of what the
//! learner writes: the message goes to its stdin only when it is sent. One process waits at a
//! time and answers one message. Whatever is fixed at the start is its key: a request that
//! differs in any of it starts its own program.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use atlas_core::digest::sha256_hex;
use serde_json::json;
use tokio::time::Instant;

use super::{CliAdapter, CliKind, Started, cache};
use crate::adapters::AdapterError;
use crate::consent::ApprovedRequest;

/// How long a program waits after the last sign of typing. It holds about 130 MB.
const IDLE: Duration = Duration::from_secs(180);

struct Waiting {
    id: u64,
    key: String,
    until: Instant,
    run: Started,
}

#[derive(Default)]
struct Slot {
    waiting: Option<Waiting>,
    /// Counts [`Spare::clear`]: what was started before the last one may not wait here.
    era: u64,
    /// Programs being started right now.
    starting: usize,
    /// The app is closing: nothing may wait any more.
    shut: bool,
}

/// The place of the one waiting program. Clones share it.
#[derive(Clone, Default)]
pub struct Spare(Arc<Mutex<Slot>>);

impl std::fmt::Debug for Spare {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Spare")
    }
}

fn lock(slot: &Mutex<Slot>) -> MutexGuard<'_, Slot> {
    slot.lock().unwrap_or_else(|e| e.into_inner())
}

/// A program on its way to the slot; counted until this is dropped.
struct Starting<'a>(&'a Spare);

impl Drop for Starting<'_> {
    fn drop(&mut self) {
        lock(&self.0.0).starting -= 1;
    }
}

impl Spare {
    /// Ends the waiting program, if there is one, and lets none wait that is being started now:
    /// call it after every change of what a program is started with.
    pub fn clear(&self) {
        // Dropped after the lock: ending a process tree takes a moment.
        let old = {
            let mut g = lock(&self.0);
            g.era += 1;
            g.waiting.take()
        };
        drop(old);
    }

    /// Whether a program is being started; after [`Spare::shut`] it ends by itself.
    pub fn is_starting(&self) -> bool {
        lock(&self.0).starting > 0
    }

    pub(super) fn era(&self) -> u64 {
        lock(&self.0).era
    }

    /// Room for a program started with the settings of `era`, unless they have changed.
    fn begin(&self, era: u64) -> Option<Starting<'_>> {
        let mut g = lock(&self.0);
        if g.shut || g.era != era {
            return None;
        }
        g.starting += 1;
        drop(g);
        Some(Starting(self))
    }

    /// [`Spare::clear`], and nothing waits here again.
    pub fn shut(&self) {
        lock(&self.0).shut = true;
        self.clear();
    }

    /// Whether a program is waiting.
    pub fn is_waiting(&self) -> bool {
        lock(&self.0).waiting.is_some()
    }

    /// The learner still types: a live program with this key waits on.
    fn renew(&self, key: &str) -> bool {
        let mut g = lock(&self.0);
        let Some(w) = g.waiting.as_mut().filter(|w| w.key == key) else {
            return false;
        };
        w.until = Instant::now() + IDLE;
        if w.run.tree.running() {
            return true;
        }
        let dead = g.waiting.take();
        drop(g);
        drop(dead);
        false
    }

    /// The waiting program, when it was started for exactly this and still runs.
    pub(super) fn take(&self, key: &str) -> Option<Started> {
        let mut found = lock(&self.0).waiting.take_if(|w| w.key == key)?;
        found.run.tree.running().then_some(found.run)
    }

    fn put(&self, era: u64, key: String, run: Started) {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let new = Waiting {
            id,
            key,
            until: Instant::now() + IDLE,
            run,
        };
        let mut g = lock(&self.0);
        let old = if g.shut || g.era != era {
            Some(new)
        } else {
            tokio::spawn(expire(Arc::downgrade(&self.0), id));
            g.waiting.replace(new)
        };
        drop(g);
        drop(old);
    }
}

/// Ends program `id` once its time is over.
async fn expire(slot: Weak<Mutex<Slot>>, id: u64) {
    loop {
        let until = {
            let Some(slot) = slot.upgrade() else { return };
            let mut g = lock(&slot);
            let Some(w) = g.waiting.as_ref().filter(|w| w.id == id) else {
                return;
            };
            let until = w.until;
            if until <= Instant::now() {
                let old = g.waiting.take();
                drop(g);
                drop(old);
                return;
            }
            until
        };
        tokio::time::sleep_until(until).await;
    }
}

/// One learner message as Claude Code reads it from a stream (`--input-format stream-json`).
pub(super) fn message(text: &str) -> String {
    let line = json!({
        "type": "user",
        "message": { "role": "user", "content": text },
        "parent_tool_use_id": null,
    });
    format!("{line}\n")
}

impl CliAdapter {
    /// Lets this adapter start a program ahead into `spare` and use the one waiting there. Call
    /// it while the settings the adapter was made from cannot change: a later [`Spare::clear`]
    /// keeps its program out.
    pub fn with_spare(mut self, spare: Spare) -> CliAdapter {
        self.spare = Some((spare.era(), spare));
        self
    }

    /// Everything that is fixed when the program starts, as a digest: it may cover a key.
    pub(super) fn start_key(&self, req: &ApprovedRequest) -> String {
        let secret: Vec<_> = self
            .extra_env
            .iter()
            .map(|(k, v)| (k, v.expose()))
            .collect();
        let all = json!([
            self.dest.endpoint,
            self.args(req, Path::new("system")),
            req.payload().system,
            self.child_env(Path::new("work")),
            secret,
            cache::life(self.kind, req),
        ]);
        sha256_hex(all.to_string().as_bytes())
    }

    /// Starts the program for a request like `req` and leaves it waiting for its message, or
    /// lets the one that waits already wait on. Only Claude Code can; nothing of the user text
    /// of `req` reaches the program.
    pub async fn make_ready(&self, req: &ApprovedRequest) -> Result<(), AdapterError> {
        let Some((era, spare)) = self.spare.as_ref().filter(|_| self.kind == CliKind::Claude)
        else {
            return Ok(());
        };
        let key = self.start_key(req);
        if spare.renew(&key) {
            return Ok(());
        }
        let Some(_starting) = spare.begin(*era) else {
            return Ok(());
        };
        let run = self.start(req, true).await?;
        spare.put(*era, key, run);
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::adapters::proc::Tree;
    use crate::adapters::signin::SignIn;
    use std::process::Stdio;

    async fn sleeper() -> Started {
        let mut cmd = tokio::process::Command::new("sleep");
        cmd.arg("60")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut tree = Tree::spawn(cmd).await.unwrap();
        let (stdin, stdout, stderr) = tree.pipes();
        Started {
            tree,
            sign_in: SignIn::default(),
            root: tempfile::tempdir().unwrap(),
            stdin: stdin.unwrap(),
            stdout: stdout.unwrap(),
            stderr: stderr.unwrap(),
        }
    }

    #[tokio::test]
    async fn a_program_waits_as_long_as_the_learner_types_and_then_ends() {
        let spare = Spare::default();
        spare.put(0, "k".into(), sleeper().await);
        let until = |s: &Spare| lock(&s.0).waiting.as_ref().map(|w| w.until);
        let first = until(&spare).unwrap();
        tokio::time::sleep(Duration::from_millis(5)).await;
        assert!(!spare.renew("other"));
        assert_eq!(until(&spare), Some(first));
        assert!(spare.renew("k"));
        assert!(until(&spare).unwrap() > first);

        // Its time is over: what watches it ends it.
        let id = {
            let mut g = lock(&spare.0);
            let w = g.waiting.as_mut().unwrap();
            w.until = Instant::now() + Duration::from_millis(30);
            w.id
        };
        expire(Arc::downgrade(&spare.0), id).await;
        assert!(!spare.is_waiting());
    }

    #[tokio::test]
    async fn a_program_started_before_a_change_does_not_wait() {
        let spare = Spare::default();
        let era = spare.era();
        let starting = spare.begin(era).unwrap();
        assert!(spare.is_starting());
        spare.clear();
        spare.put(era, "k".into(), sleeper().await);
        assert!(!spare.is_waiting());
        drop(starting);
        assert!(!spare.is_starting());
        assert!(
            spare.begin(era).is_none(),
            "nothing starts with old settings"
        );

        spare.put(spare.era(), "k".into(), sleeper().await);
        assert!(spare.is_waiting());
        spare.shut();
        assert!(!spare.is_waiting());
        assert!(
            spare.begin(spare.era()).is_none(),
            "nothing starts while closing"
        );
    }

    #[tokio::test]
    async fn a_program_that_ended_by_itself_leaves_the_slot() {
        let spare = Spare::default();
        let mut run = sleeper().await;
        run.tree.kill();
        run.tree.wait().await.unwrap();
        spare.put(0, "k".into(), run);
        assert!(!spare.renew("k"));
        assert!(!spare.is_waiting());
    }

    #[test]
    fn a_message_is_one_line_whatever_it_holds() {
        let text = "a\nb \"c\" \u{2028} </x>";
        let line = message(text);
        assert_eq!(line.matches('\n').count(), 1);
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["message"]["content"], text);
    }
}
