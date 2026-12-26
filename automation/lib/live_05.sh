#!/usr/bin/env bash
# Stage 05 live provider checks (owner decision, D-33..D-35). Not part of the gate:
# it may spend money (Anthropic API, only with ANTHROPIC_API_KEY set; cheapest model,
# one request of at most 400 output tokens, far below the USD 1.50 cap) and needs
# sign-ins. One tiny hint request per available adapter; CLIs only if installed;
# Ollama only if `ollama serve` answers on 127.0.0.1:11434 with qwen2.5:7b pulled.
# Writes the redacted record to out/provider-tests.txt. Keys are never printed.
# Run from the repository root: env -u LD_LIBRARY_PATH nix develop -c bash automation/lib/live_05.sh
set -euo pipefail
mkdir -p out
LIVE_DATE="$(date -u +%Y-%m-%dT%H:%MZ)" \
  cargo run -q -p atlas-tutor --example live -- out/provider-tests.txt
