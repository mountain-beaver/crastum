#!/usr/bin/env bash
# Measures the speed of this tree and fails when it got worse than automation/speed/baseline.json.
#
#   bash automation/speed.sh             ci: sizes, model request sizes, store allocations and SQL
#                                        steps, page layouts, paints and title writes (any load)
#   bash automation/speed.sh local       timings of the real window and the store (load below 6)
#   bash automation/speed.sh all --update    measure both and write the new baseline
#
# Exit: 0 fine, 1 worse, 75 too busy to time, 2 broken. Options: automation/speed/check.py.
# Work files go to target/speed (SPEED_WORK). The ci profile needs Python Playwright with
# Chromium; local also needs Xvfb, dbus-run-session, a C compiler and Linux.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
if [[ -z ${IN_NIX_SHELL:-} ]] && command -v nix >/dev/null; then
  exec nix develop "$here/.." -c bash "$here/speed.sh" "$@"
fi
exec python3 "$here/speed/check.py" "$@"
