# Security

## Reporting a problem

Please report a vulnerability privately, through GitHub private vulnerability reporting: [open a report](https://github.com/mountain-beaver/crastum/security/advisories/new). Do not put details in a public issue.

Say what you did, what happened, the version and the operating system. Do not include real API keys or your own learning data.

## Supported versions

| Version | Supported |
|---|---|
| 0.1.x, latest release | Yes |
| Anything older, or a build of an old commit | No |

## Security model

### Keys and secrets

- API keys stay in memory. They go to the operating system keyring only after you agree to that. Access to a sync bucket goes to the keyring only if you choose "Remember on this computer".
- Keys are never written to the database, to backups, to logs or to the diagnostics file.
- A key is sent to the provider it belongs to. A key you enter for a CLI is passed to that program only.
- The sync passphrase is never stored.

### Sync

- Everything is encrypted on your computer before upload: the master key is derived from your passphrase with Argon2id, and each object is sealed with ChaCha20-Poly1305 under its own derived key, bound to its name.
- The owner of the storage can still see device ids, times, sizes and counts, and can withhold objects.
- The format is described in [docs/sync.md](docs/sync.md).

### Programs that Crastum starts

- A CLI is started directly with a list of arguments, never through a shell. A custom CLI may not be a command shell.
- It gets a cleared environment with an allowlist, so API keys and tokens of the parent process are not passed on, and it runs in an empty private folder.
- On cancel or timeout the whole process tree is ended: a process group on Linux and macOS, a Job Object on Windows.
- Claude Code, Codex CLI and Gemini CLI are started with their tools turned off, and a tool call in the reply ends the request. This relies on the program honouring its flags; for Codex CLI and Gemini CLI it was not seen in a signed-in run.
- Codex CLI and Gemini CLI run in a temporary home: of your files it holds only their sign-in files (links; on Windows possibly copies).
- A CLI is not sandboxed: it runs with your account. Crastum cannot turn off the tools of a custom program.

### Untrusted content

- Model output, Markdown, diagrams and imported files are treated as untrusted data.
- Markdown is sanitized with an allowlist. Diagrams in SVG are parsed and rebuilt from an allowlist, without scripts, styles, links or external addresses.
- The app has a Content Security Policy that allows no remote scripts, styles or images.
- The interface can reach the computer only through a fixed list of typed commands: no general file access and no database queries.
- A model server address that is not on the built-in list, and is not on this computer, has to be confirmed in a system dialog.

## Out of scope

- A computer that is already compromised, or another program running under your account that reads the database, the memory or the keyring. The database is not encrypted on disk.
- What the model provider, the CLI you installed or the storage you chose do with the data you send them.
- Wrong or misleading answers of a model, unless they let content escape the protections above.
