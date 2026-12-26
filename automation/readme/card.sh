#!/usr/bin/env bash
# Draws the card for shared links, docs/media/social-preview.png, from the real program. The pictures
# of the README itself are made by src/shoot.py (docs/development.md).
#
#   nix develop -c pnpm --dir ui run build:app
#   nix develop -c cargo build -p atlas-desktop --example fixture_host
#   bash automation/readme/card.sh <new folder>
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
WORK=${1:?usage: bash automation/readme/card.sh <new folder>}
[[ ! -e "$WORK" ]] || { echo "readme: $WORK exists already, name a new folder" >&2; exit 2; }
mkdir -p "$WORK/dark"
WORK=$(cd "$WORK" && pwd)
cd "$ROOT"
cp "$HERE/social.html" ui/src/assets/fonts/inter-latin.woff2 "$WORK/"

nix develop -c bash -euo pipefail -c '
  HERO_THEME=dark python -m pytest "$1/record.py" -k wheel -p no:cacheprovider -q --tb=short --runs "$2/film"
  mv "$2"/film/test_* "$2/dark/"
  python "$1/render.py" "$2"
' _ "$HERE" "$WORK"
cp "$WORK/social-preview.png" docs/media/
