# Test plan

## Supplied reference

Run bash automation/check.sh without network or Rust. For the browser suite use the commands in PROTOTYPE.md. The tests are tied to the reference HTML and can call its own helpers. The existing results/ directory is historical evidence for that file only. Do not overwrite it with native results. Store new runs in out/. Tests should fail on unexpected outbound requests or uncaught errors. Physical-device checks remain in DEVICE-CHECK.md.

## Production matrix

| Risk | Required proof |
|---|---|
| Incorrect geometry | Exact anchor points, extreme parameters, zero and negative cases, independent table calculation |
| Changed test evidence | Answer correctly, ask later, confirm first-try count is immutable |
| Wrong context | Attach 55°, move to 56°, confirm the committed attachment remains 55° |
| Duplicate writes | Repeat identical event and then conflicting event. Expect one attempt and one conflict |
| Lost work | Interrupt a note and assessment, reopen, restore, cancel conflicting import, verify both copies |
| Incorrect routing | Follow three plans, accept and undo placement, finish the last node |
| Tutor access | Verify zero model calls during exam, solo, rejected consent and offline mode |
| Unsafe output | Unknown type, malformed JSON, unknown source, invalid dimension, negative radius and stale revision all fail safely |
| Accessibility | Keyboard-only flow, visible focus, modal trapping and restoration, screen reader, 200% zoom, reduced motion and semantic tables |
| Deployment | Clean Linux profile, restricted app-data path, no CDN, native bridge, restart, backup and rollback |

Test application behavior through real controls as well as unit tests. Execute at 320×640, 360×800, 393×873, 640×360, 768×1024, 1280×720 and 1440×900. Use Chromium, Firefox and WebKit for web builds when available. Run native WebKitGTK separately. A Chromium screenshot does not establish a native pass.

## Measurements

Capture OS, CPU, display, WebView version, power state, build flags and source hash. Report artifact sizes in MiB, compressed and installed, with system runtime and optional model weights listed separately. Measure five fresh-process launches to the first usable slider, distinguish cold and warm cache. On Linux collect proportional set size across the full process tree after 60 seconds of idle. Report p95 input-to-next-frame latency over at least 100 changes. Check idle redraw count and visible stutter under the intended load.

Initial engineering goals on a ThinkPad T15 class machine are a download under 25 MiB, core WASM under 1.5 MiB gzip, median launch under 1 s, idle PSS under 150 MiB and p95 input response under 50 ms. These are targets without native results. If exceeded, profile the dominant contributor, try a reversible optimization and publish before/after numbers. Never trade answer correctness or recovery for a smaller artifact.
