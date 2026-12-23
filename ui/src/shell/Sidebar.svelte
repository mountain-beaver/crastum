<script lang="ts">
  // Sidebar (D-105): brand and toggle, New topic and Search, three study areas (Review with
  // what is due), the topics in the one part that scrolls, and a footer that always stays in
  // view with the model switcher and Settings. Desktop: a column that collapses; while Settings
  // are open, the same column holds the settings rail. Below 960 px: a modal drawer (role=dialog).
  import { onMount } from 'svelte'
  import { data } from '../lib/data/app.svelte'
  import { t, tn } from '../lib/i18n'
  import Icon from '../lib/icons/Icon.svelte'
  import type { IconName } from '../lib/icons/icons'
  import { router } from '../lib/router/router.svelte'
  import { NAV_AREAS, type Area } from '../lib/router/routes'
  import { IconButton, Kbd } from '../lib/ui'
  import BrandMark from '../lib/ui/BrandMark.svelte'
  import { isApple, modShortcut } from '../lib/ui/platform'
  import { review } from '../screens/practice/review.svelte'
  import { due } from './due.svelte'
  import { layout } from './layout.svelte'
  import ModelSwitcher from './ModelSwitcher.svelte'
  import SettingsRail from './SettingsRail.svelte'
  import TopicList from './TopicList.svelte'

  interface Props {
    ontoggle: () => void
    onnewsession: () => void
    onsearch: () => void
    onnavigate: () => void
    element?: HTMLElement
  }

  let { ontoggle, onnewsession, onsearch, onnavigate, element = $bindable() }: Props = $props()

  const ICON: Record<(typeof NAV_AREAS)[number], IconName> = { practice: 'list-checks', plan: 'route', lab: 'box' }

  function go(area: Area) {
    // Review opens today's queue (a paused attempt is offered there); the other areas open on
    // the tab they were left on.
    if (area === 'practice') router.go('practice', 'review')
    else router.go(area)
    onnavigate()
  }

  onMount(() => void due.refresh())
  $effect(() => {
    void data.now
    due.tick()
  })
  $effect(() => {
    void review.queue
    due.follow()
  })

  const modal = $derived(layout.compact && layout.drawerOpen)
  const settings = $derived(!layout.compact && router.area === 'settings')
  const toggleLabel = $derived(layout.compact ? t('shell.sidebar.closeMenu') : t('shell.sidebar.hide'))
  const modKey = isApple ? 'Meta' : 'Control'
</script>

<div
  bind:this={element}
  class="sidebar"
  class:compact={layout.compact}
  data-testid="sidebar"
  data-state={layout.sidebarOpen ? 'open' : 'closed'}
  role={modal ? 'dialog' : undefined}
  aria-modal={modal ? 'true' : undefined}
  aria-label={modal ? t('shell.sidebar.label') : undefined}
  inert={!layout.sidebarOpen}
