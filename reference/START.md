# Start here

## 1. Prepare the folder

Extract the ZIP into a fresh location and open the resulting atlas directory. This is the project root. Keep an existing implementation separate until you have compared changes. Do not copy multiple generations of Atlas into this folder. If an older HTML contains study progress, export from the old copy before switching.

    cd atlas
    bash automation/check.sh

This offline check uses Bash and Python 3.10+ with SQLite. It compares the rebuilt HTML byte for byte, tests SQL fixtures and verifies all twenty cards. It does not call Claude, install packages or compile Rust. To verify the original delivery run sha256sum -c SHA256SUMS before editing.

## 2. Recommended first run on NixOS

Use an isolated development account or workspace without unrelated projects, credentials or sensitive mounts. Keep the main machine’s NixOS configuration unchanged. Check your Claude account, model and billing settings before a long session. No model is pinned in this folder.

    claude

Paste the following instruction in that session.

> Read CLAUDE.md and MASTER.md fully. Inspect the reference and the current tree. Start at the first unmet stage in ROADMAP.md. Prepare a local Nix development shell and implement the application through the local release candidate. Keep STATUS.md current. Do not stop after planning. Report real test evidence and blockers in Russian.

The first run should create a project-local flake, lock it, resolve the native prerequisites and validate the first build. Use a toolchain with rustfmt, clippy and wasm32-unknown-unknown, Trunk, Git, Bash, Python, util-linux, coreutils, pkg-config, a C compiler and the Linux Tauri/WebKitGTK dependencies. Use a real display or a clearly identified virtual display for GUI tests. Rustup is optional when the Nix toolchain already includes the target.

## 3. Optional stage runner

After the shell exists, close any active coding session that could edit this folder. From the project root enter the development shell and inspect the runner.

    nix develop
    bash automation/run.sh --check

Confirm the required programs are present. Check your local claude --help against automation/run.sh before using the optional unattended mode. It calls Claude Code in print mode once per pending stage, up to 90 turns per invocation, and writes private logs under out/. The turn cap is not a spending limit. The current CLI account and policy determine access and cost. No paid application-provider test is authorized by this bundle.

    bash automation/run.sh

The runner uses acceptEdits and a short list of command permissions. Project builds can execute code. It is not a sandbox. If local policy blocks a command, use the interactive workflow and review the exact request. Never bypass approvals or weaken global settings. No need to install Atlas skill files in Claude’s home directory.

## 4. Resume

Interrupt with Ctrl+C. When the environment is ready, run the same command again. Existing .ok files are rechecked. To force a fresh pass after a change, move the affected and subsequent .ok files into a separate archive. Read STATUS.md, out/NN.md and the latest gate log first. A marker alone never proves that its stage is complete. A final release needs the review in REVIEW.md. Keep generated logs, personal backups and provider keys out of Git.
