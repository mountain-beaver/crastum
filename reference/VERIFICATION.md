# Atlas Next · verification notes

The HTML in this bundle is the standalone English prototype. Browser checks ran in fresh profiles on Linux using Playwright 1.62.0. No external model or account was used.

## Coverage

- The screen audit opens 18 views including plan, practice, solids, library, skill categories and settings. It repeats at 320 × 640, 360 × 800, 393 × 873, 640 × 360, 768 × 1024, 1280 × 720 and 1440 × 900. Each engine produces 126 view and size combinations. It records uncaught page errors, unexpected HTTP requests and horizontal overflow in selected containers.
- At 360 × 800 and 1440 × 900 the audit also runs axe-core 4.14.1 with the WCAG 2.0 and 2.1 A/AA tags. A separate Chromium pass tests seven additional states and checks that placement is only applied after preview, then can be undone after reloading.
- Learning tests exercise graph attachments, first-attempt scoring, plan preview and undo, delayed transfer, cone volume, and sample outputs in the twenty skill dialogs. A shifted test clock exercises the 24-hour boundary.
- Recovery tests exercise reloading a draft, note and unfinished exam, a simulated failed save, backup replacement and cancellation, malformed backup rejection and the scripted tutor failure scenarios.
- Content tests check five ordinary and five delayed problems per topic against expected numerical answers. This checks 70 examples, not the entire generator domain.

## Interpretation

The matrix consists of repeated views, not 378 independent learner journeys. Empty automated violation lists do not certify WCAG conformance. Firefox was tested at responsive viewport sizes with touch simulation but without a mobile browser profile. Playwright WebKit is not a physical iPhone or the exact runtime on every Linux distribution. There was no physical phone, screen reader, user pilot or 24-hour human retention study. The manual follow-up is in DEVICE-CHECK.md.

The app is intended for self-study. Assessment answers exist locally and the machine clock is trusted. A correct attempt is not an authenticated credential. The last saved browser copy is not a substitute for exporting a backup before moving the file.
