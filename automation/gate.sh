#!/usr/bin/env bash
# Stage gate. Usage: bash automation/gate.sh <stage>
# Runs inside the Nix dev shell (re-enters it automatically when started outside).
# Fails fast: the first failing step stops the gate with a non-zero exit code.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
STAGE=${1:-}

if [[ -z "$STAGE" ]]; then
  echo "usage: bash automation/gate.sh <stage>   (stages: mvp2)" >&2
  exit 2
fi
# Validate before any path is derived from the argument.
case "$STAGE" in
  mvp2) ;;
  *)
    echo "gate: unknown stage '$STAGE'" >&2
    exit 2
    ;;
esac

# Enter the project dev shell when needed. ATLAS_WASM_BINDGEN_CLI_VERSION is set only by it.
if [[ -z "${ATLAS_WASM_BINDGEN_CLI_VERSION:-}" ]]; then
  echo "gate: entering the Nix dev shell" >&2
  exec env -u LD_LIBRARY_PATH nix develop "$ROOT" -c bash "$ROOT/automation/gate.sh" "$@"
fi
unset LD_LIBRARY_PATH

OUT="$ROOT/out/$STAGE"
LOGS="$OUT/logs"
SUMMARY="$OUT/steps.tsv"
# Logs are overwritten per step; nothing in out/ is deleted by the gate.
mkdir -p "$OUT" "$LOGS"
printf 'step\texit\tseconds\tlog\n' >"$SUMMARY"
STEP_NO=0

# run_step <name> <command...>: logs to out/<stage>/logs/NN-name.log, records exit code and duration.
run_step() {
  local name=$1
  shift
  STEP_NO=$((STEP_NO + 1))
  local log
  log=$(printf '%s/%02d-%s.log' "$LOGS" "$STEP_NO" "$name")
  local start=$SECONDS rc=0
  printf '== [%02d] %s\n' "$STEP_NO" "$name"
  (cd "$ROOT" && "$@") >"$log" 2>&1 || rc=$?
  local dur=$((SECONDS - start))
  printf '%s\t%s\t%s\t%s\n' "$name" "$rc" "$dur" "${log#"$ROOT"/}" >>"$SUMMARY"
  if [[ $rc -ne 0 ]]; then
    printf '   FAIL (exit %s, %ss). Last lines of %s:\n' "$rc" "$dur" "${log#"$ROOT"/}"
    tail -n 40 "$log" | sed 's/^/   | /'
    printf 'GATE %s: FAIL at step %s\n' "$STAGE" "$name"
    exit 1
  fi
  printf '   ok (%ss)\n' "$dur"
}

source "$ROOT/automation/lib/gate_mvp2.sh"
gate_mvp2
