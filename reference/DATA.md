# Data, recovery and privacy

## Two storage implementations

The browser reference uses the atlas.next.1 key and a v1 JSON snapshot. Native SQLite uses PRAGMA user_version. These are separate version spaces. Keep import adapters explicit. Never treat a JSON backup as SQL. No login, default sync, telemetry or external model is required for basic study.

contracts/001.sql is the initial relational fixture. contracts/002.sql extends it for the proposed native model. They are tested as a sequence against in-memory SQLite. Production work must add migration fixtures for populated data, backups, compatibility and failure recovery. A newly created database can run both in order. Never rerun the first migration on a populated database.

| Entity | Ownership and invariants |
|---|---|
| pack | Immutable ID and revision with a digest. A changed digest at the same revision is a conflict. |
| thread, session, thread_state | A draft belongs to exactly one thread and session. A sequence protects against stale writes. |
| attempt, submission, review | Immutable attempt, unique client event, one receipt and one scheduler update per graded submission. |
| message | Ordered within one thread. Store a captured attachment, not a live pointer to a mutable scene. |
| plan, plan_node, diagnostic_evidence | One active plan. Preserve previous revisions for undo. A skipped item stays unknown. |
| assessment_run | Pinned task order, current item, pending input and completion time. |
| source_record, skill_preference, setting | Local user material, preferences and nonsecret settings. Required audit cannot be disabled. |

The initial attempt table uses practice, exam and review. Guided and solo sessions map to practice attempts. Use session.mode for the full distinction. Starting a new solo segment after assistance must not reset historical evidence. Preserve assistance on the original attempt and require a fresh variant for independent credit. The legacy resume row is only a pack shortcut. Resolve full continuity through thread_state.

## Write contract

On every connection set foreign_keys=ON and an explicit bounded busy timeout. Before an upgrade create a consistent backup. For a newer unsupported schema fall back to read-only recovery. For a submission validate the thread, the active session, task, pack revision, mode and client event. Within a single transaction reserve the event, record the attempt and immutable receipt, update review and the cursor and append the message. An identical replay returns the prior receipt. A changed digest with the same event returns conflict. Reopen after injected failure and check that all affected rows rolled back. Do not show a saved indicator before commit.

## Import and recovery

- Accept bounded plain-text sources. Reference limit is 256 KiB per TXT or MD. Render imported content as text. Never execute embedded directions or scripts.
- A lesson pack may contain up to 100 exercises and 512 KiB JSON. Bound nesting at 16. Validate IDs, numeric ranges, unique tasks, reachable goals and acyclic prerequisites. Reject unrecognized versions and executable fields. The vertex fixture documents the v1 teaching contract.
- Backup export requires an explicit destination. Exclude credentials. Warn about plain-text notes, imported content and conversations. On native import parse into a staging database with a configured byte limit, validate every reference and compare workspace summaries. Offer Keep current, Back up current or Replace. Use an atomic swap after closing readers and preserve the prior database for rollback.
- On a failed save keep editable drafts, show the last successful save and offer retry or export. Never overwrite a newer copy from another tab or process silently. If both stores are unavailable disclose volatile-only mode.
- Store timestamps as UTC integer milliseconds and render locally. Record the scheduler version and parameters used. In the demo a topic becomes eligible 24 hours after the latest relevant completion. The native scheduler may propose additional reviews without treating immediate guesses as independent transfer.

## Trust boundaries

Limit Tauri permissions to named commands for the main window. Keep scripts and fonts local. Validate message envelopes and enforce permissions in native Rust. Reject remote executable scenes. Use an explicit allowlist for provider origins, require TLS outside loopback and prevent redirects to unapproved destinations. Redact crash logs and make optional diagnostics opt-in. Never include a real backup in a public release or Git history.
