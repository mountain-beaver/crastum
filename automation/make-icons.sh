#!/usr/bin/env bash
# Makes the app icons in desktop/icons from ui/public/favicon.svg, the one drawing of the mark
# on its tile (ui/src/lib/icons/brand-mark.ts repeats its path). Run inside the Nix dev shell
# after the mark changes: automation/make-icons.sh
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
work=$(mktemp -d)
src=ui/public/favicon.svg
out=desktop/icons

cargo tauri icon "$src" -o "$work/full" >/dev/null
# macOS draws no tile of its own: icons there keep a margin of a tenth on each side.
sed 's/viewBox="0 0 32 32"/viewBox="-4 -4 40 40"/' "$src" >"$work/inset.svg"
cargo tauri icon "$work/inset.svg" -o "$work/inset" >/dev/null

for f in 32x32.png 128x128.png 128x128@2x.png icon.png icon.ico; do cp "$work/full/$f" "$out/$f"; done
cp "$work/inset/icon.icns" "$out/icon.icns"
echo "make-icons: OK, $(find "$out" -type f | wc -l) files in $out"
