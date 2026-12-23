# Atlas Next · English learning workspace

Open Atlas-Next.html in a browser with JavaScript enabled. The single HTML file includes the fonts, icons, lesson content and interactions. No installation, account, model key or network request is needed for the demo. This is a browser prototype. The separate Rust application and live model adapters are outside this build.

## Five ways to try the changes

1. **Keep a draft.** Type a note, start an exam and enter a number. Reload the page in the same browser and at the same path. Try Settings → Data → Simulate failed save. Retry, or download a backup. Import asks whether to keep the current workspace or replace it.
2. **Change direction.** My plan → Edit plan → Preview plan shows four weeks and their time budget. Apply the plan, then use Undo last plan change. The demo chooses among three curated paths.
3. **Check retention.** Solve a lesson, open Practice and look for Delayed transfer. After 24 hours, a new context tests the same idea without answer choices. A fresh completion for that topic restarts the delay. One correct answer is not proof of mastery.
4. **Inspect a tutor request.** Attach a graph and change the angle. Press Send to review the captured input. Choose Normal, Timeout or Contradiction. Try Decline or Cancel. These are local simulations. Contradiction detection tests a snapshot mismatch only, not the general truth of an AI answer.
5. **Read the graph without sight.** Open Data table from the plot or solid controls. Try keyboard access and compare the selected row to the output. Skills shows sample results and the checks for each skill. These are instruction templates and saved preferences, not active model integrations.

## Your data

The prototype uses local browser storage when available. Moving or renaming a file, private browsing and clearing the browser can lose access to prior data. Browser storage and JSON exports are plain text and may include imported material. Keep sensitive data out of the demo. A backup can be reopened through Settings → Data → Import JSON. Review the conflict options before replacing your workspace.

## Tests

Use Python with Playwright, its browser builds and their host dependencies. Install axe-core 4.14.1 in the package root for the accessibility script. Run from this directory. The test scripts use fresh profiles. Set ENGINE to chromium, firefox or webkit. CHROME optionally selects a local Chromium executable.

    python -m pip install playwright
    python -m playwright install chromium firefox webkit
    npm install --no-save axe-core@4.14.1
    python tests/screen_audit.py
    python tests/learning.py
    python tests/recovery.py
    python tests/content.py
    python tests/dialogs.py

See results/ for the collected outputs and DEVICE-CHECK.md for remaining physical checks. The simulated review advances a disposable browser clock. It does not measure learning over a real day.
