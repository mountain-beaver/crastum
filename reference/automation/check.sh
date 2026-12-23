#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
unset PYTHONOPTIMIZE
python3 prototype/build.py --check
python3 contracts/check.py
python3 skills/check.py
for doc in README START MASTER CLAUDE ARCHITECTURE PRODUCT DESIGN HARNESS DATA TESTING ROADMAP REVIEW STATUS; do test -s "$doc.md"; done
for file in automation/*.sh; do bash -n "$file"; done
echo 'PASS · reference bundle only'
