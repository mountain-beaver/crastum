# Dependencies

Direct dependencies of Atlas, as pinned on 2026-12-16 (stage D1). Policy: reference/ARCHITECTURE.md §7. Exact versions live in `flake.lock`, `rust-toolchain.toml`, `Cargo.lock` and `ui/pnpm-lock.yaml`; this page records why each one is here and what replaces it if it has to go.

## Runtime (shipped in the desktop app or the web demo)

| Dependency | Version | Source | License | Why | Fallback |
|---|---|---|---|---|---|
| `tauri` | 2.13.1 | crates.io | Apache-2.0 OR MIT | Native host (D-10): window, system WebView, typed IPC, capabilities. Default features only. | Wry + tao directly (more glue, no ACL), or another WebView shell. |
| `tauri-build` (build) | 2.8.1 | crates.io | Apache-2.0 OR MIT | Generates the context, ACL manifests and `allow-<command>` permissions at build time. | Required by `tauri`; replaced together with it. |
| `serde` (`derive`) | 1.0.230 | crates.io | MIT OR Apache-2.0 | Serializes command errors across the IPC boundary; in `atlas-core` (stage 01) the pack schema, wire v1 types and session/assessment/plan snapshots. | Hand-written JSON (not worth it). |
| `serde_json` (`float_roundtrip`) | 1.0.157 | crates.io | MIT OR Apache-2.0 | `atlas-core` (stage 01): parses packs and wire messages into `Value` first (schema/wire version checked before the typed parse), canonical JSON for digests. `float_roundtrip` makes a numeric answer parse back to the same `f64`, so a replay keeps its digest (found by a property test). | Hand-written JSON parser (large, risky). |
| `sha2` (no default features) | 0.11.3 | crates.io (RustCrypto) | MIT OR Apache-2.0 | `atlas-core` (stage 01): SHA-256 pack digests (a changed digest at the same revision is a conflict, reference DATA.md) and submission payload digests. Pure Rust, builds for wasm32, no entropy or clock. | A small vendored SHA-256 with the NIST test vectors. |
| `thiserror` (no default features) | 2.0.21 | crates.io | MIT OR Apache-2.0 | `atlas-core` (stage 01): `Display` and `Error` for the typed error enums. Compile-time only (proc macro); not part of the public API. | Hand-written `Display` impls. |
| `rusqlite` (`bundled`, no default features) | 0.44.0 | crates.io | MIT (SQLite itself: public domain) | `atlas-store` (stage 03): the durable store. `bundled` compiles SQLite 3 into the binary, so every platform runs the same tested SQLite (WAL, `VACUUM INTO`, `user_version`) and no system library is needed. | `sqlite` crate or raw `libsqlite3-sys` (more unsafe glue); a JSON file per record (no transactions). |
| `tauri-plugin-dialog` | 2.9.0 | crates.io | Apache-2.0 OR MIT | Desktop host (stage 03): native open/save dialogs for backup export, restore and Markdown export. Called from Rust only (`blocking_save_file`/`blocking_pick_file`); the page gets no `dialog:` permission, so the UI never sees or sends a path. Pulls `rfd` (MIT) and `tauri-plugin-fs` as Rust dependencies; the fs plugin is not initialised and grants nothing. | `rfd` directly (no Tauri window parenting), or a fixed export folder without a dialog. |
| `tauri-plugin-single-instance` | 2.5.5 | crates.io | Apache-2.0 OR MIT | Desktop host (session 5.5a): a second start raises the open window instead of opening the same database twice. D-Bus on Linux, a mutex on Windows, a socket on macOS. | A lock file in the data folder plus an own message to the first window. |
| `tauri-plugin-opener` | 2.7.3 | crates.io | Apache-2.0 OR MIT | Desktop host (MVP v2, session 5): opens `https` and `mailto` links of replies in the learner's browser or mail program. Called from Rust only (`open_url`), after the host's own check of the address; the plugin is not registered and the page gets no `opener:` permission. | Starting `xdg-open`, `open` or `start` ourselves on three systems. |
| `reqwest` in `atlas-desktop` (same version and features policy as below) | 0.13.5 | crates.io | MIT OR Apache-2.0 | The release check (`update_check`): one GET to the GitHub API, no redirects, no proxy. Already in the tree through `atlas-tutor`. | Leave the check out. |
| `wasm-bindgen` | =0.2.130 (exact) | crates.io | MIT OR Apache-2.0 | Exposes `atlas-core` to JavaScript in the web demo. Exact pin because the CLI must match. | Raw `extern "C"` exports with manual memory passing. |
| `@tauri-apps/api` | 2.13.0 | npm | Apache-2.0 OR MIT | `invoke` and `isTauri` for the desktop bridge. Minor version matches the `tauri` crate. | `window.__TAURI_INTERNALS__.invoke` directly (unstable internal API). |
| `svelte` | 5.61.1 | npm | MIT | UI framework (D-10). Compiled away to a small runtime. | Any compile-to-JS framework; views would be rewritten. |
| `katex` | 0.19.1 | npm | MIT (fonts: SIL OFL 1.1) | Formulas in tutor replies, offline. CSS and fonts are bundled by Vite (no CDN) and stay files: `font-src 'self'` refuses data: URLs, so `assetsInlineLimit` never inlines a font. Used only as `katex.render` into a DOM node with `trust: false`: it sets styles through the CSSOM, which the CSP (`style-src 'self'`) allows, while the HTML string of `renderToString` would lose them. Its `commander` dependency belongs to the CLI and is not bundled. | Temml (MathML only; WebKitGTK renders it less evenly). |
| `marked` | 18.4.2 | npm | MIT | Markdown of tutor replies to HTML, with a small extension that keeps `$…$` and `$$…$$` for KaTeX. No dependencies. Its output is untrusted until DOMPurify has cleaned it. | `markdown-it` (six dependencies). |
| `dompurify` | 3.5.2 | npm | MPL-2.0 OR Apache-2.0 | The one gate between a model's text and the page: Markdown HTML and, a second time after the Rust allowlist, SVG diagrams. Explicit tag and attribute allowlists, no `style`, no remote address. | The browser Sanitizer API once WebKitGTK ships it. |

