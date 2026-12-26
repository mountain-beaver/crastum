# Atlas · complete development handoff

Study a concept, change a model, check a prediction and try a fresh problem later. This folder contains a working English browser prototype and the implementation brief for a Rust-first application.

**Run the prototype.** Open Atlas-Next.html. The single file is self-contained. See [PROTOTYPE.md](PROTOTYPE.md) for a five-minute tour. Before moving an existing copy, export any work you want to keep through Settings → Data.

**Build the application.** Begin with [START.md](START.md). Open Claude Code in this directory. The working directory must contain CLAUDE.md and MASTER.md. The first implementation task is the Rust core. No native binary or live provider adapter is included.

| Read | Purpose |
|---|---|
| [PRODUCT.md](PRODUCT.md) | Scope, learner journeys and success criteria |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Native and browser boundaries, source map and IPC |
| [DESIGN.md](DESIGN.md) | Screens, responsive behavior and scene math |
| [HARNESS.md](HARNESS.md) | Skill selection, evidence checks and model policy |
| [DATA.md](DATA.md) | Database, backups, migrations and consent |
| [ROADMAP.md](ROADMAP.md) | Seven implementation stages and acceptance evidence |
| [TESTING.md](TESTING.md) | Reproduction, native tests and performance targets |
| [REVIEW.md](REVIEW.md) | Fresh read-only release review |
| [STATUS.md](STATUS.md) | Actual starting state and next action |
| [VERIFICATION.md](VERIFICATION.md) | Scope of supplied browser test results |
| [DEVICE-CHECK.md](DEVICE-CHECK.md) | Physical checks still to perform |

The prototype/ directory contains split source, embedded icon paths, local fonts and their notices. The HTML reference can be reproduced without Node or network access using python3 prototype/build.py. The skills/ directory holds the registry, routing map and twenty individual cards. The contracts/ directory holds proposed SQLite migrations, a lesson pack and wire examples. The automation/ directory contains an optional runner and validation gates. Tests under tests/ and historical results under results/ cover the supplied reference only.

Keep this handoff private until a public export has been reviewed. Atlas is a working name. No product license has been selected. Preserve all third-party notices.
