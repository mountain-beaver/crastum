<sub><b>English</b> · <a href="README.ru.md">Русский</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a></sub>

<h1><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/title-dark.svg"><img src="docs/media/title-light.svg" alt="Crastum. The AI tutor that checks you tomorrow." width="100%"></picture></h1>

Ask the AI you already use: Claude Code, Codex, Gemini CLI, Ollama or an API key. Crastum turns the answer into a short task, and brings the task back before you forget.

<a href="https://mountain-beaver.github.io/crastum/"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/demo-dark.svg"><img src="docs/media/demo-light.svg" alt="Open the web demo"></picture></a>&nbsp; <a href="#install"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/download-dark.svg"><img src="docs/media/download-light.svg" alt="Download"></picture></a>

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/hero-dark.webp"><img src="docs/media/hero-light.webp" alt="The cabin's height is the sine: a Ferris wheel turns from 40 to 140 degrees and the cabin stops at the same height. Today, it asks you: which angle has the same sine as 40 degrees? 140 degrees, correct. Tomorrow, it asks again, with nothing filled in." width="100%"></picture></p>

**Watch the cabin.** This page will ask you one question about it at the end.

Crastum is a free, open-source, local-first desktop app for Linux, macOS and Windows. The web demo runs the built-in topics in your browser, with no account and no AI key.

## Understanding fades when the chat closes

In a field experiment with nearly a thousand high school students, some practised with GPT-4. Then it was taken away. The study tested other software: no effect of Crastum has been measured.

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/study-dark.svg"><img src="docs/media/study-light.svg" alt="Grades compared with students who never had GPT-4. Plain GPT-4 chat: 48% higher while they had it, 17% lower after it was taken away. GPT-4 tutor with safeguards: 127% higher while they had it, harm largely mitigated after." width="100%"></picture></p>

<sub>Grades compared with students who never had access. <a href="https://doi.org/10.1073/pnas.2422633122">Bastani et al., PNAS 122(26), 2025</a>. This result is why the app asks you to solve something on your own, and asks again later.</sub>

## What Crastum does about it

**It explains, and you can touch the explanation.** Answers stream in with formulas, tables and code, sometimes with a graph, a diagram or a model you can move. Keep the good parts in the notes of the topic.

**It asks back.** One to three short tasks, built from your conversation. A definite answer is graded by the app on your computer, not by the AI that taught you. When a task asks you to explain in your own words, the model grades it, and the app labels that as an AI check.

**It comes back.** Tasks graded on your computer return on a schedule (FSRS-6). Miss one and it returns sooner. Solve it without help and it waits longer.

## Start without an AI

