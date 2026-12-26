# CLI stream fixtures

These fixtures under `claude-synthetic/` are **synthetic** (hand-written JSONL streams covering normal replies and abandoned-block retry cases, not captured from a live model).

To record a scrubbed fixture manually with an installed `claude` CLI:

```
cargo run -p atlas-tutor --example live_cli -- --record path/to/dir
```

`claude-2.1.354/` is recorded output of the real program (2026-12-25, a clean profile, an invalid key,
a local server that closes the connection in the middle of a reply), cut down to the fields the parser
reads. The words in it come from that server, not from a model.

`real_no_model.jsonl` there is its answer to a model that does not exist (2026-12-26, a signed-in program; the
provider refused the request, so no model answered), cut down in the same way. A retired model gets the same words.
