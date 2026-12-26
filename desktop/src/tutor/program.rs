//! The program of a custom CLI. It runs as the learner's own account, so its path comes from
//! the system's open dialog, never from the page: a page that was tricked cannot name one.

use tauri::{AppHandle, State};

use super::commands::blocking;
use super::{Inner, Provider, TutorState, adapter_for};
use crate::commands::{CommandError, logged};
use atlas_tutor::consent::ProviderKind;

/// `{ path }`
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PickedProgram {
    /// Absolute path of the program.
    pub path: String,
}

impl TutorState {
    /// The learner chose this program (the dialog; tests and the fixture host directly).
    pub fn allow_program(&self, path: &str) {
        self.lock_plain().picked.insert(path.to_owned());
    }
}

/// Refuses a custom CLI whose program does not exist or is a shell under another name, and one
/// the learner did not choose: a new program or new arguments (`python -c ...` is a program of
/// its own) need the dialog. One choice covers one save, so the page cannot reuse it later.
pub(super) fn check_picked(
    g: &mut Inner,
    p: &Provider,
    existing: Option<&Provider>,
) -> Result<(), CommandError> {
    if p.kind != ProviderKind::CustomCli {
        return Ok(());
    }
    adapter_for(p, None).map_err(CommandError::tutor)?;
    let same = |q: &Provider| q.kind == p.kind && q.endpoint == p.endpoint && q.args == p.args;
    if existing.is_some_and(same) || g.picked.remove(&p.endpoint) {
        return Ok(());
    }
    Err(CommandError::tutor("program_not_picked"))
}

/// Lets the learner choose the program in the native open dialog; `null` when cancelled.
#[tauri::command]
pub async fn tutor_program_pick(
    app: AppHandle,
    tutor: State<'_, TutorState>,
) -> Result<Option<PickedProgram>, CommandError> {
    let tutor = tutor.inner().clone();
    let r = blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let Some(picked) = app.dialog().file().blocking_pick_file() else {
            return Ok(None);
        };
        let path = picked
            .into_path()
            .ok()
            .and_then(|p| p.to_str().map(str::to_owned))
            .ok_or_else(|| CommandError::invalid("file", "the chosen item is not a file"))?;
        tutor.allow_program(&path);
        Ok(Some(PickedProgram { path }))
    })
    .await;
    logged("tutor_program_pick", r)
}