Seven topics (sine, parabola, slope, harmonic motion, Ohm's law, binary search, powers of two) and a 3D solids lab are built in. In the desktop app they need no account, no key and no network.

<p><picture><source media="(prefers-color-scheme: dark) and (max-width: 600px)" srcset="docs/media/models-phone-dark.webp"><source media="(max-width: 600px)" srcset="docs/media/models-phone-light.webp"><source media="(prefers-color-scheme: dark)" srcset="docs/media/models-dark.webp"><img src="docs/media/models-light.webp" width="100%" alt="Two of the built-in models: a cylinder cut by a plane, and harmonic motion as a turning point"></picture></p>

<details>
<summary><b>Everything that works without a model</b></summary>

No account and no API key are needed for:

- the seven built-in topics and their tasks, graded on your computer;
- the interactive models, including the sine Ferris wheel and the 3D solids lab;
- a small scripted tutor in the built-in topics (it reads English only);
- the review queue, the study plan and map, notes, and backups.

All of this works without a network in the desktop app. Free questions, and checks built from a conversation, need a model.

</details>

## Then bring your own

Claude Code, Codex CLI, Gemini CLI, Ollama, or an API key. No Crastum account, no analytics, no server of ours.

<details>
<summary><b>See a conversation in the app</b></summary>

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/chat-dark.png"><img src="docs/media/chat-light.png" alt="A conversation in Crastum: a question about 30 and 150 degrees, the explanation with a formula, and the interactive unit circle" width="100%"></picture></p>

</details>

<details>
<summary><b>Connect a model</b></summary>

Open Settings > AI & Tutor.

| Option | What you need |
|---|---|
| Claude Code, Codex CLI, Gemini CLI | The program installed and signed in (`claude`, `codex`, `gemini`). Crastum looks for it and offers to connect. |
| Another program | A custom CLI: pick the program; the question goes to its standard input. |
| Ollama | Ollama running on this computer with a downloaded model. |
| API key | Gemini AI Studio, Anthropic, OpenAI, OpenRouter or any server with the chat completions API. |

With a CLI, Crastum runs the official program you installed, under your own sign-in, and the terms of its provider apply.

</details>

<details>
<summary><b>What leaves your computer, and when</b></summary>

There is no account, no analytics and no server of ours. Data leaves your computer only as follows.

| Where | What | When |
|---|---|---|
| The model you connect | Your question, the conversation and attachments. A check of an answer in your own words also sends the task and that answer. | When you use a model. By default chat replies and understanding checks are sent without asking; per provider you can switch to asking once per topic or every time. |
| Your own bucket | Encrypted copies of your data. The storage still sees file sizes, times and device ids. | Only while sync is on. |
| GitHub | A request for the latest release number. It names only the app; GitHub sees your IP address, as with any request. | Once per start. Switch it off in Settings > Privacy & About; then it happens only when you press Check now. |

Links you click open in your browser or mail program.

Your data is in one SQLite database with its backups and logs:

- Linux: `~/.local/share/crastum/` (or under `$XDG_DATA_HOME`)
- macOS: `~/Library/Application Support/crastum/`
- Windows: `%APPDATA%\crastum\`

The database and backup files are not encrypted on disk. API keys are not in them: keys stay in memory until you close Crastum, or in the system keyring if you agree to that.

The web demo keeps what you type in your browser. It connects to no model, has no sync and does not check for new versions.

How the app is protected, and how to report a problem: [SECURITY.md](SECURITY.md).

</details>

<details>
<summary><b>Sync between your computers through your own bucket</b></summary>

You can connect your own S3-compatible bucket (Cloudflare R2 or another one). Everything is encrypted on your computer before it is uploaded, with a passphrase that is never stored and cannot be recovered.

Synced: topics, messages, notes, finished tasks and review history, generated lessons and a few preferences. Not synced: unfinished tasks, drafts, exams and checks, plans, models and keys. Details: [docs/sync.md](docs/sync.md).

</details>

## Install

Get the file for your system from [Releases](https://github.com/mountain-beaver/crastum/releases). The installers are not notarized and not signed with a paid certificate, so your system warns you the first time. Open your system below for the way past it.

<details>
<summary><b>Linux (x86_64)</b></summary>

Debian and Ubuntu: `sudo apt install ./Crastum_*.deb`.

AppImage: `chmod +x Crastum_*.AppImage`, then run it. It is built on Ubuntu 22.04 and needs that system's glibc or a newer one.

</details>

<details>
<summary><b>macOS 12 or newer, Intel and Apple silicon</b></summary>

Open the dmg and drag Crastum to Applications. The app has only an ad-hoc signature, so macOS blocks it at first. Either try to open it, then choose Open Anyway in System Settings > Privacy & Security, or remove the download mark in a terminal:

```sh
xattr -cr /Applications/Crastum.app
```

</details>

<details>
<summary><b>Windows</b></summary>

Run the `-setup.exe` (installs for your user only) or the `.msi`. When SmartScreen appears, choose More info, then Run anyway. If the WebView2 runtime is missing, the installer downloads it.

</details>

<details>
<summary><b>Check the download first</b></summary>

Download `SHA256SUMS` from [Releases](https://github.com/mountain-beaver/crastum/releases) too. In the folder with both files, run:

```sh
sha256sum --ignore-missing -c SHA256SUMS        # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS    # macOS
```

On Windows run `Get-FileHash .\<file> -Algorithm SHA256` in PowerShell and compare the result with the line in `SHA256SUMS`.

</details>

<details>
<summary><b>Build from source</b></summary>

#### Without Nix

You need [rustup](https://rustup.rs) 1.28 or newer, Node 26, pnpm 12.9.0, `bash`, and the system packages of Tauri 2.

- Debian or Ubuntu:

  ```sh
  sudo apt install build-essential curl file pkg-config libwebkit2gtk-4.1-dev \
    libgtk-3-dev libsoup-3.0-dev libdbus-1-dev librsvg2-dev libssl-dev libxdo-dev \
    patchelf xdg-utils
  ```

  For other distributions see the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).
- macOS: `xcode-select --install`.
- Windows: Microsoft C++ Build Tools, WebView2 and Git for Windows (see the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)). Run the commands in Git Bash and make sure `bash` on your path is the one of Git, not WSL. Clone with `git clone -c core.autocrlf=false -c core.eol=lf` so that files are not converted.

Then:

```sh
git clone https://github.com/mountain-beaver/crastum.git
cd crastum
rustup toolchain install          # the version pinned in rust-toolchain.toml
npm install --global pnpm@12.9.0
cargo install tauri-cli --version "^2.13.0" --locked
pnpm --dir ui install --frozen-lockfile
cd desktop
cargo tauri build                 # installers in ../target/release/bundle/
```

The web demo and the interface tests also need `cargo install wasm-bindgen-cli --version 0.2.130 --locked`, exactly this version. Then `pnpm --dir ui dev` from the repository root serves the demo at <http://localhost:5173>.

#### With Nix (x86_64 Linux)

```sh
./crastum            # builds what changed, then starts Crastum
./crastum --check    # builds and checks the app without opening a window
```

The script enters the dev shell of [flake.nix](flake.nix) by itself.

</details>

## Before you rely on it

- Version 0.1 is an early release by a small project. Expect rough edges and keep backups.
- The Windows and macOS builds have not been tried by hand.
- The content of the built-in lessons and the scripted tutor are in English only. The interface is in English and Russian, and a connected model answers in the language you write.
- Codex CLI and Gemini CLI were checked only without a sign-in: a full reply from them has not been verified.
- The system keyring option has been tested with a stand-in, not with a real keyring.

See [CHANGELOG.md](CHANGELOG.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

<details>
<summary><b>Repository map</b></summary>

| Path | Contents |
|---|---|
| [crates/core](crates/core) | `atlas-core`: tasks, grading, scheduling. No I/O. |
| [crates/store](crates/store) | SQLite storage and backups. |
| [crates/sync](crates/sync) | Encryption and the S3 client for sync. |
| [crates/tutor](crates/tutor) | Model adapters, consent and output checks. |
| [crates/web](crates/web) | WebAssembly wrapper for the web demo. |
| [desktop](desktop) | The Tauri 2 app. |
| [ui](ui) | The Svelte and TypeScript interface. |
| [packs](packs) | The built-in topics. |
| [reference](reference) | The original browser prototype and the data contracts the tests check against. |
| [docs](docs) | Technical notes, for example [development](docs/development.md), [tutor](docs/tutor.md) and [storage](docs/storage.md). |

</details>

## Still remember the wheel?

<p><img src="docs/media/wheel.webp" width="240" alt="The Ferris wheel at dusk"></p>

Which angle has the same sine as 40°? No scrolling up.

<details>
<summary><b>220°</b></summary>

Not this one. At 220° the cabin is below the hub, so the sine is negative. Look for the same height on the other side of the wheel, then pick again.

</details>
<details>
<summary><b>140°</b></summary>

Correct. At 40° and at 140° the cabin is at the same height, once on each side.

<p><img src="docs/media/answer.webp" width="100%" alt="The unit circle in Crastum: the points at 40 and 140 degrees lie on one horizontal line, sine about 0.64"></p>

</details>
<details>
<summary><b>320°</b></summary>

Not this one. At 320° the cabin is below the hub, so the sine is negative. Look for the same height on the other side of the wheel, then pick again.

</details>

If you had to think for a second, that second is what Crastum is for. **[Turn the wheel in your browser](https://mountain-beaver.github.io/crastum/)**, or [install the app](#install) and ask about something you want to keep.

---

<sub>The pictures show the real app; the check in them is sample text from a test model. Crastum was formerly called Atlas, and the Rust crates still carry the <code>atlas-</code> prefix. Licence: MIT OR Apache-2.0, at your option: <a href="LICENSE-MIT">LICENSE-MIT</a>, <a href="LICENSE-APACHE">LICENSE-APACHE</a>. Libraries, fonts and icons have their own licences; the app lists them in Settings &gt; Privacy &amp; About.</sub>
