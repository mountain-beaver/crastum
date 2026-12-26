//! What a CLI leaves behind once its reply is complete. The program needs a moment to exit
//! (it may still write a refreshed sign-in); the learner does not wait for it: the program,
//! its sign-in files and its private folder move here and end in the background.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tempfile::TempDir;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{ChildStderr, ChildStdout};
use tokio::sync::Notify;

use super::proc::Tree;
use super::signin::SignIn;

/// How long a program may take to exit after its reply.
const GRACE: Duration = Duration::from_secs(10);
/// The same when the app is closing: about the usual exit, below the host's own limit.
const CLOSING_GRACE: Duration = Duration::from_millis(700);
/// Longest wait for a killed program to be gone.
const KILL_WAIT: Duration = Duration::from_secs(1);

static OPEN: AtomicUsize = AtomicUsize::new(0);
static CLOSING: Notify = Notify::const_new();

/// Asks the programs that are still exiting after their reply to end soon, and says how many
/// there are. The host calls it repeatedly while it closes, until none is left.
pub fn close_exiting() -> usize {
    CLOSING.notify_waiters();
    OPEN.load(Ordering::SeqCst)
}

/// Counts one tail as long as it lives, also when its runtime goes away first.
struct Open;

impl Open {
    fn new() -> Open {
        OPEN.fetch_add(1, Ordering::SeqCst);
        Open
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        OPEN.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The fields drop in this order: the process tree, then the sign-in (which carries a
/// refreshed token back), then the folder they lived in.
pub(super) struct Tail {
    tree: Tree,
    _sign_in: SignIn,
    _root: TempDir,
}

impl Tail {
    pub(super) fn new(tree: Tree, sign_in: SignIn, root: TempDir) -> Tail {
        Tail {
            tree,
            _sign_in: sign_in,
            _root: root,
        }
    }

    /// Lets the program exit by itself in the background. Its output is read to the end and
    /// thrown away: a full pipe would hold it up.
    pub(super) fn leave(self, stdout: ChildStdout, stderr: ChildStderr) {
        let open = Open::new();
        tokio::spawn(async move {
            let _open = open;
            self.end(stdout, stderr).await;
        });
    }

    async fn end(mut self, stdout: ChildStdout, stderr: ChildStderr) {
        let tree = &mut self.tree;
        let exited = async {
            tokio::join!(drain(stdout), drain(stderr));
            let _ = tree.wait().await;
        };
        let in_time = tokio::select! {
            () = exited => true,
            () = patience() => false,
        };
        if !in_time {
            self.tree.kill();
            let _ = tokio::time::timeout(KILL_WAIT, self.tree.wait()).await;
        }
    }
}

async fn patience() {
    tokio::select! {
        () = tokio::time::sleep(GRACE) => {}
        () = CLOSING.notified() => tokio::time::sleep(CLOSING_GRACE).await,
    }
}

async fn drain(mut pipe: impl AsyncRead + Unpin) {
    let mut chunk = [0u8; 4096];
    while matches!(pipe.read(&mut chunk).await, Ok(k) if k > 0) {}
}
