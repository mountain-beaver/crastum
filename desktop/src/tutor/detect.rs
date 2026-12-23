//! What is installed on this computer (MVP v2, D-102): the known CLI programs in `PATH`
//! and a running Ollama. Nothing is saved and no prompt is sent.

use std::time::Duration;

use atlas_tutor::adapters::CliKind;
use atlas_tutor::adapters::probe::{probe_within, version_ok};
use atlas_tutor::consent::{Destination, ProviderKind};
use serde::Serialize;

use super::TutorState;

/// Time limit of the Ollama probe.
pub const OLLAMA_LIMIT: Duration = Duration::from_millis(1500);
/// Time limit of one `--version` run (Gemini CLI starts Node, which takes a second or two).
pub const VERSION_LIMIT: Duration = Duration::from_secs(5);
/// Programs without an adapter of their own that work as a custom CLI.
const CUSTOM_PROGRAMS: [&str; 1] = ["opencode"];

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
    let known = [CliKind::Claude, CliKind::Codex, CliKind::Gemini]
        .into_iter()
        .filter_map(|k| k.program().map(|p| (k.provider(), p)));
    let custom = CUSTOM_PROGRAMS.map(|p| (ProviderKind::CustomCli, p));
    let known = known.chain(custom).collect::<Vec<_>>();
    // Looking for a program may wait for the login shell, so not on an async worker.
    let looked = tutor.clone();
    let found = tauri::async_runtime::spawn_blocking(move || {
        known
            .into_iter()
            .map(|(kind, program)| (kind, program, looked.find_program(program)))
            .collect::<Vec<_>>()
    })
    .await
    .unwrap_or_default();
    let runs: Vec<_> = found
        .into_iter()
        .map(|(kind, program, path)| {
            let dest = path.as_deref().map(|p| destination(kind, p));
            let run = async move {
                match dest {
                    Some(d) => version_ok(&d, VERSION_LIMIT).await,
                    None => false,
                }
            };
            (kind, program, path, tauri::async_runtime::spawn(run))
        })
        .collect();
    let ollama = ollama(tutor.ollama_endpoint()).await;
    let mut clis = Vec::with_capacity(runs.len());
    for (kind, program, path, run) in runs {
        clis.push(DetectedCli {
            kind,
            program,
            path,
            version_ok: run.await.unwrap_or(false),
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

fn destination(provider: ProviderKind, endpoint: &str) -> Destination {
    Destination {
        provider,
        endpoint: endpoint.to_owned(),
        model: String::new(),
        args: Vec::new(),
    }
}
