//! The address of a provider. The learner's questions go there, so an address the app does not
//! know is confirmed in a dialog of the host, never on the page: a page that was tricked cannot
//! send the conversation somewhere else (owner, 2026-12-22).

use tauri::{AppHandle, State};

use super::commands::blocking;
use super::{Inner, Provider, TutorState, codes, is_cli};
use crate::commands::{CommandError, logged};
use atlas_tutor::consent::{Endpoint, parse_endpoint};

/// The services "Add provider" names itself (`ui/src/screens/settings/models/presets.ts`).
const KNOWN_HOSTS: [&str; 4] = [
    "api.anthropic.com",
    "api.openai.com",
    "generativelanguage.googleapis.com",
    "openrouter.ai",
];

/// `{ endpoint }`
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressRequest {
    /// The address as it is in the form.
    pub endpoint: String,
}

/// Scheme, host and port: what the learner confirms. A path on the same server is no new address.
fn origin(e: &Endpoint) -> String {
    let port = e.port.unwrap_or(if e.scheme == "https" { 443 } else { 80 });
    format!("{}://{}:{port}", e.scheme, e.host.to_ascii_lowercase())
}

/// Whether an address needs no confirmation: this computer, or a known service.
fn trusted(e: &Endpoint) -> bool {
    let standard = e.scheme == "https" && e.port.is_none_or(|p| p == 443);
    e.is_loopback() || (standard && KNOWN_HOSTS.contains(&e.host.to_ascii_lowercase().as_str()))
}

fn parsed(endpoint: &str) -> Result<Endpoint, CommandError> {
    parse_endpoint(endpoint.trim()).map_err(|e| CommandError::tutor(codes::destination(&e)))
}

impl TutorState {
    /// The learner confirmed this address (the dialog; tests and the fixture host directly).
    pub fn allow_address(&self, endpoint: &str) {
        if let Ok(e) = parse_endpoint(endpoint.trim()) {
            self.lock_plain().confirmed.insert(origin(&e));
        }
    }
}

/// Refuses a profile with an address the learner did not confirm and it did not have before.
/// One confirmation covers one save, so the page cannot come back to it later.
pub(super) fn check_confirmed(
    g: &mut Inner,
    p: &Provider,
    existing: Option<&Provider>,
) -> Result<(), CommandError> {
    if is_cli(p.kind) {
        return Ok(());
    }
    let e = parsed(&p.endpoint)?;
    let address = origin(&e);
    let had = existing.is_some_and(|q| {
        !is_cli(q.kind) && parse_endpoint(&q.endpoint).is_ok_and(|e| origin(&e) == address)
    });
    if trusted(&e) || had || g.confirmed.remove(&address) {
        return Ok(());
    }
    Err(CommandError::tutor("address_not_confirmed"))
}

/// Asks the learner about an address in a native dialog; `true` when it may be saved.
#[tauri::command]
pub async fn tutor_address_confirm(
    app: AppHandle,
    tutor: State<'_, TutorState>,
    request: AddressRequest,
) -> Result<bool, CommandError> {
    let tutor = tutor.inner().clone();
    let r = blocking(move || {
        use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
        let e = parsed(&request.endpoint)?;
        if trusted(&e) {
            return Ok(true);
        }
        let yes = app
            .dialog()
            .message(format!(
                "{}\n\nYour questions and the conversation around them will be sent there. \
                 Connect only if you entered this address yourself.",
                origin(&e)
            ))
            .title("Connect to this address?")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Connect".into(),
                "Cancel".into(),
            ))
            .blocking_show();
        if yes {
            tutor.allow_address(&request.endpoint);
        }
        Ok(yes)
    })
    .await;
    logged("tutor_address_confirm", r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_and_known_services_are_trusted() {
        for (url, ok) in [
            ("http://127.0.0.1:11434", true),
            ("http://localhost:1234/v1", true),
            ("https://api.openai.com/v1", true),
            ("https://API.OPENAI.com:443/v1", true),
            ("https://api.openai.com:8443/v1", false),
            ("https://api.openai.com.evil.example/v1", false),
            ("https://evil.example/api.openai.com", false),
            ("https://127.evil.example", false),
        ] {
            assert_eq!(trusted(&parse_endpoint(url).unwrap()), ok, "{url}");
        }
    }
}
