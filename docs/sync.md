# Sync (D-110)

Two or more computers of one learner share data through the learner's own S3-compatible bucket (Cloudflare R2 first).
Everything is encrypted before it leaves the computer. Rule above all others: **when in doubt, keep both; never delete.**
Status: specification, confirmed by the owner on 2026-12-22, implemented in `crates/sync`, `crates/store/src/sync` and `desktop/src/sync`.

## Bucket

| Object | Content |
|---|---|
| `crastum-sync.json` | Plain JSON: `format` `"crastum-sync"`, `version` 1, `vault_id` (random), `kdf` (`argon2id`, `m_kib`, `t`, `p`, `salt`), `check` (a sealed constant). Written once, with `If-None-Match: *`, then read back. |
| `ops/<device_id>/<ts_ms>-<seq>.bin.enc` | One batch of events of one device, at most 4 MiB. Both numbers are zero-padded (13 and 10 digits). Never changed, never deleted. |
| `snapshots/<rev>.bin.enc` | The whole merged state as a list of the same events, plus `{device: [seq, key]}` already contained in it. `rev` is zero-padded (10 digits), written with `If-None-Match: *`. |

- `seq` starts at 1 and has no gaps. `ts_ms` is `max(clock, last ts_ms + 1)`, so names sort in `seq` order even when the clock
  goes back. A reader lists after the last key it applied and expects `seq + 1`; progress is counted by `seq`, never by time.
- A plaintext batch is JSON `{v: 1, device, seq, events: [...]}`; `device` and `seq` must equal the object's name.
- A snapshot is only a faster start for a new device. It is written when everything is pulled and pushed and 500 batches
  were added since the last one. If it cannot be downloaded or read, the device reads all `ops`.

## Encryption

- Master key: Argon2id (v1.3, 64 MiB, t=3, p=4, 16-byte random salt) over the NFC form of the passphrase. A header asking for less than
  19 MiB or t<2, or more than 1 GiB, t>10 or p>16, is refused.
- Object: `"CRSY"`, format byte `1`, 32-byte random salt, ciphertext with tag. Key (32 bytes) and nonce (12 bytes) of each
  object are HKDF-SHA256(master, salt, `"crastum-sync/1 object"`): no key is used twice, so no nonce can repeat under a key.
- AAD: magic, format byte, `vault_id`, a zero byte, full object name. A renamed or foreign object does not open. `check` is the
  text `crastum-sync/1 check` sealed under the name `crastum-sync.json`. A changed salt, cost or `vault_id` reads as a wrong passphrase.
- A sealed batch is stored locally until its upload is confirmed; a retry sends the same bytes.
- `check` is opened before anything else is read or written. A wrong passphrase changes neither the bucket nor the database.
- The bucket's owner still sees device ids, times, sizes and counts, and can withhold objects. Not hidden in v0.1.
- Access key id, secret and derived master key: memory, or the OS keyring with `remember: true`, bound to endpoint, bucket and
  `vault_id`. The passphrase itself is never stored. SQLite holds endpoint, bucket, region, `vault_id`, the random name
  of the keyring entry and whether to remember; exports, logs and diagnostics hold none of these. An entry the keyring did not
  delete is tried again with the next connection or disconnect.
- **A lost passphrase cannot be recovered.** A device that still has its key keeps working and has all its data; a new bucket with a
  new passphrase can be filled from it. The old bucket stays unreadable to new devices.

## What is synced

Time order is a hybrid logical clock (HLC): `(ms, counter, device_id)`; it moves past every HLC received. Equal HLCs: greater JSON wins.