>
  {#if settings}
    <SettingsRail {ontoggle} />
  {/if}
  <!-- Kept while the rail shows, so the topics stay as they were. -->
  <div class="study" hidden={settings}>
    <div class="top">
      <span class="brand">
        <BrandMark size={20} />
        <span class="name">{t('app.name')}</span>
      </span>
      <IconButton
        icon="panel-left"
        label={toggleLabel}
        shortcut={layout.compact ? undefined : modShortcut('B')}
        keyshortcuts="{modKey}+B"
        data-sidebar-toggle
        data-testid="sidebar-toggle"
        onclick={ontoggle}
      />
    </div>

    <div class="actions">
      <button
        type="button"
        class="item strong"
        class:on={router.area === 'start'}
        aria-current={router.area === 'start' ? 'page' : undefined}
        aria-keyshortcuts="Alt+N"
        onclick={onnewsession}
      >
        <Icon name="square-pen" /><span class="label">{t('shell.newSession')}</span>
        <span class="hint" aria-hidden="true"><Kbd plain keys={['alt', 'N']} /></span>
      </button>
      <button type="button" class="item" aria-keyshortcuts="{modKey}+K" onclick={onsearch}>
        <Icon name="search" /><span class="label">{t('shell.search')}</span>
        <span class="hint" aria-hidden="true"><Kbd plain keys={['mod', 'K']} /></span>
      </button>
    </div>

    <nav class="areas" aria-label={t('shell.nav.label')}>
      <ul>
        {#each NAV_AREAS as area (area)}
          <li>
            <button
              type="button"
              class="item"
              class:on={router.area === area}
              aria-current={router.area === area ? 'page' : undefined}
              data-testid="nav-{area}"
              onclick={() => go(area)}
            >
              <Icon name={ICON[area]} /><span class="label">{t(`shell.route.${area}`)}</span>
              {#if area === 'practice' && due.count > 0}
                <span class="due" data-testid="due-count" aria-hidden="true">{due.count}</span>
                <span class="sr-only">{tn('shell.review.due', due.count)}</span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    </nav>

    <div class="topics" data-testid="sidebar-topics">
      <TopicList {onnavigate} />
    </div>

    <div class="foot">
      <ModelSwitcher {onnavigate} />
      <IconButton
        icon="settings-2"
        label={t('shell.settings')}
        shortcut={layout.compact ? undefined : modShortcut(',')}
        keyshortcuts="{modKey}+,"
        class={router.area === 'settings' ? 'on' : ''}
        aria-current={router.area === 'settings' ? 'page' : undefined}
        data-testid="nav-settings"
        onclick={() => go('settings')}
      />
    </div>
  </div>
</div>

<style>
  .sidebar {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    z-index: var(--z-sidebar);
    display: flex;
    flex-direction: column;
    width: var(--sidebar-w);
    padding: 0 10px 8px;
    border-right: var(--border) solid var(--line);
    background: var(--bg-sidebar);
    font-size: var(--text-nav);
    letter-spacing: var(--tracking-nav);
    transform: translateX(0);
    transition:
      transform var(--dur-panel) var(--ease-spring),
      visibility 0s;
  }

  .sidebar[data-state='closed'] {
    transform: translateX(-100%);
    visibility: hidden;
    transition:
      transform var(--dur-panel-exit) var(--ease-move),
      visibility 0s linear var(--dur-panel-exit);
  }

  .sidebar.compact {
    position: fixed;
    z-index: var(--z-drawer);
    width: var(--drawer-w);
  }

  .sidebar.compact[data-state='open'] {
    box-shadow: var(--shadow-2);
  }

  .study {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    /* Runs again each time the column comes back from the settings rail. */
    animation: study-in var(--dur-base) var(--ease-out);
  }

  .study[hidden] {
    display: none;
  }

  @keyframes study-in {
    from {
      opacity: 0;
      transform: translateX(-8px);
    }
  }

  @keyframes study-fade {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .study {
      animation: study-fade var(--fade-base) var(--ease-out);
    }
  }

  .top {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    height: var(--header-h);
    padding: 0 0 0 8px;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-strong);
  }

  .name {
    color: var(--text-strong);
    font-size: 17px;
    font-weight: 610;
    letter-spacing: -0.05em;
  }

  .actions {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 2px;
    margin: 4px 0 10px;
  }

  /* The only part that scrolls: the footer below is never pushed out or covered. */
  .topics {
    flex: 1;
    min-height: 0;
    margin: 10px -10px 0;
    padding: 0 10px 12px;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
  }

  .areas {
    flex: none;
  }

  .areas ul {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    min-height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--fg-nav);
    font-size: var(--text-nav);
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .item :global(.icon) {
    width: var(--icon);
    height: var(--icon);
    color: var(--text-muted);
  }

  .item.strong {
    background: var(--accent-soft);
    color: var(--accent-text);
    font-weight: var(--weight-medium);
  }

  .item.strong :global(.icon) {
    color: var(--accent-text);
  }

  .due {
    flex: none;
    min-width: 20px;
    padding: 0 6px;
    border-radius: var(--radius-pill);
    background: var(--accent-soft);
    color: var(--accent-text);
    font-size: var(--text-tiny);
    font-variant-numeric: tabular-nums;
    font-weight: var(--weight-medium);
    line-height: 18px;
    text-align: center;
  }

  .item.on {
    background: var(--selected);
    color: var(--text);
  }

  .item.on :global(.icon) {
    color: var(--text);
  }

  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hint {
    flex: none;
  }

  .foot {
    display: flex;
    flex: none;
    align-items: center;
    gap: 4px;
    padding-top: 8px;
    border-top: var(--border) solid var(--line);
  }

  .foot :global(.icon-btn.on) {
    background: var(--selected);
    color: var(--text);
  }

  @media (pointer: coarse) {
    .item {
      min-height: var(--hit);
    }
  }

  @media (hover: hover) {
    .item:not(.on, .strong):hover {
      background: var(--hover);
      color: var(--text);
    }

    .item.strong:hover {
      color: var(--text-strong);
    }
  }
</style>
