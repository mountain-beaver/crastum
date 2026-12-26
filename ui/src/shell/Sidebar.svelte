<script lang="ts">
  // Sidebar (D-105): brand and toggle, New topic and Search, three study areas (Review with
  // what is due), the topics in the one part that scrolls, and a footer that always stays in
  // view with the model switcher and Settings. Desktop: a column that collapses. Below 960 px: a
  // modal drawer (role=dialog).
  import { windowHandle } from '../lib/ui/window-frame'
  import type { PlacesPort } from '../lib/bridge/places'
  import { places } from '../lib/data/places.svelte'
  import { theme } from '../lib/theme/theme.svelte'
  import { themeAction, toggleTheme } from './theme-toggle'
  import { onMount, untrack } from 'svelte'
  import { toast } from '../lib/ui/toast.svelte'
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
  import TopicList from './TopicList.svelte'

  interface Props {
    ontoggle: () => void
    onnewsession: () => void
    onsearch: () => void
    onnavigate: () => void
    /** Settings are open over it. */
    covered?: boolean
    element?: HTMLElement
  }

  let { ontoggle, onnewsession, onsearch, onnavigate, covered = false, element = $bindable() }: Props = $props()

  const ICON: Record<(typeof NAV_AREAS)[number], IconName> = { practice: 'history', plan: 'route', lab: 'box' }

  function go(area: Area) {
    // Review opens today's queue (a paused attempt is offered there); the other areas open on
    // the tab they were left on.
    if (area === 'practice') router.go('practice', 'review')
    else if (area === 'plan') router.go('plan', router.tabFor('plan') === 'confidence' ? 'confidence' : 'route')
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

  // Without the core's skill rows the plain queue counts what is due.
  const count = $derived(places.computed ? places.due : due.count)
  // A folder deletion ends when the offer to undo it does.
  $effect(() => {
    const id = toast.status?.id
    untrack(() => places.settle(id))
  })
  const map = $derived(router.area === 'plan' && router.tab === 'map')
  $effect(() => {
    if (data.status !== 'ready') return
    void data.threads
    void data.now
    void review.queue
    untrack(() => {
      const port = data.port as (Partial<PlacesPort> & { places?: PlacesPort | null }) | null
      void places.refresh(port?.places ?? (port?.skillList && port.folderList ? port as PlacesPort : null))
    })
  })

  const modal = $derived(layout.compact && layout.drawerOpen)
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
  inert={!layout.sidebarOpen || covered}
>
  <div class="study">
    <div class="top" {@attach windowHandle}>
      <span class="brand">
        <BrandMark size={22} />
        <span class="name">{t('app.name')}</span>
      </span>
      <IconButton
        icon="panel-left"
        label={toggleLabel}
        tip={!layout.compact}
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
        class="item"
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
          {@const active = (router.area === area && !map) || (area === 'practice' && router.area === 'review')}
          <li>
            <button
              type="button"
              class="item"
              class:on={active}
              aria-current={active ? 'page' : undefined}
              data-testid="nav-{area}"
              onclick={() => go(area)}
            >
              <Icon name={ICON[area]} /><span class="label">{area === 'practice' ? t('shell.route.practice') : t(`shell.nav.${area}`)}</span>
              {#if area === 'practice' && count > 0}
                <span class="due" data-testid="due-count" aria-hidden="true">{count}</span>
                <span class="sr-only">{tn('shell.review.due', count)}</span>
              {/if}
            </button>
          </li>
          {#if area === 'plan'}
            <li>
              <button type="button" class="item" class:on={map} aria-current={map ? 'page' : undefined}
                data-testid="nav-map" onclick={() => { router.go('plan', 'map'); onnavigate() }}>
                <Icon name="workflow" /><span class="label">{t('shell.nav.map')}</span>
              </button>
            </li>
          {/if}
        {/each}
      </ul>
    </nav>

    <div class="topics" data-testid="sidebar-topics">
      <TopicList {onnavigate} />
    </div>

    <div class="foot">
      <ModelSwitcher {onnavigate} />
      {#if layout.sidebarOpen}
        <IconButton icon={theme.scheme === 'dark' ? 'sun' : 'moon'} label={themeAction()}
          data-testid="theme-toggle" onclick={toggleTheme} />
      {/if}
      <IconButton
        icon="settings-2"
        label={t('shell.settings')}
        shortcut={layout.compact ? undefined : modShortcut(',')}
        keyshortcuts="{modKey}+,"
        class={router.settings ? 'on' : ''}
        aria-haspopup="dialog"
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
    padding: 0 8px 8px;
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
    height: max(var(--header-h), var(--hit));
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
    font-size: 15px;
    font-weight: 650;
    letter-spacing: -0.02em;
  }

  .actions {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 2px;
    margin: 8px 0 12px;
  }

  /* The only part that scrolls: the footer below is never pushed out or covered. */
  .topics {
    flex: 1;
    min-height: 0;
    margin: 12px -8px 0;
    padding: 0 8px 12px;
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
    gap: 10px;
    width: 100%;
    min-height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--fg-nav);
    font-weight: 450;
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
    color: var(--fg-nav);
  }

  .due {
    flex: none;
    min-width: 20px;
    padding: 0 6px;
    border-radius: var(--radius-sm);
    background: var(--surface-raised);
    color: var(--text-strong);
    font-size: var(--text-tiny);
    font-variant-numeric: tabular-nums;
    font-weight: var(--weight-medium);
    line-height: 18px;
    text-align: center;
  }

  .item.on {
    background: var(--selected);
    box-shadow: var(--selection-shadow);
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
    border-top: var(--border) solid var(--hairline);
  }

  .foot :global(.icon-btn.on) {
    background: var(--selected);
    box-shadow: var(--selection-shadow);
    color: var(--text);
  }

  @media (pointer: coarse), (max-width: 649px) {
    .item {
      min-height: var(--hit);
    }
  }

  @media (hover: hover) {
    .item:not(.on):hover {
      background: var(--hover);
      color: var(--text);
    }

  }

  @media (max-height: 480px) {
    .areas ul, .actions { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .hint { display: none; }
    .item { font-size: var(--text-meta); gap: 5px; padding: 0 4px; }
    .actions, .topics { margin-top: 2px; margin-bottom: 2px; }
  }
</style>
