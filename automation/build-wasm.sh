#!/usr/bin/env bash
# Builds atlas-web for wasm32 and generates JS bindings into ui/src/lib/wasm/pkg/.
# Usage: bash automation/build-wasm.sh [--dev] [--draft]
# --draft adds the draft lesson bindings and writes to ui/src/lib/wasm/pkg-draft/.
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"

profile=release
cargo_flags=(--release)
out=ui/src/lib/wasm/pkg
target_dir=target
for arg in "$@"; do
  case "$arg" in
    --dev)
      profile=debug
      cargo_flags=()
      ;;
    # Development slice of the tutor pedagogy work: the draft lesson of schema 3. Built
    # into its own directories, so the normal package is never replaced by it.
    --draft)
      cargo_flags+=(--features draft-lesson)
      out=ui/src/lib/wasm/pkg-draft
      target_dir=target/draft
      ;;
    *)
      echo "build-wasm: unknown argument $arg" >&2
      exit 2
      ;;
  esac
done

lock_wb=$(awk '/^name = "wasm-bindgen"$/{getline; sub(/version = "/,""); sub(/"/,""); print}' Cargo.lock)
cli_wb=$(wasm-bindgen --version | awk '{print $2}')
if [[ "$lock_wb" != "$cli_wb" ]]; then
  echo "build-wasm: wasm-bindgen CLI $cli_wb does not match Cargo.lock $lock_wb" >&2
  exit 1
fi

cargo build -p atlas-web --target wasm32-unknown-unknown --locked --target-dir "$target_dir" "${cargo_flags[@]}"

mkdir -p "$out"
# The names of Rust functions are a third of the file and serve only stack traces.
wasm-bindgen --target web --remove-name-section --remove-producers-section --out-dir "$out" --out-name atlas_web \
  "$target_dir/wasm32-unknown-unknown/$profile/atlas_web.wasm"

# wc, not stat: its options differ between Linux and macOS.
bytes=$(wc -c <"$out/atlas_web_bg.wasm" | tr -d ' ')
gz=$(gzip -9c "$out/atlas_web_bg.wasm" | wc -c)
echo "build-wasm: $out/atlas_web_bg.wasm $bytes bytes ($gz gzip)"
