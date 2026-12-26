# Contributing

Bug reports and small, focused pull requests are welcome. For a larger change, open an issue first so that we can agree on the shape of it.

Security problems go to [SECURITY.md](SECURITY.md), not to the issue tracker.

## Set up

Follow "Build from source" in the [README](README.md), with or without Nix. More on the layout and the dev shell: [docs/development.md](docs/development.md).

## Checks before a pull request

With Nix, one command runs the checks of a release: Rust, the interface, the build of the app and the learner's path in three browsers (`ui/tests/mvp2`):

```sh
bash automation/gate.sh mvp2
```

The other browser suites (`ui/tests/e2e`, `core`, `quality`, `learning`, `tutor`) are run by hand when a change touches their screens; the head of each `conftest.py` has the commands.

Without Nix, run at least what CI runs, from the repository root (the interface checks need `wasm-bindgen-cli` 0.2.130, see the README):

```sh
pnpm --dir ui install --frozen-lockfile
pnpm --dir ui run check
pnpm --dir ui run test
pnpm --dir ui run build:app
bash reference/automation/check.sh
python3 automation/lib/commands_check.py
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Build the interface before the Cargo commands: the desktop crate embeds `ui/dist-app`.

Do not weaken or disable a test to make it pass. Do not edit files under `reference/`.

## Style

- Code, comments, tests and commit messages are in English.
- Colours, spacing and motion come from the tokens in `ui/src/lib/design/`. Tests reject literal colours and hard-coded interface text.
- Every interface string exists in English and in Russian (`ui/src/lib/i18n/en/` and `ui/src/lib/i18n/ru/`).
- Model output and imported files are untrusted: sanitize them, never `eval`, never put unsanitized HTML into the page.
- Keys and tokens never go into the database, logs, error messages or tests.
- A new host command is declared in `desktop/build.rs`, in `generate_handler!`, in `desktop/capabilities/main.json` and described in `docs/`.

Comments sometimes cite ids such as `D-108`. They refer to an internal decision log that is not part of this repository; the code and `docs/` are what counts.

## Licence of contributions

Crastum is licensed under MIT OR Apache-2.0, at the user's option. Unless you state otherwise, a contribution you submit for inclusion is licensed the same way, without additional terms.
