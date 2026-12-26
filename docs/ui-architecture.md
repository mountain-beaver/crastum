# UI architecture

How the Svelte UI is organised and how to build a screen on top of the D2 foundation. Read this before touching `ui/`.

## Folders

Everything marked *shared* serves several screens: change it only when a screen cannot be built otherwise, and keep the change small.

| Path | Part of | Content |
|---|---|---|
| `ui/src/screens/lesson/` | lesson screen | `LessonScreen.svelte` and any files it splits into |
| `ui/src/screens/plan/` | plan screen | `PlanScreen.svelte` (map and route) |
| `ui/src/screens/practice/` | practice screen | `PracticeScreen.svelte` |
| `ui/src/screens/lab/` | lab screen | `LabScreen.svelte` (Solids, Graphs) |
| `ui/src/screens/library/` | library screen | `LibraryScreen.svelte` (Sources, Notes, Imported) |
| `ui/src/screens/skills/` | skills screen | `SkillsScreen.svelte` (five groups) |
| `ui/src/screens/settings/` | settings screen | `SettingsScreen.svelte` and its sections |
| `ui/src/lib/i18n/en/<area>.ts` | its screen | strings of that area, keys prefixed `<area>.` |
| `ui/src/lib/demo/<area>.ts` | its screen | demo fixtures: `topics.ts` lesson, `plan.ts` plan, `practice.ts` practice, `library.ts` library, `skills.ts` + `skills.json` skills |
| `ui/tests/e2e/test_<area>.py` | its screen | browser tests of that screen (new file per area) |
| `ui/src/lib/design/tokens.css` | shared | every colour and every design token |
| `ui/src/lib/ui/`, `ui/src/lib/icons/` | shared | primitives and icons |
| `ui/src/shell/`, `ui/src/lib/router/` | shared | sidebar, header, drawer, shortcuts, router |
| `ui/src/lib/i18n/en/common.ts`, `shell.ts` | shared | shared strings |
| `ui/src/lint/`, `ui/tests/e2e/{support,conftest,test_shell,test_a11y,test_kit,test_theme_motion}.py` | shared | the rules every screen follows. Never weaken. |
| `automation/gate.sh`, `automation/lib/` | shared | gate scripts |

A screen file renders the whole area including its tabs. Split big screens into files in the same folder (`screens/lab/SolidScene.ts`, …).

## Rules the gate enforces

`pnpm --dir ui run test` (`src/lint`) fails when any of these break. They apply to every file under `ui/src`.

1. **No literal colours** outside `lib/design/tokens.css`: no `#hex`, `rgb()`, `hsl()`, `oklch()`, `color-mix()` or named colours in `.svelte` or `.css`, including SVG `fill`/`stroke` attributes (`src/lint/colours.test.ts`). Use `var(--token)`. Canvas code reads tokens at draw time: `getComputedStyle(document.documentElement).getPropertyValue('--plot')`, and redraws when `theme.scheme` (from `lib/theme/theme.svelte.ts`) changes.
2. **No hard-coded UI text** in `.svelte` files: text nodes and the attributes `aria-label`, `title`, `placeholder`, `alt`, `label`, `text`, `caption`, `heading`, `description`, `message`, `tooltip`, `hint`, `fact`, `subtitle`, `action`, `confirm`, `cancel` must not contain words (`src/lint/strings.test.ts`). Numbers and single symbols (`°`, `·`, `θ`, `−`, `x`) are fine. Content data (topic titles, skills) comes from `content` and is fine.
3. **Motion through tokens only**: `transition`/`animation` values use `var(--dur-*)`, `var(--fade-*)` and `var(--ease-*)`, never literal times or easings (zero is allowed); only `opacity`, `transform`, colours, `box-shadow` and `visibility` animate; never `transition: all`; no `backdrop-filter` (`src/lint/motion.test.ts`, browser check `test_motion_tokens_and_reduced_motion`).
4. **Hover only behind `@media (hover: hover)`** (`src/lint/hover.test.ts`).
5. **Contrast**: new colour tokens must pass `src/lint/contrast.test.ts` in both themes (text 4.5:1, control boundaries and focus 3:1). Add new pairs there when you add tokens.
6. **Catalog shape**: keys carry the area prefix, no collisions, no empty messages, typographic apostrophe `’` and minus `−` (`src/lint/catalog.test.ts`).
7. **Browser suite** (`ui/tests/e2e`): every route at 7 viewports × Chromium, Firefox, WebKit with no page errors, no console errors (CSP violations included), no requests leaving the local origin, no horizontal overflow, one `h1`, header 48 px (40 px when the viewport is at most 480 px tall), exactly one visible sidebar toggle; axe-core WCAG 2.1 A/AA with zero violations at 360 and 1440 px in dark and light; 44 px hit areas and no visible `<kbd>` on touch screens.

