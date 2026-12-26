<script lang="ts">
  // App shell (B1–B6): skip link, sidebar or drawer, header, the routed screen, toasts and the
  // search dialog. Owns the shortcuts and the sidebar motion; screens live in src/screens/<area>.
  import { onMount, tick, untrack } from 'svelte'
  import { data } from '../lib/data/app.svelte'
  import { t } from '../lib/i18n'
  import { router } from '../lib/router/router.svelte'
  import { Toaster } from '../lib/ui'
  import { focusables, trapTab } from '../lib/ui/focus'
  import { prefersReducedMotion } from '../lib/ui/motion'
  import { isMod } from '../lib/ui/platform'
  import { escapeStep, holdsInput } from '../screens/settings/escape'
  import { find } from '../screens/settings/find.svelte'
  import { openSection } from '../screens/settings/page'
  import Header from './Header.svelte'
  import { layout } from './layout.svelte'
  import { areaOfControl } from './screen-store.svelte'
  import { screens } from './screens'
  import ScreenWait from './ScreenWait.svelte'
  import SearchDialog from './SearchDialog.svelte'
  import SettingsWindow from './SettingsWindow.svelte'
  import ShortcutsDialog from './ShortcutsDialog.svelte'
  import { isShortcutsTrigger } from './shortcuts'
  import Sidebar from './Sidebar.svelte'
  import StoreProblem from './StoreProblem.svelte'

  let ready = $state(false)
  let sidebarEl: HTMLElement | undefined = $state()
  let column: HTMLDivElement | undefined = $state()
  let scroller: HTMLElement | undefined = $state()
  let headerToggle: HTMLButtonElement | undefined = $state()

  const Screen = $derived(screens.of(router.area))
  $effect(() => {
    const area = router.area
    untrack(() => void screens.load(area))
  })
  // A new area or topic is a new screen; tab switches stay inside the mounted screen.
  // So is every screen after a restore: what it kept belongs to the replaced profile.
  const screenKey = $derived(data.replaced + ':' + (router.area === 'lesson' ? `lesson:${router.threadId}` : router.area === 'course' ? router.page : router.area))
  // The database could not be opened: a page that says so, never an app that looks empty.
  // Settings open over it (version, diagnostics).
  const storeProblem = $derived(data.host === 'native' ? data.failure : null)
  const drawerModal = $derived(layout.compact && layout.drawerOpen)
  const settings = $derived(router.settings !== null)

  onMount(() => {
    ready = true
    return screens.readAhead()
  })

  /** A control pointed at or focused: its screen is read before the click. */
  function readWayOf(e: Event) {
    const area = areaOfControl(e.target)
    if (area) void screens.ahead(area)
  }

  // Window title for every screen except the lesson, which sets its own (core sample).
  $effect(() => {
    if (router.area === 'lesson' || router.area === 'course') return
    document.title = t('app.pageTitle', { page: t(`shell.route.${router.area}`) })
  })

  // A new area starts at the top.
  const place = $derived(['folder', 'subject', 'course'].includes(router.area) ? router.page : router.area)
  $effect(() => {
    void place
    untrack(() => {
      if (scroller) scroller.scrollTop = 0
    })
  })

  // ---------------------------------------------------------------- sidebar and drawer

  /**
   * Desktop collapse/expand with FLIP (I2, B6): the layout changes at once, then every
   * [data-flip] element starts at its old position and moves to the new one with the
   * sidebar spring. Only transform animates; nothing jumps.
   */
  async function toggleDesktop() {
    const targets = column ? [...column.querySelectorAll<HTMLElement>('[data-flip]')] : []
    const before = targets.map((el) => el.getBoundingClientRect().left)
    layout.setExpanded(!layout.expanded)
    await tick()
    if (!layout.expanded) headerToggle?.focus({ preventScroll: true })
    else if (document.activeElement === document.body || !document.activeElement) {
      sidebarEl?.querySelector<HTMLElement>('[data-sidebar-toggle]')?.focus({ preventScroll: true })
    }
    if (prefersReducedMotion()) return
    const moved: HTMLElement[] = []
    targets.forEach((el, i) => {
      const dx = before[i] - el.getBoundingClientRect().left
      if (Math.abs(dx) < 0.5) return
      el.style.setProperty('transition', 'none')
      el.style.setProperty('transform', `translateX(${dx}px)`)
      moved.push(el)
    })
    if (!moved.length) return
    void column?.getBoundingClientRect() // commit the start position
    for (const el of moved) {
      el.style.removeProperty('transition')
      el.style.removeProperty('transform')
    }
  }

  async function openDrawer() {
    layout.drawerOpen = true
    await tick()
    if (sidebarEl) focusables(sidebarEl)[0]?.focus({ preventScroll: true })
  }

  async function closeDrawer(returnFocus: boolean) {
    layout.drawerOpen = false
    await tick()
    if (returnFocus) headerToggle?.focus({ preventScroll: true })
  }

  function toggleSidebar() {
    if (layout.compact) {
      if (layout.drawerOpen) void closeDrawer(true)
      else void openDrawer()
    } else void toggleDesktop()
  }

  /** After choosing a route or thread in the drawer: close it; the page heading takes focus. */
  async function afterNavigate() {
    if (!layout.compact) return
    // Asked before closing: a closed drawer is inert, and some engines drop focus at once.
    const inside = !!sidebarEl?.contains(document.activeElement)
    layout.drawerOpen = false
    await tick()
    if (inside && !document.getElementById('main')?.contains(document.activeElement)) focusHeading()
  }

  // Strict focus trap while the drawer is modal.
  $effect(() => {
    const el = sidebarEl
    if (!el || !drawerModal) return
    const onkey = (e: KeyboardEvent) => trapTab(el, e)
    el.addEventListener('keydown', onkey)
    return () => el.removeEventListener('keydown', onkey)
  })

  // ---------------------------------------------------------------- dialogs and shortcuts

  // From the drawer: close it first and move focus to the header toggle, so the dialog
  // returns focus there (the opener inside the closed drawer is inert).
  async function leaveDrawer() {
    if (layout.compact && layout.drawerOpen) await closeDrawer(true)
  }

  async function openSearch() {
    await leaveDrawer()
    layout.searchOpen = true
  }

  async function openShortcuts() {
    await leaveDrawer()
    layout.shortcutsOpen = true
  }

  /** New topic (Alt N): the start screen with an empty field in focus; a drawer closes. */
  function newSession() {
    router.newSession()
    void afterNavigate()
  }

  function focusHeading() {
    document.querySelector<HTMLElement>('#main h1[data-page-heading]')?.focus({ preventScroll: true })
  }

  function skip(e: MouseEvent) {
    e.preventDefault()
    focusHeading()
  }

  /** Settings open from anywhere; a drawer closes on the way. */
  function openSettings() {
    router.go('settings')
    void afterNavigate()
  }

  /** Escape in Settings, after every dialog and menu had its turn. */
  function escapeSettings(e: KeyboardEvent) {
    const step = escapeStep({
      typing: holdsInput(document.activeElement),
      filter: find.query,
      compact: layout.compact,
      home: router.settings === 'home',
    })
    if (step === 'none') return
    e.preventDefault()
    if (step === 'clear-filter') find.query = ''
    else if (step === 'list') void openSection('home')
    else router.closeSettings()
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.defaultPrevented || document.querySelector('dialog[open]:not([data-app-modal])')) return
    // Physical key first, so the shortcuts work on non-Latin layouts too.
    const key = e.code.startsWith('Key') ? e.code.slice(3).toLowerCase() : e.key.toLowerCase()
    if (isMod(e) && !e.altKey && !e.shiftKey && key === 'k') {
      e.preventDefault()
      void openSearch()
    } else if (isMod(e) && !e.altKey && !e.shiftKey && key === 'b') {
      e.preventDefault()
      // The sidebar is behind the Settings window: nothing to show or hide.
      if (!settings) toggleSidebar()
    } else if (isMod(e) && !e.altKey && !e.shiftKey && (e.key === ',' || e.code === 'Comma')) {
      e.preventDefault()
      openSettings()
    } else if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.code === 'KeyN') {
      e.preventDefault()
      newSession()
    } else if (e.key === 'Escape' && drawerModal) {
      e.preventDefault()
      void closeDrawer(true)
    } else if (e.key === 'Escape' && settings && !e.repeat && !e.isComposing) {
      escapeSettings(e)
    } else if (!settings && isShortcutsTrigger(e)) {
      e.preventDefault()
      void openShortcuts()
    }
  }
