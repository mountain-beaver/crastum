#!/usr/bin/env bash
# Builds the pictures of README.md into docs/media/ from the real program. About two minutes.
#
#   nix develop -c pnpm --dir ui run build:app
#   nix develop -c cargo build -p atlas-desktop --example fixture_host
#   bash automation/readme/build.sh <new folder>
#
# record.py films the program on the fixture host, hero.html is the edit of the clip, art.py
# draws the title, the buttons and the study, social.html is the card for shared links. Needs Nix.
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
WORK=${1:?usage: bash automation/readme/build.sh <new folder>}
[[ ! -e "$WORK" ]] || { echo "readme: $WORK exists already, name a new folder" >&2; exit 2; }
mkdir -p "$WORK/film"
WORK=$(cd "$WORK" && pwd)
MEDIA="$ROOT/docs/media"
cd "$ROOT"

cp "$HERE"/{hero,social}.html ui/src/assets/fonts/inter-latin.woff2 "$WORK/"

nix develop -c bash -euo pipefail -c '
  here=$1 work=$2; pids=()
  for t in dark light; do for k in wheel cards topics proof; do
    HERO_THEME=$t python -m pytest "$here/record.py" -k "$k" -p no:cacheprovider -q --tb=short --runs "$work/$t-$k" & pids+=($!)
  done; done
  for p in "${pids[@]}"; do wait "$p"; done
  for t in dark light; do mkdir "$work/$t"; mv "$work/$t"-*/test_* "$work/$t/"; done
  pids=()
  for t in dark light; do for i in 0 1 2; do python "$here/render.py" "$work" "$t" "$i" 3 & pids+=($!); done; done
  for p in "${pids[@]}"; do wait "$p"; done
  python "$here/render.py" "$work" social
' _ "$HERE" "$WORK"

# The binaries come from the pinned nixpkgs of the flake, outside the library path of the dev shell.
unset LD_LIBRARY_PATH
cp "$WORK/social-preview.png" "$MEDIA/"
rev=$(nix eval --raw --impure --expr "(builtins.fromJSON (builtins.readFile $ROOT/flake.lock)).nodes.nixpkgs.locked.rev")
tools=$(nix build --no-link --print-out-paths --impure --expr "
  let pkgs = import (builtins.getFlake \"github:NixOS/nixpkgs/$rev\") {}; in pkgs.symlinkJoin { name = \"readme-tools\"; paths = [
    pkgs.imagemagick pkgs.libwebp (pkgs.python3.withPackages (p: [ p.fonttools p.brotli ])) pkgs.noto-fonts-cjk-sans ]; }")
export PATH="$tools/bin:$PATH"
CJK_FONT=$(find -L "$tools/share/fonts" -name 'NotoSansCJK-VF*' | head -1) python3 "$HERE/art.py" "$MEDIA"

webp() { cwebp -quiet -q 86 -o "$MEDIA/$1" -- - ; }
# rounded <picture> <crop> <width> <height> <result>: a crop with round corners and a thin edge.
rounded() {
  local w=$3 h=$4
  magick "$1" -crop "$2" +repage -resize "${w}x$h!" \
    \( +clone -alpha extract -fill black -colorize 100 -fill white -draw "roundrectangle 0,0 $((w - 1)),$((h - 1)) 26,26" \) \
    -alpha off -compose CopyOpacity -composite -compose over \
    -fill none -stroke '#80889966' -strokewidth 3 -draw "roundrectangle 1,1 $((w - 2)),$((h - 2)) 25,25" "$5"
}
for t in dark light; do
  img2webp -loop 0 -lossy -q 66 -m 4 -d 40 "$WORK/film/$t"/*.png -o "$MEDIA/hero-$t.webp" &
  rounded "$WORK/$t/test_topics/topic-solids.png" 1356x1002+42+612 800 591 "$WORK/solids-$t.png"
  rounded "$WORK/$t/test_topics/topic-harmonic.png" 1356x1002+42+888 800 591 "$WORK/harmonic-$t.png"
  magick "$WORK/solids-$t.png" \( -size 24x1 xc:none \) "$WORK/harmonic-$t.png" -background none +append png:- | webp "models-$t.webp"
  magick "$WORK/solids-$t.png" \( -size 1x24 xc:none \) "$WORK/harmonic-$t.png" -background none -append png:- | webp "models-phone-$t.webp"
done
rounded "$WORK/dark/test_proof/circle.png" 1836x960+0+0 1480 774 "$WORK/answer.png"
rounded "$WORK/dark/test_wheel/wheel-000.png" 690x700+4+190 552 560 "$WORK/wheel.png"
webp answer.webp < "$WORK/answer.png"
webp wheel.webp < "$WORK/wheel.png"
wait
ls -l "$MEDIA"
