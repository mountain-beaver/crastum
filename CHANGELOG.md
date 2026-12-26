# Changelog

All notable changes to this project are written here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - unreleased

The first public version. The project was formerly called Atlas.

### Added

- Desktop app for Linux (deb, AppImage), macOS (universal dmg) and Windows (setup program, msi), and a web demo.
- Ask any question and get a streamed answer with Markdown, formulas, tables, code, graphs and diagrams.
- Models: Claude Code, Codex CLI, Gemini CLI, a custom program, Ollama, and API keys for Gemini AI Studio, Anthropic, OpenAI, OpenRouter and compatible servers.
- Thirty-one built-in lessons with live models: mathematics, physics, computing and artificial intelligence. A 3D solids lab and a scripted tutor that needs no model.
- Check understanding: short tasks built from the conversation, graded on the computer or, for written explanations, checked by the model and labelled so.
- Review with FSRS-6, notes, a study plan and a knowledge map.
- Search inside all conversations (Ctrl+K) and in the open topic (Ctrl+F).
- Folders for topics, with the date of a test, and a tutor that knows what you missed.
- Dark and light themes; interface in English, Russian, German, Spanish and Brazilian Portuguese.
- Backup to a file and restore.
- Optional end-to-end encrypted sync through your own S3-compatible bucket.
- A release check once per start, which can be switched off.
- A diagnostics file for bug reports.

### Known limitations

- The installers are not notarized or signed with a paid certificate, so macOS and Windows warn at the first start.
- The Windows and macOS builds have not been tried by hand.
- Twenty-two of the built-in lessons are in English and Russian only; the scripted tutor reads English only.
- Full replies from Codex CLI and Gemini CLI have not been verified.
- The system keyring option has been tested with a stand-in, not with a real keyring.
- The database and backup files are not encrypted on disk.
- Sync does not carry unfinished tasks, drafts, exams, checks or plans, and it cannot change the passphrase.
