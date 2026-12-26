#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ ${1:-} =~ ^0[1-7]$ ]] || exit 2
bash automation/check.sh
test -s STATUS.md
test -s "out/$1.md"
grep -qx 'PASS' "out/$1.md"
test -s Cargo.lock
cargo fmt --all -- --check
cargo test --locked -p atlas-core
cargo check --locked -p atlas-core --target wasm32-unknown-unknown
if [[ "$1" > 01 ]]; then
 test -s ui/Trunk.toml
 (cd ui && trunk build --release)
 test -s ui/dist/index.html
fi
if [[ "$1" > 02 ]]; then
 cargo check --locked -p atlas-desktop
 cargo test --locked -p atlas-desktop
fi
if [[ "$1" > 03 ]]; then test -s out/desktop.png; test -s out/mobile.png; test -s out/design-review.md; fi
if [[ "$1" > 04 ]]; then test -s out/provider-tests.txt; fi
if [[ "$1" > 05 ]]; then
 cargo clippy --locked -p atlas-core -p atlas-desktop --all-targets -- -D warnings
 test -s out/performance.md
 test -s out/e2e.txt
fi
if [[ "$1" == 07 ]]; then
 test -s README.md && test -s HANDOFF.md || exit 1
 test -s dist/web-demo.zip
 test -s dist/SHA256SUMS
 test -s CONTRIBUTING.md
 test -s SECURITY.md
 (cd dist && sha256sum -c SHA256SUMS)
fi
