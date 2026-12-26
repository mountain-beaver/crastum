# shellcheck shell=bash
# shellcheck disable=SC2034  # STEP_NO is read by run_step in automation/gate.sh.
# The release gate of MVP v2 (D-106), sourced by automation/gate.sh. It stands alone: no step
# of the older stages runs first.
#
#   reference bundle intact · Rust: format, clippy, tests · interface: types and unit tests ·
#   the core stays pure and test hooks stay out of the product ·
#   host commands agree in build.rs, generate_handler!, capabilities and docs · the release app
#   builds · the 5-minute delight test in three browser engines on the interface that ships.
#
# The interface is built once, first: the desktop crate, the release app and the browser suite
# all use that ui/dist-app.

# The suite on a new folder of runs: the host must start on empty data.
gate_mvp2_browser() {
  cargo build --locked -p atlas-desktop --example fixture_host || return 1
  local runs
  runs=$(mktemp -d "$OUT/runs.XXXXXX") || return 1
  echo "runs: ${runs#"$ROOT"/}"
  python -m pytest ui/tests/mvp2 -n 9 --dist load -q -p no:cacheprovider --tb=short --runs "$runs"
}

# What was checked. A pass on edited files says nothing about the commit, so they are listed.
gate_mvp2_state() {
  echo "commit $(git rev-parse HEAD)"
  local changed
  changed=$(git status --porcelain)
  if [[ -n "$changed" ]]; then
    printf 'not committed:\n%s\n' "$changed"
  else
    echo "working tree clean"
  fi
}

# The core reads no file, clock, network or random source: whoever calls it passes them in.
gate_mvp2_pure_core() {
  local found crates
  found=$(grep -rnE 'std::(fs|net|env|process|thread|time)\b|SystemTime|Instant::' crates/core/src |
    grep -vE '^[^:]+:[0-9]+:[[:space:]]*//')
  [[ -z "$found" ]] || { printf 'the core reaches outside:\n%s\n' "$found"; return 1; }
  crates=$(cargo tree --locked -p atlas-core -e normal --prefix none) || return 1
  if grep -E '^(rand|rand_core|getrandom|fastrand|uuid|chrono|time|js-sys|web-sys|wasm-bindgen|tokio|rayon) ' <<<"$crates"; then
    echo 'the core depends on a crate with a clock, randomness, JavaScript or threads'
    return 1
  fi
  cargo check --locked -q -p atlas-tutor --no-default-features --target wasm32-unknown-unknown
}

# The hook that breaks writes on purpose exists in debug builds only.
gate_mvp2_no_fault_hook() {
  cargo check --locked -q -p atlas-store --example fault_probe || return 1
  local log
  if log=$(cargo check --locked -q --release -p atlas-store --example fault_probe 2>&1); then
    echo 'the fault hook of the store builds in release'
    return 1
  fi
  grep -q inject_failure <<<"$log" || { printf 'release fails for another reason:\n%s\n' "$log"; return 1; }
}

# The same for the interface: the fault hook belongs to the test build of `quality`.
gate_mvp2_no_ui_hook() {
  [[ -f ui/dist-app/index.html ]] || { echo 'ui/dist-app is not built'; return 1; }
  ! grep -rl atlas_fault ui/dist-app
}

# Two independent lanes: they share no build folder (target/debug, target/app) and no output.
gate_mvp2_rust() {
  STEP_NO=10
  run_step fmt cargo fmt --all --check
  run_step clippy cargo clippy --workspace --all-targets --locked -- -D warnings
  run_step cargo-test cargo test --workspace --locked
  run_step pure-core gate_mvp2_pure_core
  run_step no-fault-hook gate_mvp2_no_fault_hook
}

gate_mvp2_ui() {
  STEP_NO=20
  run_step ui-check pnpm --dir ui run check
  run_step ui-test pnpm --dir ui run test
  run_step app env CRASTUM_INTERFACE_BUILT=1 ./crastum --check
  run_step no-ui-hook gate_mvp2_no_ui_hook
}

gate_mvp2() {
  run_step state gate_mvp2_state
  run_step versions bash automation/lib/versions.sh
  run_step reference bash reference/automation/check.sh
  run_step commands python automation/lib/commands_check.py

  # Before the lanes: the desktop crate embeds ui/dist-app, so clippy and the tests need it.
  run_step interface pnpm --dir ui run build:app

  local rust ui failed=0
  (gate_mvp2_rust) & rust=$!
  (gate_mvp2_ui) & ui=$!
  wait "$rust" || failed=1
  wait "$ui" || failed=1
  if ((failed)); then
    printf 'GATE mvp2: FAIL\n'
    exit 1
  fi

  # Alone on the computer: the browsers wait for real animations and replies.
  STEP_NO=30
  run_step browser gate_mvp2_browser
  sed 's/^/   /' "$LOGS/01-state.log"
  printf 'GATE mvp2: PASS (%s steps)\n' "$(($(wc -l <"$SUMMARY") - 1))"
}
