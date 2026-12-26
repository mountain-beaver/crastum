//! A CLI and everything it started, as one thing: a process group on Unix, a Job Object on
//! Windows. Cancel, timeout and drop end the whole tree; used by the adapter and the probe.

use std::process::ExitStatus;

use tokio::process::{ChildStderr, ChildStdin, ChildStdout, Command};

use super::AdapterError;

/// Kills process group `pid` with `kill` from PATH, without a shell; failure means the
/// group is already gone.
#[cfg(not(windows))]
pub(super) fn kill_group(pid: u32) {
    use std::process::Stdio;
    let _ = std::process::Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Starts with `start`. A binary being replaced (an update in progress) is briefly busy:
/// retried.
async fn retrying<T>(mut start: impl FnMut() -> std::io::Result<T>) -> Result<T, AdapterError> {
    use std::io::ErrorKind;
    let mut tries = 0;
    loop {
        match start() {
            Ok(c) => return Ok(c),
            Err(e) if e.kind() == ErrorKind::ExecutableFileBusy && tries < 5 => {
                tries += 1;
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            Err(e) if e.kind() == ErrorKind::NotFound => return Err(AdapterError::NotInstalled),
            Err(_) => return Err(AdapterError::Spawn),
        }
    }
}

#[cfg(not(windows))]
pub(super) struct Tree {
    child: tokio::process::Child,
    /// The group to kill; none once the program was waited for.
    group: Option<u32>,
}

#[cfg(not(windows))]
impl Tree {
    pub(super) async fn spawn(mut cmd: Command) -> Result<Tree, AdapterError> {
        cmd.kill_on_drop(true).process_group(0);
        let child = retrying(|| cmd.spawn()).await?;
        let group = child.id();
        Ok(Tree { child, group })
    }

    pub(super) fn pipes(
        &mut self,
    ) -> (Option<ChildStdin>, Option<ChildStdout>, Option<ChildStderr>) {
        (
            self.child.stdin.take(),
            self.child.stdout.take(),
            self.child.stderr.take(),
        )
    }

    /// Ends the whole tree now.
    pub(super) fn kill(&mut self) {
        if let Some(pid) = self.group {
            kill_group(pid);
        }
    }

    /// Whether the program itself is still up. If not, whatever it left running ends now: its
    /// number is free from here on and may soon belong to a stranger.
    pub(super) fn running(&mut self) -> bool {
        match self.child.try_wait() {
            Ok(None) => true,
            Ok(Some(_)) => {
                if let Some(pid) = self.group.take() {
                    kill_group(pid);
                }
                false
            }
            Err(_) => false,
        }
    }

    /// Waits for the program itself, then ends whatever it left running. May be called again.
    pub(super) async fn wait(&mut self) -> Result<ExitStatus, AdapterError> {
        let status = self.child.wait().await.map_err(|_| AdapterError::Spawn)?;
        if let Some(pid) = self.group.take() {
            kill_group(pid);
        }
        Ok(status)
    }
}

#[cfg(not(windows))]
impl Drop for Tree {
    fn drop(&mut self) {
        self.kill();
    }
}

/// No console window for a console program started by the desktop app.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Dropping it closes the job, which ends every process still in it.
#[cfg(windows)]
pub(super) struct Tree {
    child: Box<dyn process_wrap::tokio::ChildWrapper>,
}

#[cfg(windows)]
impl Tree {
    pub(super) async fn spawn(cmd: Command) -> Result<Tree, AdapterError> {
        use process_wrap::tokio::{CommandWrap, CreationFlags, JobObject, KillOnDrop};
        let mut wrap = CommandWrap::from(cmd);
        wrap.wrap(CreationFlags(CREATE_NO_WINDOW))
            .wrap(KillOnDrop)
            .wrap(JobObject);
        let child = retrying(|| wrap.spawn()).await?;
        Ok(Tree { child })
    }

    pub(super) fn pipes(
        &mut self,
    ) -> (Option<ChildStdin>, Option<ChildStdout>, Option<ChildStderr>) {
        (
            self.child.stdin().take(),
            self.child.stdout().take(),
            self.child.stderr().take(),
        )
    }

    /// Ends the whole tree now.
    pub(super) fn kill(&mut self) {
        let _ = self.child.start_kill();
    }

    /// Whether the program itself is still up.
    pub(super) fn running(&mut self) -> bool {
        matches!(self.child.inner_mut().try_wait(), Ok(None))
    }

    /// Waits for the program itself, not for the job: a helper left behind must not hold up
    /// a finished reply; it ends when this is dropped.
    pub(super) async fn wait(&mut self) -> Result<ExitStatus, AdapterError> {
        self.child
            .inner_mut()
            .wait()
            .await
            .map_err(|_| AdapterError::Spawn)
    }
}
