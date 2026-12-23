#!/usr/bin/env bash
# Stage 05b live check (D-35: local Ollama only, free; never part of the gate). One
# "Teach me X" draft for "Pythagorean theorem" with the repair loop on qwen2.5:7b at
# 127.0.0.1:11434. No paid API, no CLI, no OpenCode. Writes out/05b-live.txt and, when
# the draft validated, out/05b-live-pack.json.
# Start the server first (and stop it afterwards):
#   env -u LD_LIBRARY_PATH OLLAMA_HOST=127.0.0.1:11434 nix develop -c ollama serve &
# Run from the repository root: env -u LD_LIBRARY_PATH nix develop -c bash automation/lib/live_05b.sh
set -euo pipefail
mkdir -p out
LIVE_DATE="$(date -u +%Y-%m-%dT%H:%MZ)" \
  cargo run -q --locked -p atlas-tutor --example draft_live -- out/05b-live.txt out/05b-live-pack.json
cat out/05b-live.txt
