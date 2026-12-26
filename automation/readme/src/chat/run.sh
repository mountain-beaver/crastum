#!/usr/bin/env bash
# README_LANG=en README_SUITES=<folder with dist-app, dist-desktop, fixture_host> chat/run.sh
R=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd); S=${README_SUITES:?}
export CRASTUM_APP_DIST=$S/dist-app CRASTUM_DESKTOP_DIST=$S/dist-desktop CRASTUM_FIXTURE_HOST=$S/fixture_host
exec python -m pytest -p no:cacheprovider --rootdir "$R/src/chat" "$R/src/chat" --runs "$R/raw/chat-run-$$" -q
