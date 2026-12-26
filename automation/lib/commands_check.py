"""The commands of the desktop host agree in the four places that name them.

- desktop/build.rs: what the app manifest declares;
- desktop/src/lib.rs, `generate_handler!`: what the host answers, from every module
  (`commands::`, `tutor::...`, `sync::...`);
- desktop/capabilities/main.json: what the window may call, and nothing else;
- docs/*.md: every command is described as `name`.

    python automation/lib/commands_check.py [<repository root>]
"""

from __future__ import annotations

import json
import re
import sys
from collections import Counter
from pathlib import Path


def inner(text: str, pattern: str, where: str) -> str:
    m = re.search(pattern, text, re.S)
    if not m:
        sys.exit(f"{where}: the list of commands was not found")
    return re.sub(r"//[^\n]*", "", m.group(1))


def main() -> None:
    root = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    declared = re.findall(r'"([a-z0-9_]+)"', inner(
        (root / "desktop/build.rs").read_text(), r"\.commands\(&\[(.*?)\]\)", "desktop/build.rs"))
    entries = [e.strip() for e in inner(
        (root / "desktop/src/lib.rs").read_text(), r"generate_handler!\[(.*?)\]", "desktop/src/lib.rs").split(",")]
    handled = [e.rsplit("::", 1)[-1] for e in entries if e]
    capability = json.loads((root / "desktop/capabilities/main.json").read_text())
    # The title bar the page draws (D-126); every other permission is a command of the host.
    frame = {f"core:window:allow-{p}" for p in (
        "start-dragging", "toggle-maximize", "is-maximized", "minimize", "close")}
    granted = [p for p in capability["permissions"] if p not in frame]
    docs = "\n".join(p.read_text() for p in sorted((root / "docs").glob("*.md")))

    problems = []
    for where, names in (("build.rs", declared), ("generate_handler!", handled), ("main.json", granted)):
        twice = [n for n, count in Counter(names).items() if count > 1]
        if twice:
            problems.append(f"{where} names twice: {twice}")
    want = set(declared)
    if want != set(handled):
        problems.append(f"build.rs only: {sorted(want - set(handled))}; generate_handler! only: {sorted(set(handled) - want)}")
    allowed = {"allow-" + c.replace("_", "-") for c in want}
    if allowed != set(granted):
        problems.append(f"not granted: {sorted(allowed - set(granted))}; granted beyond build.rs: {sorted(set(granted) - allowed)}")
    if capability["windows"] != ["main"]:
        problems.append(f"the capability is for {capability['windows']}, not the main window")
    undocumented = [c for c in declared if not re.search(rf"`{c}\b", docs)]
    if undocumented:
        problems.append(f"not in docs/*.md: {undocumented}")
    if problems:
        sys.exit("\n".join(problems))
    modules = sorted({e.rsplit("::", 1)[0] for e in entries if "::" in e})
    print(f"{len(declared)} commands agree in build.rs, generate_handler!, main.json and docs ({', '.join(modules)})")


if __name__ == "__main__":
    main()