</script>

<svelte:window {onkeydown} onpointerover={readWayOf} onfocusin={readWayOf} />

<div
  class="shell"
  data-testid="shell"
  data-route={router.path}
  data-ready={ready}
  data-thread={router.threadId}
  data-sidebar={layout.sidebarOpen ? 'open' : 'closed'}
  class:compact={layout.compact}
  class:collapsed={!layout.compact && !layout.expanded}
>
  <a class="skip" href="#main" data-testid="skip-link" data-hit-exempt inert={drawerModal || settings} onclick={skip}>
    {router.area === 'lesson' ? t('shell.skipToLesson') : t('shell.skipToContent')}
  </a>

  <Sidebar
    bind:element={sidebarEl}
    covered={settings}
    ontoggle={toggleSidebar}
    onnewsession={newSession}
    onsearch={openSearch}
    onnavigate={afterNavigate}
  />

  {#if layout.compact}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
      class="veil"
      data-testid="veil"
      data-state={layout.drawerOpen ? 'open' : 'closed'}
      aria-hidden="true"
      onclick={() => closeDrawer(true)}
    ></div>
  {/if}

  <div class="column" bind:this={column} inert={drawerModal || settings}>
    <Header ontoggle={toggleSidebar} bind:toggle={headerToggle} />
    <main id="main" class="scroller" bind:this={scroller}>
      {#key screenKey}
        <div class="screen">
          {#if storeProblem}
            <StoreProblem error={storeProblem} />
          {:else if Screen}
            <Screen />
          {:else}
            <ScreenWait area={router.area} />
          {/if}
        </div>
      {/key}
    </main>
    {#if !settings}<Toaster />{/if}
  </div>

  {#if settings}<SettingsWindow />{/if}

  <SearchDialog bind:open={layout.searchOpen} onnewsession={newSession} onsidebar={toggleSidebar} onshortcuts={openShortcuts} />
  <ShortcutsDialog bind:open={layout.shortcutsOpen} />
</div>

<style>
  .shell {
    position: relative;
    height: 100%;
    overflow: hidden;
    background: var(--bg);
  }

  .skip {
    position: absolute;
    top: 8px;
    left: 8px;
    z-index: var(--z-tooltip);
    padding: 8px 12px;
    border-radius: var(--radius-md);
    background: var(--primary);
    color: var(--on-primary);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
    text-decoration: none;
    transform: translateY(-160%);
    opacity: 0;
    transition:
      transform var(--dur-fast) var(--ease-out),
      opacity var(--fade-fast) var(--ease-out);
  }

  .skip:focus-visible,
  .skip:focus {
    transform: none;
    opacity: 1;
  }

  .column {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    margin-left: var(--sidebar-w);
    background: var(--bg);
  }

  .collapsed .column,
  .compact .column {
    margin-left: 0;
  }

  .scroller {
    flex: 1;
    min-height: 0;
    overflow-x: clip;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .scroller:focus-visible {
    outline-offset: -2px;
  }

  .screen {
    height: 100%;
    /* No forwards fill: a retained transform would become the containing block of fixed layers. */
    animation: screen-in var(--dur-base) var(--ease-out);
  }

  @keyframes screen-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }

  @keyframes screen-fade {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .screen {
      animation-name: screen-fade;
      animation-duration: var(--fade-base);
    }
  }

  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-veil);
    background: var(--veil);
    opacity: 0;
    visibility: hidden;
    transition:
      opacity var(--fade-panel-exit) var(--ease-move),
      visibility 0s linear var(--fade-panel-exit);
  }

  .veil[data-state='open'] {
    opacity: 1;
    visibility: visible;
    transition:
      opacity var(--fade-panel) var(--ease-out),
      visibility 0s;
  }
</style>
