#!/usr/bin/env bash
# Prints the toolchain versions used by the gate and checks pinned pairs that must match.
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT"

rustc --version
cargo --version
wasm-bindgen --version
cargo tauri --version
echo "node $(node --version)"
echo "pnpm $(pnpm --version)"
python --version
python -c 'import importlib.metadata as m; print("python-playwright", m.version("playwright"))'
echo "PLAYWRIGHT_BROWSERS_PATH=$PLAYWRIGHT_BROWSERS_PATH"
Xvfb -version 2>&1 | grep -i 'X.Org X Server' || true
pkg-config --modversion webkit2gtk-4.1 | sed 's/^/webkit2gtk-4.1 /'

# rust-toolchain.toml channel must be the active rustc.
want_rust=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
have_rust=$(rustc --version | awk '{print $2}')
[[ "$want_rust" == "$have_rust" ]] || {
  echo "rustc $have_rust != rust-toolchain.toml $want_rust" >&2
  exit 1
}

# wasm-bindgen CLI must equal the locked crate version exactly.
lock_wb=$(awk '/^name = "wasm-bindgen"$/{getline; sub(/version = "/,""); sub(/"/,""); print}' Cargo.lock)
cli_wb=$(wasm-bindgen --version | awk '{print $2}')
[[ -n "$lock_wb" && "$lock_wb" == "$cli_wb" ]] || {
  echo "wasm-bindgen CLI $cli_wb != Cargo.lock $lock_wb" >&2
  exit 1
}
echo "wasm-bindgen crate=$lock_wb cli=$cli_wb: match"

# Tauri CLI and tauri crate must share major.minor.
lock_tauri=$(awk '/^name = "tauri"$/{getline; sub(/version = "/,""); sub(/"/,""); print}' Cargo.lock)
cli_tauri=$(cargo tauri --version | awk '{print $2}')
[[ "${lock_tauri%.*}" == "${cli_tauri%.*}" ]] || {
  echo "tauri crate $lock_tauri and tauri-cli $cli_tauri differ in major.minor" >&2
  exit 1
}
echo "tauri crate=$lock_tauri cli=$cli_tauri: major.minor match"

# @tauri-apps/api (UI) must share major.minor with the tauri crate.
ui_api=$(sed -n 's/.*"@tauri-apps\/api": *"[~^]*\([0-9][^"]*\)".*/\1/p' ui/package.json)
[[ -n "$ui_api" && "${ui_api%.*}" == "${lock_tauri%.*}" ]] || {
  echo "@tauri-apps/api $ui_api and tauri crate $lock_tauri differ in major.minor" >&2
  exit 1
}
echo "@tauri-apps/api=$ui_api tauri crate=$lock_tauri: major.minor match"