The strict CSP (`style-src 'self'`, no inline script) means: no `style="…"` attributes in markup. Set dynamic values with `style:prop={value}` or `el.style.setProperty(…)` (both go through CSSOM and are allowed).

## Tokens

All in `ui/src/lib/design/tokens.css`. The most used:

| Group | Tokens |
|---|---|
| Grounds | `--bg` (content), `--bg-sidebar`, `--surface` (cards), `--surface-raised` (dialogs, sheets, toasts), `--surface-sunken` (plot stage), `--hover`, `--selected`, `--pressed` |
| Lines | `--line` (separators, decorative), `--line-strong`, `--control-border` (3:1, any control outline), `--control-border-strong` (hover) |
| Text | `--text`, `--text-strong`, `--text-muted` (meta, still 4.5:1), `--fg-nav` (navigation), `--accent-text` |
| Accent and states | `--accent`, `--accent-soft`, `--focus-ring`, `--primary` / `--on-primary`, `--success`, `--danger`, `--warning`, `--tag-*-bg` / `--tag-*-text` |
| Scenes | `--plot` (#7C9CFF dark), `--projection` (#4CC9B0 dark), `--flare` / `--flare-soft` and `--aqua` (sine visuals), `--progress-track` |
| Type | `--text-tiny` 11, `--text-meta` 12, `--text-nav` 13, `--text-small` 14, `--text-body` 15, `--text-reading` 15.5 (long tutor and question text), `--text-h2` 18, `--text-heading` 29; `--font-sans` (bundled Inter), `--font-mono` (bundled JetBrains Mono, readouts and code blocks); `--weight-medium`, `--weight-semibold`; `--tracking-*` |
| Space and shape | `--space-1` … `--space-12` (4 px grid), `--radius-xs` … `--radius-xl`, `--radius-pill`, `--shadow-1` (popovers, toasts), `--shadow-2` (dialogs, drawer) |
| Layout | `--header-h`, `--sidebar-w`, `--content-max` 740, `--start-max` 680, `--page-max` 910, `--page-gutter`, `--hit` (32, 44 on coarse pointers), `--control-h`, `--icon` |
| Layers | `--z-header`, `--z-sidebar`, `--z-veil`, `--z-drawer`, `--z-toast`, `--z-tooltip`. Dialogs and sheets use the browser top layer. |
| Motion | `--dur-fast` 120, `--dur-base` 180, `--dur-slow` 250, `--dur-spring` 260 and their `-exit` forms (60 %); `--fade-*` for opacity (stay 50–80 ms under reduced motion while `--dur-*` become 0); `--ease-out`, `--ease-move`, `--ease-spring` (drawer, sidebar, lab expand) |

Breakpoints are plain numbers in media queries: `max-width: 959px` drawer (`shell/layout.svelte.ts`), `max-width: 799px` bottom sheets and stacked lab controls, `max-width: 649px` small margins, `max-height: 480px` landscape phone.

Example:

```svelte
<style>
  .card {
    padding: var(--space-4) var(--space-5);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    transition: background-color var(--dur-fast) var(--ease-out);
  }

  @media (hover: hover) {
    .card:hover {
      background: var(--hover);
    }
  }
</style>
```

Need a colour that does not exist? Add it to all three theme blocks in `tokens.css` (dark, light and the identical auto block), then add a contrast pair to `src/lint/contrast.test.ts`.

## Strings

1. Add the key to your area file, for example `ui/src/lib/i18n/en/plan.ts`: `'plan.today.start': 'Start lesson',`. Placeholders use `{name}`: `'plan.subtitle': '{goal} · {days} days a week'`.
2. Use it: `import { t } from '../../lib/i18n'` then `{t('plan.today.start')}` or `t('plan.subtitle', { goal, days })`. TypeScript rejects unknown keys and missing or extra parameters.

The languages are one list, `ui/src/lib/i18n/languages.ts` (code, name, date and number tag, plural forms). A new one is a line there, a directory with the same files as `en/`, `lib/lessons/ready.<language>.ts`, and the code in the core (`Locale`, `UI_LANGUAGES`); `parity.test.ts`, `languages.test.ts` and `ready.test.ts` go through the list, and `ui/tests/e2e/test_languages.py` looks for cut texts. English is in the main bundle, the other catalogs are files of the program loaded when chosen (32 to 38 kB gzip). Content that may lack a language goes through `inLanguage(texts)`, English without one. Never compare with `'ru'`.
3. Dynamic keys work when every variant exists: ``t(`skills.group.${g}`)``.

English only for now; product copy in sentence case, no exclamation marks, `·` as a separator, `’` as the apostrophe, `−` (U+2212) for negative numbers.

## Primitives

Import from `ui/src/lib/ui` (`import { Button, Row, Sheet } from '../../lib/ui'`). The internal kit page shows each one live: open the app with `?route=kit`.

| Primitive | Use | Example |
|---|---|---|
| `Button` | Text actions. `variant`: `primary` (one per view), `secondary` (outline, default), `ghost` (toolbars), `quiet` (Hint, D30). `icon`, `iconEnd`, `size="sm"`, `block`, `bind:element`. | `<Button variant="primary" iconEnd="arrow-right" onclick={start}>{t('plan.today.start')}</Button>` |
| `IconButton` | Icon-only actions. `label` is required (accessible name and tooltip, shown after 400 ms on hover or focus). `shortcut`, `keyshortcuts`, `pressed`. | `<IconButton icon="table" label={t('lesson.dataTable')} onclick={showTable} />` |
| `tooltip` | Attachment for any other element. | `<span {@attach tooltip(t('lab.hint'))}>…</span>` |
| `Chip` | Answer choices and filters. `state`: `idle`, `selected`, `correct` (check glyph and hidden "correct" text), `wrong` (cross glyph and hidden "incorrect") per D-52. Correct stays full opacity (I6). `toggle` for filter chips exposes `selected` as `aria-pressed`. | `<Chip state={chosen === i ? 'wrong' : 'idle'} onclick={() => answer(i)}>{c}</Chip>` |
| `Tag` | State labels. `tone`: `current` (Current, Active), `success` (Done), `warning` (Required), `neutral` (Next, Locked, Preference). | `<Tag tone="current">{t('plan.state.current')}</Tag>` |
| `Switch` | On/off preferences. `bind:checked`, `label`, `hideLabel` when a Row title labels it. | see Row |
| `Segmented` | One-of-few choices. `mode="radio"` (radiogroup, arrows) or `mode="pressed"` (aria-pressed, D19/I21). | `<Segmented bind:value={solid} label={t('lab.solid')} mode="pressed" options={[…]} />` |
| `Tabs` | The area's tabs, bound to the router. Sliding indicator, arrows/Home/End, focus stays on the tab. | see Screens below |
| `Row` | D-54 list row: `icon` tile with `tone`, `title`, one `fact` line, optional `progress` (0..1), `tag`, `right` snippet, `onclick` (whole row one target, chevron by default). In the `right` slot only real controls (buttons, links, inputs, switches) take the pointer; anything else lets the click through to the row. | below |
| `Empty` | D-55 empty state: `title`, one `line`, optional outline `action` whose label says what it starts. | `<Empty title={…} line={…} action={{ label: t('practice.startQuick'), onclick: startQuick }} />` |
| `Dialog` | Centred confirmation (D-53). `bind:open`, `title`, `description`, `footer` snippet; put `data-initial-focus` on the least destructive button. Escape = Cancel. A content dialog without a Cancel button (search, a picker) must pass `closable` (close button, scrim click): phones have no Escape key. While a dialog or sheet closes its panel is inert: the first decision holds, a second click during the exit animation does nothing, and focus rests on the dialog itself until it returns to the opener. | below |
| `Sheet` | Content dialog (D-53): right side ≥ 800 px, bottom sheet below. `bind:open`, `title`, children, optional `footer`. Scrim click, Escape and the close button close it; focus returns to the opener. | below |
| `toast` | `toast.show(text)` (polite, auto-dismiss after 5 s, paused while hovered or focused; only for what the screen already shows) or `toast.show(text, { tone: 'alert', action: { label, run } })` (stays until dismissed: anything the learner must read to go on). Bottom centre of the main column, never over navigation. | `toast.show(t('settings.saveFailed'), { tone: 'alert', action: { label: t('action.retry'), run: save } })` |
| `Kbd` | Key hints, hidden on touch screens. For a shortcut inside a tooltip use `modShortcut('B')` from `lib/ui/platform.ts` (catalog labels, Ctrl or ⌘). `keys={['mod', 'K']}` (Ctrl or ⌘), `alt`, `shift`; `plain` for quiet text. | `<Kbd keys={['mod', 'B']} />` |
| `DataTable` | Semantic table with caption, scoped headers and a focusable scroll region. `columns` (`numeric` for right-aligned tabular numbers), `rows`, `rowHeader`, `current` row, `hideCaption`. | `<DataTable caption={t('lesson.table')} columns={cols} rows={rows} rowHeader="angle" current={i} />` |
| `Page` | Frame of a secondary screen: centred column, the page `h1`, subtitle, `actions` snippet. | below |
| `PageHeading` | The single `h1` for screens that do not use `Page` (lesson). Takes focus after route changes. `hidden` for a visually hidden heading. | `<PageHeading text={topic.title} hidden />` |
| `Icon` | 24 px stroke icons from `lib/icons/icons.ts` (Lucide geometry, ISC notice alongside). Add icons there. | `<Icon name="chart-spline" />` |

Row with a switch and a sheet with details:

```svelte
<Row icon="messages-square" title={skill.name} fact={skill.purpose} tag={{ label: t('skills.state.preference') }}>
  {#snippet right()}
    <Switch bind:checked={enabled[skill.id]} label={skill.name} hideLabel />
    <IconButton icon="chevron-right" label={t('skills.details', { name: skill.name })} onclick={() => (open = skill)} />
  {/snippet}
</Row>

<Sheet open={!!open} onclose={() => (open = null)} title={open?.name ?? ''}>
  …sections…
</Sheet>
```

Confirmation:

```svelte
<Dialog bind:open={confirmLeave} title={t('practice.leave.title')} description={t('practice.leave.body')}>
  {#snippet footer()}
    <Button data-initial-focus onclick={() => (confirmLeave = false)}>{t('action.keepWorking')}</Button>
    <Button variant="primary" onclick={leave}>{t('practice.leave.confirm')}</Button>
  {/snippet}
</Dialog>
```

Every primitive has a visible focus ring (`:focus-visible`, 2 px `--focus-ring`), 44 px targets on coarse pointers and hover styles only behind `@media (hover: hover)`. Keep that in your own components: give buttons `min-height: var(--hit)` under `@media (pointer: coarse)`.

## Screens, routes and focus

The router (`lib/router/router.svelte.ts`) is a store, not the URL: `router.area`, `router.tab`, `router.threadId`, `router.path` (`plan/curriculum`). Navigate with `router.go('plan')`, `router.go('plan', 'progress')`, `router.setTab('progress')` and `router.openThread('t-ohm')`. Each area remembers its last tab for the session. For tests and links, `?route=plan/progress&thread=t-ohm` opens a route once on load.

Settings are no page but a window over it (`shell/SettingsWindow.svelte`, D-129): `router.settings` holds the open section or `null`, `router.path` says `settings/data` while it is open, and `router.area`, `router.tab` and `router.threadId` stay those of the page behind, which stays mounted and inert. `router.closeSettings()` or going to another page closes it. A restore replaces the learner's data under the page behind: `data.noteReplaced()` makes it start anew.

A tabbed screen:

```svelte
<script lang="ts">
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Page, Tabs } from '../../lib/ui'
  import Today from './Today.svelte'

  const tabs = [
    { id: 'today', label: t('plan.tab.today') },
    { id: 'curriculum', label: t('plan.tab.curriculum') },
  ]
</script>

<Page title={t('plan.title')} subtitle={…}>
  {#snippet actions()}<Button icon="sliders-horizontal" onclick={edit}>{t('plan.edit')}</Button>{/snippet}
  <Tabs {tabs} selected={router.tab ?? 'today'} label={t('plan.tabs')} idPrefix="plan" onselect={(id) => router.setTab(id)}>
    {#if router.tab === 'today'}<Today />{:else}…{/if}
  </Tabs>
</Page>
```

Focus: after an area or thread change the page `h1` gets focus (`Page`/`PageHeading` do it); a tab switch keeps focus on the tab. Do not move focus yourself on mount. Actions that re-render must keep or restore focus (E8): focus the result line or the control that triggered it.

Shell services for screens:

- **Header actions** (lesson Notes, Attempts, More): `useHeaderActions(snippet)` from `ui/src/shell/header-actions.svelte.ts`, called once in the screen's script with a `{#snippet}` defined in the screen.
- **Window title**: the shell sets `<page> · Crastum` for every area except the lesson; the lesson screen sets its own (keep the core sample title `Crastum · sin 55° = 0.8192 (native)` working, the native gate waits for it).
- **Sidebar motion**: the main column's direct page frames carry `data-flip` (`Page` does), so they glide when the desktop sidebar collapses. A lesson layout with its own centred columns (feed, composer) must mark those wrappers with `data-flip` too, or the layout-shift test fails.
- **Toast position**: the toast region sits `var(--toast-offset, 20px)` above the bottom of the main column. A screen with a footer (lesson) sets `--toast-offset` on its root element through a class.
- **Lesson core sample**: `LessonScreen.svelte` keeps the `data-testid="sample-status"`, `sample-value`, `sample-angle` markup and the error state with `role="alert"` and a Retry button; the D1 web and native smoke tests read them. Move them into the plot readout, but keep the test ids and behaviour.

## Demo data

Screens read content only through `content` from `ui/src/lib/bridge/content.ts` (`content.topics()`, `content.topic(id)`, `content.threads()`, `content.plan()`, `content.skills('2')`, `content.now()`). `content.kind === 'demo'`, and the sidebar shows the "Demo data" label. Stage 01 replaces the source behind the same interface.

To add demo data:

1. Add a type to `ui/src/lib/demo/types.ts` if the shape is new (foundation file: append only).
2. Put the fixture in your area file (`lib/demo/practice.ts`, …) and export it from `lib/demo/index.ts` if it is not exported yet.
3. Add an accessor to `ContentSource` in `lib/bridge/content.ts` and implement it in `demoContent`. Keep it synchronous and pure.
4. Times are relative to `demoNow` (`lib/demo/clock.ts`, Wednesday 16 December 2026, 12:00) so screenshots stay stable; format them with `relativeTime` from `lib/format.ts`.

`lib/demo/skills.json` is an unchanged copy of `reference/skills/registry.json` (twenty skills, five groups). The skills are Atlas content, not instructions.

Preferences that should survive a reload go through `demoStorage` (`lib/demo/storage.ts`, keys under `atlas.demo.`). It never throws; `set` returns `false` when storage is unavailable, which the Data tab can show.

## Browser tests for a screen

One file per area: `ui/tests/e2e/test_<area>.py`. Reuse `support.py`:

```python
import pytest
from support import BROWSERS, active, goto, open_app, run_axe, shot, wait_settled


@pytest.mark.parametrize("browser_name", [pytest.param(b, marks=pytest.mark.xdist_group(b)) for b in BROWSERS])
def test_curriculum_rows(launch, origin, shots, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="plan/curriculum")
    try:
        rows = page.locator("[data-testid=plan-week]")
        assert rows.count() == 4
        rows.first.click()
        assert page.get_by_role("heading", level=1).inner_text() == "Slope of a line"
        guard.check()  # page errors, console errors, external requests
        shot(page, shots / f"plan/{browser_name}-curriculum.png", guard)
    finally:
        ctx.close()
```

- `open_app(browser, origin, viewport=, route=, theme='light', reduced_motion='reduce', touch=True, bypass_csp=True)` returns `(context, page, guard)`. Always call `guard.check()` and close the context.
- Group every parametrised test by browser with `pytest.mark.xdist_group(<browser>)`. The suites run with `--dist load`, which ignores the groups and keeps nine workers busy; `--dist loadgroup` (at most three busy workers, one per browser) is the mode to compare with when a test fails only in parallel.
- axe on an open sheet: open it, `wait_settled(page)`, then `assert run_axe(page) == []` (needs `bypass_csp=True` for the injection).
- Screenshots go to `shots / "<area>/…"` (`--shots <folder>`, `out/D2` by default).
- Use roles and names (`get_by_role`) first, `data-testid` for things without a role.

Run only your file while working (from the repository root, inside `nix develop`):

```fish
pnpm --dir ui run build
python -m pytest ui/tests/e2e/test_plan.py -n 9 --dist load -q
```

## Checks

Fast loop while working on a screen:

```fish
pnpm --dir ui run check                 # svelte-check + tsc, warnings fail
pnpm --dir ui exec vitest run src/lint  # design lint
pnpm --dir ui run dev                   # http://localhost:5173/?route=start
```

The native screenshots use a debug-only preset: `ATLAS_SMOKE_ROUTE=<area> ATLAS_SMOKE_THEME=<dark|light>` seeds the theme and route before the page loads (`desktop/src/lib.rs`). Every area's window title must read `<Page name> · Atlas` once it has rendered.
