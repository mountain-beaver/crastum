# Development

All commands run from the repository root and work in fish and bash. Every tool comes from the Nix dev shell; nothing is installed globally.

## Enter the dev shell

Once per clone (direnv then loads the shell on every `cd`):

```fish
direnv allow
```

Without direnv:

```fish
nix develop -c fish     # or plain `nix develop` for bash
```

The shell provides Rust 1.100.1 (with `wasm32-unknown-unknown`), wasm-bindgen-cli 0.2.130, Tauri CLI 2.13, Node 26 LTS, pnpm, Python Playwright with browsers from the same nixpkgs, Xvfb and the Tauri Linux libraries. It unsets `LD_LIBRARY_PATH`, which breaks WebKitGTK and Nix browsers when it points at host libraries.

First time only, install UI packages from the lockfile:

```fish
pnpm --dir ui install --frozen-lockfile
```

## Layout

| Path | Package | Role |
|---|---|---|
| `crates/core` | `atlas-core` | Pure Rust domain core. No I/O. |
| `crates/web` | `atlas-web` | wasm-bindgen wrapper for the web demo. |
| `desktop` | `atlas-desktop` | Tauri 2 host with typed commands. |
| `ui` | `atlas-ui` | Svelte 5 + TypeScript + Vite UI shared by both hosts. |
| `automation` | | The gate and helper scripts. |

The UI is built in one of two explicit flavours. `pnpm build` makes the **web** bundle in `ui/dist`, which computes through WebAssembly. `pnpm build:app` makes the **desktop** bundle in `ui/dist-app`, which computes only through the Tauri commands. The desktop bundle shows a "Native bridge unavailable" error with a Retry button when it has no native bridge. The web bundle refuses to run inside the desktop app. Neither falls back to the other path.

## Web demo

```fish
pnpm --dir ui dev
```

Open http://localhost:5173. The script first rebuilds `atlas-web` and its bindings (`automation/build-wasm.sh`).

Static build: `pnpm --dir ui build` writes `ui/dist`, which any static file server can serve from any folder (relative asset paths).

## Desktop app

```fish
./crastum            # builds what changed, then opens Crastum
./crastum --check    # builds and checks the app without opening a window
./crastum --rebuild  # builds everything again
```

It enters the Nix dev shell by itself, builds the interface (`vite --mode app`) into `ui/dist-app` and the release binary into `target/app`. What is embedded and the CSP come from `desktop/tauri.conf.json` alone. The first build takes a few minutes; later starts skip the build when no source changed. Data stays in `$XDG_DATA_HOME/crastum` (or `CRASTUM_DATA_DIR`).

With hot reload (starts Vite on port 5183 and opens the window): `cd desktop && cargo tauri dev`.

`cargo build` embeds whatever `ui/dist-app` holds at that moment, so build the interface first: `pnpm --dir ui run build:app`. A web bundle embedded by mistake shows "Wrong build for this host".

Installer packages: `cd desktop && cargo tauri build --bundles deb`. The packages people install come from `.github/workflows/release.yml`: a package built inside the Nix shell links to `/nix/store` and runs nowhere else, and the AppImage tools do not find the GTK files of NixOS.

## Tests and checks

```fish
cargo fmt --all                                            # format (CI uses --check)
cargo clippy --workspace --all-targets -- -D warnings      # lint; needs ui/dist-app to exist
cargo nextest run --workspace                              # Rust tests in parallel; needs ui/dist-app to exist
cargo test --workspace --doc                               # doc tests, which nextest does not run
pnpm --dir ui run check                                    # svelte-check + tsc, warnings fail
pnpm --dir ui run test                                     # Vitest, including the real WASM module
```

Browser suites (pytest, Playwright) live in `ui/tests/`; each `conftest.py` says what to build first. `mvp2` is the release check on the interface that ships, `e2e`, `core`, `learning` and `quality` drive the web build, `tutor` the desktop commands against a loopback model.

## Gate

```fish
bash automation/gate.sh mvp2
```

The one check before a release (`automation/lib/gate_mvp2.sh`): the reference bundle, the host commands in the four places that name them, format, clippy, tests, the interface, the release app and the `mvp2` browser suite. It enters the dev shell by itself, stops at the first failing step and exits non-zero. Logs: `out/mvp2/logs/`, step table: `out/mvp2/steps.tsv`.

By hand, not part of the gate: `automation/lib/native_smoke.sh` and `native_store_smoke.sh` (the real window on a private display), `perf_06.py` (speed and memory), `quality_06.py licenses` (licences of every dependency), `live_05.sh` and `live_05b.sh` (a real local model).

## Pictures of the README

The six pages and their pictures are made in `automation/readme/src/`: the text in `md/d.<language>.md`, every word inside a picture in `text/<language>.json`, the numbers in the pictures from a learner played through the real app.

```sh
cd automation/readme/src
./sh python shoot.py --suites <folder> --lang en,ru,de,es,pt-BR,zh-CN   # about 10 minutes; the folder holds dist, dist-app, dist-desktop, fixture_host
./sh python build_d.py en ru de es pt-BR zh-CN                          # only the text
./sh python build_d.py --install                                        # into README*.md and docs/media/readme/
```

`automation/readme/d/gh-<language>.html` shows a page as GitHub does, without the network. The preview needs `cmark-gfm` in the Nix store. Do not edit `README*.md` by hand: the next install would write over it. Chinese pages use the English interface. `bash automation/readme/card.sh <new folder>` draws the card for shared links.
