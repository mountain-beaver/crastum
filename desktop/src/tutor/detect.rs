//! What is installed on this computer (MVP v2, D-102): the known CLI programs in `PATH`
//! and a running Ollama. Nothing is saved and no prompt is sent.

use std::time::Duration;

use atlas_tutor::adapters::CliKind;
use atlas_tutor::adapters::probe::{
    VersionState, needs_model, offered_models, probe_within, version_ok,
};
use atlas_tutor::consent::{Destination, ProviderKind};
use serde::Serialize;

use super::TutorState;
use super::auto::{LIMIT, settle_program};

/// Time limit of the Ollama probe.
pub const OLLAMA_LIMIT: Duration = Duration::from_millis(1500);
/// Time limit of one `--version` run (Gemini CLI starts Node, which takes a second or two).
pub const VERSION_LIMIT: Duration = Duration::from_secs(5);
/// Time limit of asking OpenCode for its models (two short runs at the same time).
const MODELS_LIMIT: Duration = Duration::from_secs(8);

/// One program Crastum looks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetectedCli {
    /// The provider kind to connect it with.
    pub kind: ProviderKind,
    /// Program name.
    pub program: &'static str,
    /// Where it was found in `PATH`.
    pub path: Option<String>,
    /// `--version` ran; says nothing about a sign-in (`tutor_test` does).
    pub version_ok: bool,
    /// Its models, when a connection needs one chosen (OpenCode); empty when it is signed out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<String>,
}

/// A running Ollama.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetectedOllama {
    /// Base URL.
    pub endpoint: String,
    /// Installed models.
    pub models: Vec<String>,
}

/// `tutor_detect_local`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetectedLocal {
    /// Every program looked for, found or not.
    pub clis: Vec<DetectedCli>,
    /// Ollama, when it answers on this computer.
    pub ollama: Option<DetectedOllama>,
}

/// Looks for the programs and for Ollama, all at the same time.
pub async fn detect(tutor: &TutorState) -> DetectedLocal {
    let known = [
        CliKind::Claude,
        CliKind::Codex,
        CliKind::Gemini,
        CliKind::OpenCode,
    ];
    let runs: Vec<_> = known
        .into_iter()
        .filter_map(|k| k.program().map(|p| (k.provider(), p)))
        .map(|(kind, program)| {
            let t = tutor.clone();
            let run = async move {
                let Some(s) = settle_program(&t, kind, LIMIT, VERSION_LIMIT).await else {
                    return (None, false, Vec::new());
                };
                let d = destination(kind, &s.path);
                let runs = match s.version {
                    Some(v) => v == VersionState::Good,
                    None => version_ok(&d, VERSION_LIMIT).await,
                };
                let models = if needs_model(kind) {
                    offered_models(&d, MODELS_LIMIT).await
                } else {
                    Vec::new()
                };
                (Some(s.path), runs, models)
            };
            (kind, program, tauri::async_runtime::spawn(run))
        })
        .collect();
    let ollama = ollama(tutor.ollama_endpoint()).await;
    let mut clis = Vec::with_capacity(runs.len());
    for (kind, program, run) in runs {
        let (path, version_ok, models) = run.await.unwrap_or_default();
        clis.push(DetectedCli {
            kind,
            program,
            path,
            version_ok,
            models,
        });
    }
    DetectedLocal { clis, ollama }
}

async fn ollama(endpoint: &str) -> Option<DetectedOllama> {
    let dest = destination(ProviderKind::Ollama, endpoint);
    let r = probe_within(&dest, None, OLLAMA_LIMIT).await;
    r.models.map(|models| DetectedOllama {
        endpoint: endpoint.to_owned(),
        models,
    })
}

pub(super) fn destination(provider: ProviderKind, endpoint: &str) -> Destination {
    Destination {
        provider,
        endpoint: endpoint.to_owned(),
        model: String::new(),
        args: Vec::new(),
        effort: None,
    }
}