| Data | Key | Rule |
|---|---|---|
| Topic: `subject`, `kind`, `topic`, `created_utc` | thread id | Fixed at creation; the smallest HLC wins, `created_utc` is the minimum |
| Topic: `title`, `archived`, `pinned`, `chat_mode`, linked pack (`view.pack`) | thread id + field | Last HLC per field. A missing pack link is never sent as a removal |
| Topic: last activity | thread id | Maximum |
| Topic deleted | thread id | Tombstone with HLC. **A deletion takes only what the deleting device had.** Work it had not seen brings the topic back whole, written before the deletion or after it, whatever the clocks say ("Deleted topics" below). Activity after it by a device that knew it (a built-in topic opened again) is a fresh start: older messages and sessions stay deleted. Every activity names the tombstone below which its device shows nothing; the oldest one named after the newest deletion decides |
| Message | message id | Union. `complete` beats `interrupted`, then last HLC. Order: HLC of creation, then id; ordinals are renumbered 1, 2, 3... |
| Library note text | note id | All versions that no other version replaces. One: shown as it is. Several: all texts in one note, newest first, separated by a marked line. A version that would make the note longer than 64 KB waits until the others get shorter |
| Library note deleted | note id | A version without text. A concurrent edit survives it |
| Finished task session with attempts, evidence and its thread messages | digest of its attempt ids in order (without attempts: of the snapshot) | Union. The session id is a local name, see below |
| Review answer with evidence | `client_event` | Union |
| Review log (one line per finished task or review answer) | attempt id | Union; survives the deletion of its topic |
| Review memory (`review`) | skill | Not sent. Recomputed: baseline, then the log in order `(submitted_utc, attempt id)` through `Fsrs`; a miss is due a day later at most (D-113), see below |
| Review baseline (memory the log cannot explain, for example of topics deleted earlier) | skill | Greatest `(last_utc, attempt id)`; log lines not later than it are skipped. A card the device's own sessions and answers lead to is no baseline, or joining would cut off what the others have |
| Generated pack | pack id + rev | Immutable; its `generated_pack` record is last HLC |
| Topic: `place` `{subject, folder_id}` (the learner's choice) | thread id | Last HLC, as one value: a move and a take-out never mix |
| Topic: `label` `{subject, words}` (given once by a model) | thread id | Last HLC. Its title is written with the clock of the first title plus one step, so any rename by the learner wins |
| Folder: `created`, `name`, `subject`, `test_date`, `deleted` | folder id + field | Last HLC per field, `created` the minimum. A change after the deletion brings the folder back with its topics |
| Goal: `created`, `name`, `about`, `subject`, `folder`, `steps`, `deleted`; `known:<step>` and `thread:<step>` | goal id + field | Last HLC per field: two devices mark two steps without a conflict; the route itself is one value |
| Settings | name (`skills_off` is one value) | Last HLC. On first connection the bucket's value wins. `interface_language` stays on the device; while it is set, a `locale` from the bucket is passed over |

**Not synced:** open sessions, their attempts and hints; drafts, scenes, views; checks and exams with their evidence; plans;
`ui_state`; the earlier private note in `thread_state` (no screen writes it); providers, keys, consents, instructions, cost.

- **Two steps.** An event is merged into registers, where order and repetition do not matter; then the learner's tables are made
  equal to the registers (`merge.rs` and `settle.rs` in `crates/store/src/sync/`). Both happen in one transaction with the read position.
- **Waiting events.** Messages and sessions whose topic, session or pack is not here wait in `sync_trash`; packs and review answers in
  `sync_pending`. They are tried when what they need arrives and at every start. An unknown built-in revision waits for an app update;
  another body under a stored pack id waits with `pack_conflict`. Nothing is dropped.
- **Deleted topics** are kept in `sync_trash` on each device, so a topic can return whole without a download. Their encrypted
  events also stay in the bucket. What is not synced (open sessions, drafts, checks) goes with the topic on every device, as when it is
  deleted there. Without sync, deleting works as before. The questions of a check that the sync knows stay in the database, because
  the topic can return and needs them.
- **What a deletion had not seen.** Clocks cannot tell it: they differ between computers, and a message written a minute before the
  deletion may not have travelled yet. The deleting device can. When it reads a message or a finished session it never held, of a topic
  whose newest tombstone is its own, it counts the topic as used now (`act:` naming no tombstone), and the topic returns whole on every
  device, with everything it had. The same holds when it has opened the built-in topic again meanwhile and the work is older than that. Until that device has synced again the topic is hidden on the others, also where the message was
  written. A move to a new vault gives the device a new id, and it still knows its deletions (`deleted_as:<id>` in
  `sync_meta`). If that device never syncs again, or its data was replaced by a backup, the topic stays hidden and its content stays in `sync_trash` and in the
  bucket. Activity later than the tombstone brings the topic back without waiting for it. A new title or folder alone, set before the
  deletion, does not count as work.
- **Same ids by design.** Built-in topics, their notes and their sessions (`s-<topic>.<task>.<mode>`) have equal ids on every
  computer. Two devices that solve one task hold two different sessions under one id, and both must stay: a session whose id is
  taken here by other content is stored under `sv-` + 40 hex of its key. No existing row is renamed, because a screen may have it open.
  An attempt both sessions share (work continued twice from one backup) keeps its one row; both snapshots stay whole.
- **Copies of one database** write notes under one device id until one of them is renamed. Each note therefore remembers its newest
  version that is confirmed in the bucket; on a rename the later ones get clocks of the new device, and only the confirmed ones
  count as seen. Without this the text of the other copy would read as already replaced.
- **Notes open on screen.** `note_save` takes `base`, the text the screen started from. The new version replaces only the version
  with that text; anything that arrived meanwhile stays beside it. Without this an autosave would erase a remote edit.
  `note_delete` takes it too and returns the text that is left.
- **Misses from before D-113** keep the interval the older app gave them, on every device: a review answer carries its due date, and
  one later than a day after a miss was set by the older rule. When the answer arrives after its line, the card is computed again. A
  corrected pick of the older app is told by its line. Only a missed exam says nothing about its app. Its card keeps its date on
  the computer it was missed on until another line of the skill arrives; on other computers, and then there too, it is due a day
  after the miss. That is one shift at most, always earlier and never later, and no line is lost.
- **Streaming replies** are saved in parts: an `interrupted` message is sent only after 30 s without a change.
- **Folders and their topics (D-118).** A topic names its folder and never holds a copy of the folder's subject. A deleted folder keeps
  its register and its subject: its topics stay and are shown under that subject, also a topic another device moved in at the same
  time. A place that names a folder not known here reads as no folder until the folder arrives. A value that breaks a rule of
  `atlas_core::places` or `atlas_core::goals` is kept in its register and sent on, but not shown.
- **Values of a later build in these registers.** One this build cannot read shows as an empty field (a subject as `other`); a name or
  the steps, which cannot be empty, keep what the row held before, and a row that never had them is not shown. Such a register is
  written over only when the learner changes that very field: a rename, a pin or a mark on a step leaves the others as they came. A
  topic with an unreadable `label` counts as named, so the model is not asked. A topic opened afresh after its deletion still has no
  place anywhere.
- **Why folders, places and goals need no higher batch number.** An app that does not know them keeps their registers as they are,
  keeps syncing, and passes them on in its snapshots (`crates/store/tests/places_carry.rs`, first run on the code before them). Its own
  tables have no place to lose. After its update migration 011 leaves the mark `places_unsettled`; the first open makes the tables from
  the registers once and sends nothing. Stopping older apps with version 3 would have cost them their reviews and gained nothing.
  A backup is different: it refuses unknown fields, so one with folders, places, names or goals is version 6 (schema 11).
- **Tasks taken out of the review (D-135).** One register `task` / `mark` per skill (`pack/task`) with `{withdrawn, reason}`; the last writer
  wins, and a task put back keeps its mark with `withdrawn` false. The register stands alone: it may arrive before the pack, stays when the
  topic is deleted, and is never a foreign key. It raises no batch number: an app at schema 11 carries it on
  and shows the task until its update, after which `marks_unsettled` makes the table from the registers once. A reason
  of a later version keeps the task out and reads as no reason.

A batch or snapshot is written as version 1. It is version 2 only when something in it needs a newer app: a typed text answer
(`text`), a task with variants, a review answer to a variant, or an opened solution behind a card. It is version 3 only when a review answer in it is "I don't know" (`unknown`, D-135). An app that knows version 1 only stops at that batch with `newer_format`, keeps its position and reads on
after the update, so no card is lost. The same rule numbers a backup: version 7 with a mark on a task or an "I don't know", 6 with folders, places, names or goals, 5 with the content named here, else 4.

## Journal

Migration 8. SQLite triggers mark a changed row in the transaction that changes it, so no write can be forgotten. Before the
commit `Store::write` turns marks into HLC registers and `sync_outbox` rows. Repeated edits of one field collapse until sealed.
Applying a remote batch, its cursor and the renumbering are one transaction and create no outbox rows. The journal runs from the
first connection on, also after a disconnect.

`reconcile` (`sync_adopt`) puts every row without a register into the outbox, with the row's own time. It serves first connection and
restore. Until it ran, topics and notes that were here before are marked `local`: nothing received removes or overwrites them. If the
bucket says such a topic is deleted, it counts as active now and returns whole on every device.

## Cycle

1. Open `check`. First connection only: copy the database to `backups/before-sync-*` (also before the first pull from another vault); no copy, no sync.
2. Pull: newest readable snapshot (new device), then every device's `ops`, one transaction per object.
3. First connection only: `reconcile`.
4. Look for own objects this database does not know (a copied or rolled-back database file). Found: take a new `device_id` and
   read the old one as another device.
   The first connection to a vault also makes its own fresh start: another vault than the last one gets every row again under a new
   `device_id`, and a snapshot at once, because what still waits here from the earlier vault travels only in a snapshot.
5. Push: seal a batch, `PUT` with `If-None-Match: *`, confirm, repeat. "Exists" is not a confirmation: the object is read back, and
   only equal bytes confirm the batch. After each upload the own folder is listed once more: a batch of the same device id that this
   database did not write means two copies wrote at once, and the one that sees it sends everything again under a new id. A reader
   applies both objects of such a pair. A server without that header is asked first and written second; two devices that connect to
   it for the first time in the same moment can collide, R2 and S3 have no such gap.

Runs at start, on window focus (not within 15 s of the last run), every 5 minutes, 2.5 s after a write, and on `sync_now`; one at a
time. The store is not locked during network calls, and every store step first checks that the learner has not disconnected or
restored a backup meanwhile. A change that is activity only (a moved slider) or a reply still arriving waits for the next run, which
follows after 32 s when a message was left. Without a configured bucket no
request is made.

## Failures

| Code | When | Effect |
|---|---|---|
| `offline`, `server` | No connection, 5xx, 429 | Retry after 5 s, doubling to 15 min, with jitter |
| `needs_credentials` | Nothing in memory or keyring after a restart | Waits for the learner; the journal goes on |
| `access_denied`, `bucket_missing` | 403, 404 on the bucket (R2 answers 403 for a bucket outside the token's scope) | No automatic retry until `sync_now` or new settings |
| `clock_skew` | `RequestTimeTooSkewed` | Signs again with the server's time; reported if that fails too |
| `wrong_passphrase` | `check` does not open | Nothing read or written |
| `newer_format`, `corrupt_object`, `missing_object` | Unknown version; damaged, renamed or foreign object; gap in `seq` | That device's events stop there, others go on; the database is untouched; tried again each run |
| `other_vault` | The bucket's `vault_id` changed or its header is gone | Everything stops until the learner connects again |
| `too_large` | An object over the limit | As `corrupt_object` |
| `unexpected` | An answer that is not S3 | As `server` |
| `store` | The local write failed (full disk, busy) | The transaction rolls back; retry |

- **Disconnect** forgets credentials and stops the cycle. Local data, journal and bucket stay.
- **Restore, merge:** added rows go through `reconcile` as new activity.
- **Restore, replace:** sync pauses (`paused_restore`); absent rows are not deletions and create no tombstones. `sync_now` continues with a
  new `device_id` and reads the bucket from the start: the result is backup plus bucket, and topics from the backup count as
  active now, so an earlier tombstone does not remove them. Disconnect instead keeps the backup alone.
- **Slow lines:** an upload gets 120 s and one more second per 8 KiB; a download ends when nothing arrives for 60 s.
- **Known limits.** A task finished while a computer's clock is far ahead stays last in the review log, so its card is due late on
  every device until that date. An object under `ops/` whose name is not a batch is ignored; if it was the last batch of a device,
  its loss is noticed only with that device's next one. `sync_test` does not write, so a read-only token shows up as
  `access_denied` with the connection.
- **Deferred:** deleting old `ops` (needs proof that every device has read them), hiding sizes, changing the passphrase.

## Commands

| Command | `request` | Returns |
|---|---|---|
| `sync_config_get` | none | `{ configured, endpoint, bucket, region, remembered, keyring_available }` |
| `sync_test` | `{ endpoint, bucket, region, access_key_id, secret_access_key }` | `{ code, vault: "none"\|"present" }`, `code` null when the bucket can be used; writes nothing |
| `sync_config_save` | the same and `{ passphrase, create, remember }` | `SyncStatus`; `create: true` is needed for a bucket without a header |
| `sync_now` | none | `SyncStatus` |
| `sync_status` | none | `{ state, code, last_synced_utc, waiting_out, waiting_in, stopped: [{ device, code }] }` |
| `sync_disconnect` | none | `SyncStatus` |
| `sync_watch` | `onEvent` channel | null; the channel stays open for the notices below |

A refusal has the code `sync` and in `detail.reason` a code of the table above or one of: `no_vault` (and `create` was false),
`header_missing` (there are `ops` but no header: a new one would make them unreadable for good), `empty_passphrase`,
`short_passphrase` (a new vault asks for 10 characters), `invalid_endpoint`, `invalid_bucket`, `invalid_region`,
`invalid_credentials`, `keyring_failed` (sync is off, but the entry could not be deleted; disconnecting again retries).
Pasted values are trimmed, a bucket name at the end of the endpoint is dropped, an empty region is `auto`.

`state`: `off`, `idle`, `syncing`, `waiting` (retry), `attention` (needs the learner), `paused_restore` (with a
`code` when the learner has to enter the access before it can go on). The endpoint is `https`, or `http` on
loopback only, without user, query or fragment. The window may call commands only, so the host sends the page its notices through
the `sync_watch` channel: `{ event: "status", data: SyncStatus }` on every change, and after a run that changed something
`{ event: "applied", data: { threads, notes, reviews, settings, all } }` (ids, no text).
