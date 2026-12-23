# Implementation assignment · Atlas

You own delivery of an English, open-source-ready learning workspace for independent study. Work from the supplied local baseline to a verified local release candidate. Preserve the learner’s ability to reason independently and control model access.

## Operating procedure

1. Read CLAUDE.md and its referenced documents. Run bash automation/check.sh. Inspect the current workspace, local tool versions, skill manifest, migrations and historical evidence. Do not assume a fresh checkout. Keep the reference HTML and tests as the comparison baseline.
2. Open the prototype at desktop and phone sizes. Exercise every route, the delayed review, a snapshot attachment, the 3D table, a conflicting backup and plan undo. Record implementation risks. Move directly to the first unmet stage.
3. If invoked with a single stage ID, complete only that stage. Otherwise work through stages 01–07 in order until done or blocked. Never start the external runner from inside Claude. It is reserved for the operator. Make ordinary engineering choices independently and explain material departures.
4. Work in a local Nix shell. Select compatible stable package versions by resolving and building them. Pin the toolchain and lockfiles. Build the smallest working path before adding optional libraries. Consult current official documentation where APIs are uncertain. Preserve the source and license record for new dependencies.
5. For each stage write tests around failure and recovery, implement the behavior, run the stage-specific commands, inspect the result and repair failures. Write out/NN.md with the evidence required in ROADMAP.md. Run bash automation/gate.sh NN. A failed gate means the stage remains blocked until corrected. Never alter the gate to obtain a pass.
6. Treat context limits as a checkpoint. Preserve state before a long test or transition. If a browser, tool or target is unavailable, test what can be tested locally and report the gap. Separate platform coverage from target intent. Never replace a live-model test with a mock and claim a real connection.
7. Finish with a fresh review using REVIEW.md and a concise handoff. Include exact local launch commands, release paths, checksum, reproduction of important tests, remaining gaps, rollback and the next decision for the owner. Never publish automatically.

## Priority order

Data integrity and correct assessment come first. Then complete one usable lesson, local persistence, full navigation, offline learning, optional models, performance, accessibility and release packaging. Retain the approved interaction model unless a reproducible problem justifies a small, documented fix. The only approved final target in this assignment is a local candidate.
