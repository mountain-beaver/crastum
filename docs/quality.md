# Quality and performance

How Crastum is measured beyond its tests. The scripts here are run by hand, not by the release gate; their records go to `out/`, which git ignores. The goals come from reference/TESTING.md.

## Measurements

`automation/lib/perf_06.py` writes one JSON file per measurement under `out/06/perf/` and `report` turns them into `out/performance.md` with PASS or FAIL against each engineering goal of TESTING.md.

| Measurement | How | Goal |
|---|---|---|
| Artifact sizes (MiB) | web bundle raw and gzip, core WASM gzip, release binary raw and tar.gz, `.deb` compressed and installed (`cargo tauri build --bundles deb`); system WebKitGTK and model weights listed separately | download under 25, core WASM at most 1.5 gzip |
| Launch | five fresh processes cold and five warm, exec to the host log line that shows the native lesson value (`window title ... 0.8192 ... native`: the lesson rendered its scene and the first command returned; in the web build the slider is in the page before this moment in all three engines) | median under 1 s |
| Idle PSS | sum of `Pss` in `/proc/<pid>/smaps_rollup` over the app and every descendant (WebKitWebProcess, WebKitNetworkProcess) after 60 s idle | under 150 MiB |
| Input to next frame | at least 100 slider changes; timed from the event to the task after the frame it caused (animation frame, then a message). Native: the debug host runs a probe in the real WebKitGTK (`ATLAS_SMOKE_STORE=perf`, compiled into debug builds only; the gate checks the release binary lacks it); the probe sets the slider value and dispatches synthetic `input` events, so it measures the page and the WebView, not the window system's key path. Web: real key events in Chromium, Firefox and WebKit | p95 under 50 ms |
| Idle redraws | native: successive screenshots of the display while idle; web: the scene draw counter (`data-draws`) and DOM mutations over 10 s | none |

Cold start without root: a fresh profile (empty store, no WebView cache) and the page cache of the binary, its shared libraries and the mapped WebKit files evicted with `posix_fadvise(DONTNEED)`. It is colder than a repeated run and warmer than a reboot; the report says so. Warm: the profile of a finished run.

The display is Xvfb with software rendering (`LIBGL_ALWAYS_SOFTWARE=1`, `WEBKIT_DISABLE_DMABUF_RENDERER=1`), the same as every native test. The report states the machine (OS, CPU, power, WebKitGTK version, build flags, git revision and source hash). It is not a ThinkPad T15 and not a GPU session.

### Memory floor

`desktop/examples/webview_baseline.rs` is the same Tauri host showing one static page. The gate measures it under the same display (`perf_06.py experiments`) and records the experiments in `out/performance.md`: the figure of the application is split into the system WebView and Atlas. A reversible experiment is measured against it and published with before and after numbers; a change is adopted only when it helps and does not change behaviour.

Owner decision of 2026-12-18 (D-72): the absolute goal of idle PSS under 150 MiB is not reachable on this stack, because the empty WebView of the same host already needs more. `out/performance.md` records the absolute number as "goal < 150 MiB missed: system WebKitGTK floor", and `perf-report` does not fail on it only while all three conditions hold: (1) Atlas's own share, the tree total minus the empty-window baseline, both measured in the same run (`experiments`) after the same 60 s idle, is at most 64.0 MiB; (2) the baseline was measured: WebKitWebProcess and WebKitNetworkProcess are in it and no value is missing; (3) the profile (per-process table) and the experiments are published. If any of the three fails the gate fails. The other goals (download, WASM, launch, p95, idle redraws) stay hard.

## Fault injection

The error lines with a Retry of the plan graph (U5), the calibration (U6) and the lab (U7) appear only when a call of the content port fails. `ui/src/lib/bridge/fault.ts` wraps the port in the **test build only** (`pnpm --dir ui exec vite build --mode e2e`): `?atlas_fault=planGraph:1,calibration,labReading,labPack:2` makes the next n calls of the named method fail with a retryable `internal` error (a name alone: every call; `window.__atlasFault.clear()` ends it). In every other build `__ATLAS_FAULT_HOOK__` is the literal `false`: the bundler drops the code and the gate fails when the release web bundle (`ui/dist`), the desktop bundle (`vite build --mode desktop`, checked before the host embeds it) or the release host binary contains `atlas_fault` or `__atlasFault`. `ui/tests/quality/test_faults.py` sees each line, runs axe on it, presses Retry and sees the screen recover, in three engines.

## Accessibility pass

`ui/tests/quality/test_a11y_full.py` (Chromium, Firefox, WebKit, release web bundle):

- keyboard walk of 13 routes forward and back: every stop has a name and a visible focus ring (on the control or its frame), every visible control in the Tab order is reached, the walk ends (no trap);
- modal layers (search, notes, plan sheet at 393 and 1440 wide, and a confirmation dialog): focus stays inside, Escape closes, focus returns to the very element that opened the layer (the node is marked before the layer opens and recognised after it closes);
- 200 % zoom: the layout of 200 % on 1280x720 (a 640x360 viewport at devicePixelRatio 2) and the text size at 200 %: no horizontal scroll, no control outside the viewport, no clipped text;
- reduced motion on every route: no endless animation, no transition over 80 ms (the longest fade the tokens leave), with a control run that sees the motion when it is allowed;
- semantic tables (lesson, lab, plan graph, knowledge map): caption, column and row headers, scoped headers, no layout table;
- landmarks, one level-one heading, the page language and title on every route; axe at 320 px and in the 200 % layout;
- a self-test plants a control without a ring or name, an overflowing box, clipped text and a layout table, a layer that lets Tab through, a focus that does not come back, an endless animation and a control the Tab walk skips, and checks the probes see each of them.

The zoom is emulated by layout, and the screen reader by the browser's accessibility tree; neither is a real zoom control or NVDA, Orca or VoiceOver (see Not covered).

## Boundaries

`quality_06.py boundaries`: the core depends on no other crate; the store and the tutor on the core only; `atlas-web` on the core and the pure tutor; the desktop host on all three and nothing on it. Trees: no Tauri, SQLite, network or keyring crate in the core, the store or the WASM tree. In the UI: only the desktop bridge imports `@tauri-apps`, only the web bridge loads the WASM bindings, the component kit and the design tokens do not import screens, the shell or adapters. The check first runs against planted violations to prove it can fail.

## Licences

`quality_06.py licenses`: every crate of `Cargo.lock` (`cargo metadata`) and every npm runtime package against an allowed set of permissive licences plus MPL-2.0 (file-level copyleft, the five crates are in docs/dependencies.md). An SPDX `OR` needs one allowed alternative, an `AND` all of them. A package without a licence field fails. The list is in `out/06/licenses.txt`. The project has no `cargo deny`; adding it changes the dev shell and is a later choice.

## Not covered

A physical device (reference/DEVICE-CHECK.md), a real Wayland session with a GPU, Windows and macOS, a real screen reader, the browser's own zoom control, a cold start after a reboot, a ThinkPad T15, battery operation, AppImage packaging (it downloads tooling), native input latency on the release binary (the probe is debug only), ESLint and Prettier (the project has neither), live model providers (never part of a gate).
