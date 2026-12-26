<script lang="ts">
  // Top header (B2): 48 px (40 px on landscape phones). Sidebar toggle, a breadcrumb,
  // the screen's actions and the theme toggle. Long names truncate visually; the full
  // text stays in the DOM for assistive technology.
  import { places } from '../lib/data/places.svelte'
  import { SUBJECTS } from '../lib/bridge/places'
  import { content } from '../lib/bridge/content'
  import { inLanguage, t } from '../lib/i18n'
  import Icon from '../lib/icons/Icon.svelte'
  import { router } from '../lib/router/router.svelte'
  import { theme } from '../lib/theme/theme.svelte'
  import { IconButton } from '../lib/ui'
  import { isApple, modShortcut } from '../lib/ui/platform'
  import { isLesson, lessonOf } from '../lib/lessons/registry'
  import { headerActions } from './header-actions.svelte'
  import { layout } from './layout.svelte'
  import { themeAction, toggleTheme } from './theme-toggle'
  import { ownFrame, windowHandle } from '../lib/ui/window-frame'
  import WindowControls from './WindowControls.svelte'

  interface Props {
    ontoggle: () => void
    toggle?: HTMLButtonElement
  }

  let { ontoggle, toggle = $bindable() }: Props = $props()

  const thread = $derived(content.thread(router.threadId))
  const subject = $derived(thread ? content.threadSubject(thread) : undefined)
  const threadTitle = $derived(thread ? content.threadTitle(thread) : '')
  const own = $derived(router.area === 'lesson' && thread?.topic === null)
  const group = $derived(places.groups.find((g) => g.topics.some((th) => th.id === router.threadId)
    || g.folders.some((f) => f.topics.some((th) => th.id === router.threadId))))
  const folder = $derived(own ? group?.folders.find((f) => f.topics.some((th) => th.id === router.threadId))?.folder
    : router.area === 'folder' ? places.folders.find((f) => f.id === router.tab) : undefined)
  const course = $derived(router.area === 'course' && isLesson(router.tab) ? lessonOf(router.tab) : undefined)
  const key = $derived(own ? group?.subject ?? 'other' : (folder?.subject ?? course?.subject))
  const subjectKey = $derived(SUBJECTS.find((v) => v === router.tab))
  const showToggle = $derived(!layout.sidebarOpen || layout.compact)
  const toggleLabel = $derived(layout.compact ? t('shell.sidebar.openMenu') : t('shell.sidebar.show'))
  const underSettings = $derived(router.area === 'skills' || router.area === 'library')
</script>

<header class="header" class:replaced={!!headerActions.replace} data-testid="header" {@attach windowHandle}>
  <div class="bar" data-flip>
    <div class="normal" inert={!!headerActions.replace} hidden={!!headerActions.replace}>
      {#if showToggle}
        <span class="toggle" class:covered={layout.compact && layout.drawerOpen}>
          <IconButton
            bind:element={toggle}
            icon="panel-left"
            label={toggleLabel}
            tip={!layout.compact}
            shortcut={layout.compact ? undefined : modShortcut('B')}
            keyshortcuts={isApple ? 'Meta+B' : 'Control+B'}
            aria-expanded={layout.compact ? layout.drawerOpen : undefined}
            data-sidebar-toggle
            data-testid="header-sidebar-toggle"
            onclick={ontoggle}
          />
        </span>
      {/if}

      <nav class="crumbs" aria-label={t('shell.breadcrumb')}>
        {#if key}
          <button class="parent subject truncate" type="button" onclick={() => router.go('subject', key)}>{t(`shell.place.${key}`)}</button>
          <span class="sep subject" aria-hidden="true">/</span>
        {/if}
        {#if router.area === 'lesson'}
          {#if folder}
            <button class="parent subject truncate" type="button" onclick={() => router.go('folder', folder?.id)}>{folder.name}</button>
            <span class="sep subject" aria-hidden="true">/</span>
          {:else if subject && !own}
            <span class="crumb subject">{subject.name}</span>
            <span class="sep subject" aria-hidden="true"><Icon name="chevron-right" /></span>
          {/if}
          <span class="title truncate" data-testid="header-title" aria-current="page">{threadTitle}</span>
        {:else if router.area === 'folder' || router.area === 'subject'}
          <span class="title truncate" data-testid="header-title" aria-current="page">
            {router.area === 'subject' && subjectKey ? t(`shell.place.${subjectKey}`) : folder?.name ?? t(`shell.route.${router.area}`)}
          </span>
        {:else if course}
          <span class="title truncate" data-testid="header-title" aria-current="page">{inLanguage(course.title)}</span>
        {:else if underSettings}
          <button class="parent" type="button" onclick={() => router.go('settings', 'advanced')}>
            {t('shell.settings')}
          </button>
          <span class="sep" aria-hidden="true"><Icon name="chevron-right" /></span>
          <span class="title truncate" data-testid="header-title" aria-current="page">{t(`shell.route.${router.area}`)}</span>
        {:else}
          <span class="title truncate" data-testid="header-title" aria-current="page">{t(`shell.route.${router.area}`)}</span>
        {/if}
      </nav>

      <div class="actions">
        {#if headerActions.snippet}{@render headerActions.snippet()}{/if}
        {#if !layout.sidebarOpen}
          <IconButton
            icon={theme.scheme === 'dark' ? 'sun' : 'moon'}
            label={themeAction()}
            data-testid="theme-toggle"
            onclick={toggleTheme}
          />
        {/if}
      </div>
    </div>
    {#if ownFrame}
      <!-- The Settings window draws them above its veil, at the same place. -->
      <span class="frame" class:behind={router.settings !== null}><WindowControls /></span>
    {/if}
  </div>
  {#if headerActions.replace}
    {@render headerActions.replace()}
  {/if}
</header>

<style>
  .header {
    position: relative;
    z-index: var(--z-header);
    flex: none;
    height: var(--header-h);
    background: var(--bg);
  }

  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 100%;
    padding: 0 12px 0 20px;
    transition: transform var(--dur-panel) var(--ease-spring);
  }

  /* The window's buttons keep their place when the rest is away. */
  .replaced .bar {
    justify-content: flex-end;
  }

  .normal {
    display: contents;
  }

  .normal[hidden] {
    display: none;
  }

  .toggle,
  .frame {
    display: contents;
  }

  .frame.behind {
    visibility: hidden;
  }

  .toggle.covered :global(button) {
    visibility: hidden;
  }

  .crumbs {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-size: var(--text-nav);
  }

  .crumb {
    color: var(--text-muted);
    white-space: nowrap;
  }

  .parent.subject { max-width: 30%; }

  .parent {
    flex: none;
    margin-left: calc(-1 * var(--space-1));
    padding: 0 var(--space-1);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-nav);
    white-space: nowrap;
    cursor: pointer;
    transition:
      color var(--dur-fast) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out);
  }

  @media (hover: hover) {
    .parent:hover {
      background: var(--hover);
      color: var(--text);
    }
  }

  .sep {
    display: grid;
    flex: none;
    color: var(--text-muted);
  }

  .sep :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .title {
    flex: 0 1 auto;
    color: var(--text);
    font-weight: var(--weight-medium);
  }

  .actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: 2px;
    margin-left: auto;
  }

  .actions:empty {
    display: none;
  }

  @media (pointer: coarse) {
    .parent.subject { max-width: 30%; }

  .parent {
      min-width: var(--hit);
      min-height: var(--hit);
    }
  }

  @media (max-width: 649px) {
    .bar {
      padding: 0 8px;
    }

    .subject {
      display: none;
    }
  }
</style>
