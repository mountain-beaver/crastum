#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
mkdir -p out
exec 9>out/runner.lock
flock -n 9 || { echo "Already running"; exit 1; }
bash automation/check.sh
if [[ ${1:-} == --check ]]; then
 missing=0
 for c in claude cargo rustc trunk git sha256sum; do command -v "$c" || { echo "missing: $c"; missing=1; }; done
 exit "$missing"
fi
for c in claude cargo rustc trunk git sha256sum; do command -v "$c" >/dev/null || { echo "Missing $c. See START.md"; exit 1; }; done
start=${1:-01}; [[ $start =~ ^0[1-7]$ ]] || exit 2
for p in 01 02 03 04 05 06 07; do
 if [[ "$p" < "$start" ]]; then bash automation/gate.sh "$p"; continue; fi
 if [[ -f out/$p.ok ]] && bash automation/gate.sh "$p" >out/$p.recheck 2>&1; then echo "$p validated"; continue; fi
 echo "Starting $p"
 stamp=$(date -u +%Y%m%dT%H%M%S)
 log="out/$p-$stamp"
 if ! claude -p --permission-mode acceptEdits --max-turns 90 --allowedTools 'Bash(cargo *)' 'Bash(trunk *)' 'Bash(rustc *)' 'Bash(rustup target list *)' 'Bash(bash automation/check.sh)' 'Bash(python3 contracts/check.py)' 'Bash(bash automation/gate.sh *)' 'Bash(git status *)' 'Bash(git diff *)' 'Bash(sha256sum *)' -- "Read CLAUDE.md and MASTER.md. Implement only stage $p in ROADMAP.md. Examine the actual tree, STATUS.md and any out/$p.failure. Update STATUS.md and out/$p.md. Verify with bash automation/gate.sh $p. Stop after this stage." >"$log.log" 2>&1; then
 echo "Claude stopped. See $log.log"; exit 1
 fi
 if ! bash automation/gate.sh "$p" >"$log.gate" 2>&1; then
 cp "$log.gate" "out/$p.failure"; echo "Stopped at $p. See $log.gate and out/$p.md"; exit 1
 fi
 echo "$stamp" >"out/$p.ok"
done
echo 'Local candidate only. Read HANDOFF.md and out/07.md.'