`atlas-core` (stage 01) depends on `serde`, `serde_json`, `sha2` and `thiserror`: 21 crates in its normal tree on the host (20 on wasm32, without `cpufeatures`), including the proc-macro crates, all MIT OR Apache-2.0 except `memchr` (Unlicense OR MIT), `zmij` (MIT) and `unicode-ident` (adds Unicode-3.0, a proc-macro input only). The gate fails if a clock, entropy, JS or async crate enters that tree, and if a direct dependency of `atlas-core` is missing from this page. Workspace transitive weight after stage 01: 398 crates in `Cargo.lock` (D1: 380; the 18 new ones are mostly `proptest`, test-only). Of the D1 set, almost all come from `tauri`; 5 are MPL-2.0: `cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`, `selectors`, file-level copyleft, compatible with distributing the app under MIT OR Apache-2.0. `atlas-web` adds `wasm-bindgen` and its macro crates to the core's tree; since stage 02 it also depends directly on `serde` and `serde_json` (already in the core's tree, no new crate) to decode the JSON requests of its bindings and encode the replies (docs/core.md). The web WASM module was 36 KB (15 KB gzip) at D1; stage 01 does not change the bindings, so unused core code is not linked in yet.

### `atlas-tutor` (stage 05, adapter part)

The pure part of `atlas-tutor` (registry, policy, contracts, consent, local tutor, slots, meter, secrets) uses only `atlas-core`, `serde`, `serde_json` and `thiserror` and builds for wasm32 with `--no-default-features`. The default `adapters` feature adds the network and CLI adapters for the native host:

