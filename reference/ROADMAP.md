# Implementation stages and acceptance

Write out/NN.md in English for each stage. The first line is PASS only after the stage checks have genuinely passed, otherwise BLOCKED. Include source revision or content digest, changed paths, commands, exit codes, test counts, artifacts, open limitations, reproduction and rollback. Record PASS after running the underlying checks, then validate the report and checks together with bash automation/gate.sh NN. Correct any failure or restore BLOCKED. Keep prior stages passing. Automation verifies a subset of the requirements below.

## 01 · Reproducible core

Create flake.nix, flake.lock, Cargo workspace and lockfile, atlas-core and tests. Parse the reference pack. Validate dependency order, duplicates, unknown versions and numeric bounds. Implement scenes, answer contracts, attempt identity, assistance and plan revisions. Compile core on host and wasm32-unknown-unknown. Test at least one real pack fixture, wrong-answer path and exam restrictions. Save executable development instructions and dependency choices.

## 02 · Interactive web application

Implement atlas-ui in ui/ and ui/Trunk.toml. The default Trunk release build produces ui/dist/index.html with offline demo behavior. Build the unit circle, table, a complete exercise, chat context, editable draft, navigation and per-thread state first. Then add all seven topics, collapsible subjects and study tools. Confirm that local resources load without a CDN. Never copy the reference script into the application bundle. Demonstrate a browser launch and independent UI test.

## 03 · Native host and durable work

Implement atlas-desktop in desktop/. Configure the separate native bridge build. Apply the migrations in order and verify backup recovery. Reopen after saving two threads, a private note, an interrupted exam and a draft. Test duplicate event delivery, conflicting backups, newer schema refusal and failed writes. Run a real Linux window using a disposable profile. Prove that changing a parameter updates the native store. Save evidence without personal data.

## 04 · Complete learning experience

Implement every screen in DESIGN.md, the four additional parabola exercises, typed assessment templates, plan preview and undo, placement preview, attempts and transfer review. Add the solids lab with keyboard and touch control, numerical tables and no idle drawing. Integrate the review scheduler behind a small adapter. Verify at least five variants per topic in standard and delayed modes. Use injected time. Capture actual implementation screenshots at out/desktop.png and out/mobile.png, plus error, recovery and narrow-screen states. Include out/design-review.md with discrepancies.

## 05 · Optional tutor and twenty skills

Implement a deterministic local tutor and two optional provider paths. Test live-capable adapters against a local fixture server. For each skill test valid input, invalid output, unavailable handler and an exam restriction. Verify consent scope, refusal, cancellation, timeout, malformed output, split Unicode chunks, mismatch, late response, no secret leakage and no destination changes. Report each skill's real availability. Write actual provider test output to out/provider-tests.txt. No external keys or billing.

## 06 · Quality and performance

Exercise the release build and the web demo under separate profiles. Port the behavioral assertions to the application's public UI. Run the tests and measurements in TESTING.md. Check formatting, lint, packaging boundaries, accessibility and licenses. Record out/e2e.txt and out/performance.md with the actual version, command, equipment and raw results. Identify test doubles and emulator-only evidence. Fix material defects and rerun their regression tests.

## 07 · Local candidate

Recheck all stages on the final source revision. Build a Linux executable or installable package and web-demo.zip into dist/. Produce a relative-path SHA256SUMS inside dist/ and verify it there. Launch the packaged artifact in a clean profile. Include source notices, local installation, a rollback procedure and HANDOFF.md. Prepare a public README, CONTRIBUTING, SECURITY, teaching-pack author guide and proposed CI matrix. Remove private logs, test user data and handoff-only prompts from the public export. A separate owner decision is needed for license, final naming, signing and publication. Run REVIEW.md. If the review finds a release blocker, repair and repeat before PASS.