| Dependency | Version | Source | License | Why | Fallback |
|---|---|---|---|---|---|
| `atlas-core` | workspace | this repository | MIT OR Apache-2.0 | Scene outputs, solids, plan budget, modes, wire limits and digests used to recompute every checkable output. | None (the core is the authority). |
| `serde`, `serde_json`, `thiserror` | as above | crates.io | MIT OR Apache-2.0 | Typed skill payloads (`deny_unknown_fields`), canonical JSON for the consent digest, fixed error messages. | As above. |
| `tokio` (`rt`, `time`, `process`, `io-util`, `sync`, `macros`; dev: `rt-multi-thread`, `net`) | 1.54.2 | crates.io | MIT | Timeouts, cancellation (`select!`), child processes with piped stdio and `kill_on_drop`. Already in the tree through `tauri`. | `async-process` + `futures-timer` (more glue). |
| `reqwest` (no default features; `rustls-no-provider`, `stream`, `http2`) | 0.13.5 | crates.io | MIT OR Apache-2.0 | HTTPS with streamed bodies; redirects off and no proxy per client. | `hyper` + `hyper-rustls` directly. |
| `rustls` (`ring`, `std`, `tls12`, `logging`; no default features) | 0.23.46 | crates.io | Apache-2.0 OR ISC OR MIT | Installs the `ring` crypto provider for reqwest, avoiding `aws-lc-sys` (CMake and NASM on Windows and macOS CI). Platform certificate verification comes with reqwest (`rustls-platform-verifier`). | `aws-lc-rs` provider (reqwest's default `rustls` feature). |
| `futures-util` (`std`) | 0.3.34 | crates.io | MIT OR Apache-2.0 | `StreamExt::next` over the response body stream. | A manual `poll_next` loop. |
| `tempfile` | 3.27.0 | crates.io | MIT OR Apache-2.0 | Private (0700) per-call working directory and isolated CLI home, removed on drop. | `std::fs::create_dir` with a random name and a drop guard. |
| `process-wrap` (Windows only; `tokio1`, `job-object`, `kill-on-drop`, `creation-flags`) | 11.1.0 | crates.io | Apache-2.0 OR MIT | Puts a CLI and its helpers into a Job Object without `unsafe` here (`#![forbid(unsafe_code)]` stays), so cancel ends the whole tree. | `win32job`, or `taskkill /T /F` from the system folder. |

Stage 05 adds 37 crates to `Cargo.lock` (398 to 435 external, plus `atlas-tutor`): the TLS stack (`rustls`, `ring`, `rustls-webpki`, `rustls-platform-verifier` with its Android, macOS (`security-framework`) and Windows (`schannel`, `windows-*` targets) backends, `webpki-root-certs`, `openssl-probe`, `rustls-native-certs`, `tokio-rustls`, `hyper-rustls`, `untrusted`, `subtle`, `zeroize`), `h2`, `tokio-macros`, `signal-hook-registry` and `getrandom`. None reaches `atlas-core` or the wasm32 build; `atlas-tutor` with default features has 149 crates in its normal tree, 30 without. Ollama itself is a dev-shell tool (`ollama` in `flake.nix`, 0.40.22, MIT), not a Rust dependency.

Stage 01b (pack schema 2) adds no dependency: `Cargo.toml` files and `Cargo.lock` are unchanged. The schema 2 validator walks `serde_json::Value` by hand (to collect every issue with a JSON Pointer), the expression grammar is a hand-written tokenizer and recursive-descent parser in `atlas-core::expr` (no expression crate, no `eval`), and the graph check is a transitive closure over at most 100 tasks. Tests reuse `proptest`.

Stage 03 adds the workspace crate `atlas-store` (SQLite persistence over `atlas-core`; depends on `atlas-core`, `serde`, `serde_json`, `thiserror` and `rusqlite`) and gives the desktop host `atlas-store`, `serde_json` and `tauri-plugin-dialog`. `Cargo.lock` grows from 398 to 411 packages: `rusqlite`, `libsqlite3-sys` (with the `cc` build of SQLite), `fallible-iterator`, `fallible-streaming-iterator`, a second `hashbrown`/`indexmap` pair, `vcpkg` (Windows build helper, unused on Linux), and `tauri-plugin-dialog`, `tauri-plugin`, `tauri-plugin-fs`, `rfd`, `objc2-uniform-type-identifiers` (macOS only) for the dialogs. A new direct dependency is added to this page.

### Stage 05ui (tutor in the desktop host and the web demo)

| Dependency | Version | Source | License | Why | Fallback |
|---|---|---|---|---|---|
| `atlas-tutor` | workspace | this repository | MIT OR Apache-2.0 | The tutor: `atlas-desktop` with the `adapters` feature (network and CLI adapters), `atlas-web` with `default-features = false` (local tutor only, builds for wasm32). | None (the tutor is part of Atlas). |
| `keyring` | 4.2.0 | crates.io | MIT OR Apache-2.0 | Optional OS keyring for provider keys, only after the learner's separate consent (D-32): picks the platform store (Secret Service over `zbus` on Linux, Keychain, Credential Manager). Default features (`v1` compatibility layer). | Keys in memory only (the default anyway); the keyring switch then reports `available: false`. |
| `keyring-core` | 1.1.0 | crates.io | MIT OR Apache-2.0 | The keyring API: an entry in a given store (`Entry::new_in_store`) and the in-memory `mock::Store` used by the host tests. | Call the platform store crates directly. |
| `lopdf` (no default features) | 0.48.0 | crates.io | MIT | Text extraction for `pdf_import` (pure Rust; no clock or thread-pool features). Parser panics are caught and reported as `not_pdf`. | `pdf-extract` (more complete text layout, more dependencies) or importing pasted text only. |
| `tauri` (dev, feature `test`) | 2.13.1 | crates.io | Apache-2.0 OR MIT | `tauri::test::mock_app` gives the fixture host (`desktop/examples/fixture_host.rs`) and the host tests real `State` for the same command functions the app registers. Not in the shipped binary. | A hand-written state container and duplicated command glue. |

Stage 05ui adds 66 crates to `Cargo.lock` (449 to 515 entries): the Secret Service stack of `keyring` (`zbus`, `zvariant`, `secret-service` with its AES and HKDF crates, the `async-*` executor crates), the macOS and Windows keyring stores (compiled only on their platforms) and `lopdf`'s parsers (`nom`, `encoding_rs`, `weezl`, the AES and MD5 crates for encrypted PDFs). Licenses of the added crates: MIT and/or Apache-2.0 59, BSD-3-Clause (alone or combined with MIT or Apache-2.0) 7, Unicode-3.0 with MIT/Apache-2.0 2, Zlib OR Apache-2.0 OR MIT 1 (counted per package version with `cargo metadata`). No copyleft licenses. The fixture host needs no new HTTP crate (`std::net`).

## Build and test tools (never needed at runtime)

| Dependency | Version | Source | License | Why | Fallback |
|---|---|---|---|---|---|
| `fsrs` (dev) | =7.0.0 (exact) | crates.io (open-spaced-repetition/fsrs-rs) | BSD-3-Clause | `atlas-core` stage 04: reference implementation for the FSRS-6 scheduler test (`crates/core/tests/fsrs_reference.rs`); the core's own f64 FSRS-6 is checked against `FSRS::new(&FSRS6_DEFAULT_PARAMETERS)` step by step. Test-only: its normal tree (`ndarray`, `rand`, `rayon`, `snafu`; 20 new crates in `Cargo.lock`, 449 to 469) never reaches the core (checked by the gate). Chosen over `rs-fsrs` (last release 2024-10, a `chrono` clock in its API) for maintenance and because it is the reference implementation of the FSRS authors. | The published FSRS-6 test vectors copied into a fixture. |
| `proptest` (dev) | 1.12.0 | crates.io | MIT OR Apache-2.0 | `atlas-core` property tests (stage 01): validation never panics on arbitrary JSON or text, round trips, numeric bounds, session determinism and idempotence, seeded permutations, budget arithmetic. Test-only; its `rand` never reaches the core's normal tree (checked by the gate). | Hand-rolled seeded generators in tests (no shrinking). |
| nixpkgs | `nixpkgs-unstable` @ `0826434` | GitHub, `flake.lock` | MIT (expressions) | Reproducible dev shell (D-12). Unstable is needed for `cargo-tauri` 2.13 and `wasm-bindgen-cli` 0.2.130. | `nixos-26.05` with overlays for the two newer tools. |
| rust-overlay | `5c68049` | GitHub (oxalica), `flake.lock` | MIT | Pinned Rust toolchain from `rust-toolchain.toml` with the wasm32 target (D-12). | nixpkgs `rustc` + `cargo` (no wasm32 std), or fenix. |
| Rust toolchain | 1.100.1 (rustfmt, clippy, rust-analyzer, rust-src, wasm32-unknown-unknown) | rust-overlay / static.rust-lang.org | MIT OR Apache-2.0 | Compiler for core, web and desktop. | Any newer stable after re-running the gate. |
| wasm-bindgen-cli | 0.2.130 | nixpkgs `wasm-bindgen-cli_0_2_130` | MIT OR Apache-2.0 | Generates JS bindings for `atlas-web`. `automation/lib/versions.sh` fails on a mismatch with `Cargo.lock`. | `cargo install wasm-bindgen-cli --version 0.2.130` inside the shell. |
| cargo-tauri (Tauri CLI) | 2.13.0 | nixpkgs | Apache-2.0 OR MIT | `cargo tauri dev` and packaging. Same minor as the crate (checked by the gate). | `@tauri-apps/cli` 2.13.1 from npm. |
| cargo-nextest | 0.9.151 | nixpkgs | Apache-2.0 OR MIT | Runs the Rust tests in parallel, one process per test. It does not run doc tests: `cargo test --workspace --doc` does. | `cargo test`, about two times slower here; CI and the stage gates still use it. |
| Node.js | 26.15.0 (Active LTS "Lithium") | nixpkgs `nodejs_26` | MIT | Runs Vite, svelte-check and Vitest at build time only (D-10). | Node 24 (maintenance LTS). |
| pnpm | 12.9.0 | nixpkgs | MIT | Package manager with a strict, content-addressed lockfile. | npm with `package-lock.json`. |
| `vite` | 8.4.4 | npm | MIT | Bundler and dev server; Tauri's recommended frontend tool. | Rolldown/Rollup directly. |
| `@sveltejs/vite-plugin-svelte` | 7.3.3 | npm | MIT | Svelte compilation in Vite. | None needed while Vite is used. |
| `typescript` | 6.0.3 | npm | Apache-2.0 | Type checking of the UI. | None (TypeScript is part of D-10). |
| `svelte-check` | 4.8.1 | npm | MIT | Type and a11y diagnostics for `.svelte` files (`pnpm check`, warnings fail). | `tsc` only (misses Svelte templates). |
| `vitest` | 5.1.2 | npm | MIT | UI unit tests, including the real WASM module. | Node's built-in test runner. |
| `@tsconfig/svelte` | 5.0.9 | npm | MIT | Base `tsconfig` for Svelte. | Inline compiler options. |
| `@types/node` | 26.6.12 | npm | MIT | Types for `vite.config.ts` and tests (not for app code). | None. |
| `jsdom` (dev) | 31.3.0 | npm | MIT | A DOM for the unit tests of the sanitizers and of rendered Markdown (`// @vitest-environment jsdom`); the environment DOMPurify's own tests use. Never shipped. | `happy-dom` (DOMPurify advises against it), or browser tests only. |
| `axe-core` | 4.14.1 | npm | MPL-2.0 | Accessibility engine of the D2 browser suite; `ui/tests/e2e` injects `node_modules/axe-core/axe.min.js` into the page (no CDN). Never shipped. Same version as the D0 reference baseline. | Pa11y or the browsers' accessibility trees (much weaker). |
| pytest, pytest-xdist | 9.1.1, 3.8.0 | nixpkgs, same revision | MIT | Runner of the D2 browser suite (`ui/tests/e2e`, one file per screen area) and parallel workers. | Plain Python scripts like `automation/lib/web_smoke.py`. |
| Python Playwright | 1.64.0 with browsers 1.64.1 (`playwright-driver.browsers`) | nixpkgs, same revision | Apache-2.0 | Web smoke tests in Chromium, Firefox and WebKit. | Node Playwright from npm (would need its own browsers). |
| Pillow | nixpkgs | nixpkgs | MIT-CMU | Checks that the native screenshot is not blank. | ImageMagick `identify`. |
| WebKitGTK 4.1, GTK 3, libsoup 3, glib-networking, librsvg, OpenSSL, libayatana-appindicator, libxdo | nixpkgs (WebKitGTK 2.54.3) | nixpkgs | LGPL/MIT/Apache family | Tauri's Linux system libraries (tauri.app prerequisites, NixOS wiki). Linked dynamically from the system at runtime. | Distribution packages on non-Nix systems. |
| Xvfb, xdotool, xprop, ImageMagick, dbus | nixpkgs | nixpkgs | MIT/X11 family, ImageMagick license, AFL/GPL (dbus tools) | Native launch test on a private virtual display with a private session bus. | A headless Wayland compositor (cage/weston). |

UI npm tree: 66 packages in `ui/pnpm-lock.yaml`, all build-time. Licenses: MIT 52, Apache-2.0 5, MPL-2.0 3 (`lightningcss`, a Vite dependency, and `axe-core`, test only; neither is shipped), ISC 1, BSD-3-Clause 1, Apache-2.0 OR MIT 1.

## Sync (session 5.5b, `atlas-sync`)

No AWS SDK: SigV4 is about a hundred lines over `hmac` and `sha2`, tested with the official vectors.

| Dependency | Version | Source | License | Use | Alternative |
|---|---|---|---|---|---|
| `argon2` | 0.6.0 | crates.io | MIT OR Apache-2.0 | Master key from the passphrase (Argon2id). Built with optimization in dev profiles too. | `scrypt`. |
| `chacha20poly1305` | 0.11.0 | crates.io | Apache-2.0 OR MIT | Encrypts every object. | `aes-gcm` (slow without AES instructions). |
| `hkdf`, `hmac`, `sha2` | 0.13.0, 0.13.0, 0.11.3 | crates.io | MIT OR Apache-2.0 | Key and nonce per object; request signatures. | `ring` only. |
| `getrandom` | 0.4.4 | crates.io | MIT OR Apache-2.0 | Salts, vault and device ids. | `rand`. |
| `zeroize` | 1.9.2 | crates.io | Apache-2.0 OR MIT | Wipes keys on drop. | Manual overwrite. |
| `unicode-normalization` | 0.1.26 | crates.io | (MIT OR Apache-2.0) AND Unicode-3.0 | The passphrase and typed text answers in NFC: the same on every keyboard and system. | None. |
| `quick-xml` | 0.42.0 | crates.io | MIT | Object listings and error codes of the storage. | Hand-written parser. |
| `base64` | 0.23.1 | crates.io | MIT OR Apache-2.0 | Header fields and the keyring entry. | Hexadecimal. |

## Updating

1. `nix flake update` and adjust `rust-toolchain.toml` / the `wasm-bindgen-cli_*` attribute together with the `wasm-bindgen` pin in `Cargo.toml`.
2. `cargo update`, `pnpm --dir ui update` (keep `@tauri-apps/api` on the same minor as `tauri`).
3. `bash automation/gate.sh mvp2` must pass, then update this table.

## Bundled assets

| Asset | Source | License | Notice |
|---|---|---|---|
| Geist 1.5.0 variable, Latin and Cyrillic subsets (`ui/src/assets/fonts/geist-*.woff2`) | `geist-font` of nixpkgs, cut with fonttools | SIL OFL 1.1 | `ui/src/assets/fonts/GEIST-LICENSE.txt`, shipped as `licenses/GEIST-LICENSE.txt` |
| Inter 4 variable, Latin and Cyrillic subsets (`ui/src/assets/fonts/*.woff2`) | `reference/prototype/assets/` | SIL OFL 1.1 | `ui/src/assets/fonts/INTER-LICENSE.txt`, shipped as `licenses/INTER-LICENSE.txt` |
| JetBrains Mono 2.304 variable, subset (`ui/src/assets/fonts/jetbrains-mono.woff2`, 25 KB: Latin, Greek, super- and subscripts, arrows, maths and key signs; `jetbrains-mono-cyrillic.woff2`: U+0400-045F, U+0490-0491, U+2116) | nixpkgs `jetbrains-mono.src` (`fonts/variable/JetBrainsMono[wght].ttf`), subset with fontTools `pyftsubset` | SIL OFL 1.1 | `ui/src/assets/fonts/JETBRAINS-MONO-LICENSE.txt`, shipped as `licenses/JETBRAINS-MONO-LICENSE.txt` |
| Icon geometry (`ui/src/lib/icons/icons.ts`) | Lucide, via the reference prototype's icon table | ISC | `ui/src/lib/icons/LUCIDE-LICENSE.txt`, shipped as `licenses/LUCIDE-LICENSE.txt` |
| Skill registry (`ui/src/lib/demo/skills.json`) | `reference/skills/registry.json`, unchanged | project content (MIT OR Apache-2.0) | none needed |
