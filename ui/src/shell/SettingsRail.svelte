<script lang="ts">
  // The sidebar of Settings on wide windows: Back, a filter over every setting ("/"), and the
  // sections with a live mark where there is a state to show.
  import { data } from '../lib/data/app.svelte'
  import { sync } from '../lib/data/sync.svelte'
  import { tutor } from '../lib/data/tutor.svelte'
  import { t, tn } from '../lib/i18n'
  import Icon from '../lib/icons/Icon.svelte'
  import { router } from '../lib/router/router.svelte'
  import { IconButton, Kbd } from '../lib/ui'
  import { isApple, modShortcut } from '../lib/ui/platform'
  import { facts } from '../screens/settings/facts.svelte'
  import { find } from '../screens/settings/find.svelte'
  import { findSettings } from '../screens/settings/search-index'
  import { SECTIONS, sectionOf } from '../screens/settings/sections'
  import StatusDot from '../screens/settings/StatusDot.svelte'
  import { storage } from '../screens/settings/storage.svelte'
  import { markLabel, modelMark, syncMark } from '../screens/settings/summary'
  import { layout } from './layout.svelte'

  interface Props {
    ontoggle: () => void
  }

  let { ontoggle }: Props = $props()

  let field: HTMLInputElement | undefined = $state()
  let list: HTMLElement | undefined = $state()

  const current = $derived(sectionOf(router.tab).id)
  const found = $derived(findSettings(find.query, { web: data.host === 'web', touch: matchMedia('(pointer: coarse)').matches }))
  const marks = $derived({
    models: modelMark(tutor.statusOf()),
    data: syncMark(sync.status, !!data.failure || storage.status !== 'saved' || facts.syncFailed),
  })
  const modKey = isApple ? 'Meta' : 'Control'

  // Leaving Settings leaves no filter behind.
  $effect(() => () => {
    find.query = ''
  })

  const results = () => [...(list?.querySelectorAll<HTMLElement>('[data-testid="rail-result"]') ?? [])]

  function onfieldkey(e: KeyboardEvent) {
    if (e.isComposing) return
    if (e.key === 'Escape' && find.query) {
      e.preventDefault()
      find.query = ''
    } else if (e.key === 'ArrowDown' && found.length) {
      e.preventDefault()
      results()[0]?.focus()
    } else if (e.key === 'Enter' && found.length) {
      e.preventDefault()
      find.open(found[0])
    }
  }

  function onresultkey(e: KeyboardEvent, i: number) {
    if (e.key === 'Escape') {
      e.preventDefault()
      find.query = ''
      field?.focus()
      return
    }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
    e.preventDefault()
    const rows = results()
    if (e.key === 'ArrowUp' && i === 0) field?.focus()
    else rows[Math.min(rows.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1))]?.focus()
  }

  // "/" goes to the filter from anywhere that is not a field.
  function onwindowkey(e: KeyboardEvent) {
    if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return
    if (e.key !== '/' && e.code !== 'Slash') return
    if (!layout.sidebarOpen || document.querySelector('dialog[open]')) return
    const at = document.activeElement
    if (at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement || at instanceof HTMLSelectElement) return
    e.preventDefault()
    field?.focus()
  }
</script>

<svelte:window onkeydown={onwindowkey} />

<div class="rail" data-testid="settings-rail">
  <div class="top">
    <button type="button" class="back" data-testid="settings-back" aria-keyshortcuts="Escape" onclick={() => router.closeSettings()}>
      <Icon name="arrow-left" />
      <span>{t('settings.rail.back')}</span>
      <span class="badge" aria-hidden="true"><Kbd keys={['escape']} /></span>
    </button>
    <IconButton
      icon="panel-left"
      label={t('shell.sidebar.hide')}
      shortcut={modShortcut('B')}
      keyshortcuts="{modKey}+B"
      data-sidebar-toggle
      data-testid="settings-rail-toggle"
      onclick={ontoggle}
    />
  </div>

  <div class="find">
    <Icon name="search" />
    <input
      bind:this={field}
      bind:value={find.query}
      type="search"
      autocomplete="off"
      spellcheck="false"
      aria-label={t('settings.rail.filter')}
      aria-keyshortcuts="/"
      placeholder={t('settings.rail.filter')}
      data-testid="settings-filter"
      onkeydown={onfieldkey}
    />
    {#if !find.query}<span aria-hidden="true"><Kbd keys={['/']} /></span>{/if}
  </div>
  <p class="sr-only" role="status">{find.query.trim() ? tn('settings.rail.results', found.length) : ''}</p>

  <nav aria-label={t('settings.tabs')} bind:this={list}>
    {#if find.query.trim()}
      {#if found.length}
        <ul>
          {#each found as s, i (s.id)}
            <li>
              <button type="button" class="item result" data-testid="rail-result" data-id={s.id} onclick={() => find.open(s)} onkeydown={(e) => onresultkey(e, i)}>
                <span class="label">{s.label}</span>
                <span class="place">{s.place}</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="none">{t('settings.rail.none')}</p>
      {/if}
    {:else}
      <ul>
        {#each SECTIONS as s (s.id)}
          {@const mark = s.id === 'models' || s.id === 'data' ? marks[s.id] : null}
          <li>
            <button
              type="button"
              class="item"
              class:on={current === s.id}
              aria-current={current === s.id ? 'page' : undefined}
              data-testid="settings-nav-{s.id}"
              onclick={() => router.setTab(s.id)}
            >
              <Icon name={s.icon} />
              <span class="label">{t(s.title)}</span>
              {#if mark}<StatusDot tone={mark} label={markLabel(mark, s.id === 'data' ? 'data' : 'models')} />{/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </nav>
</div>

<style>
  .rail {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    animation: rail-in var(--dur-base) var(--ease-out);
  }

  @keyframes rail-in {
    from {
      opacity: 0;
      transform: translateX(8px);
    }
  }

  @keyframes rail-fade {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .rail {
      animation: rail-fade var(--fade-base) var(--ease-out);
    }
  }

  .top {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    height: var(--header-h);
  }

  .back {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--hit);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
    cursor: pointer;
  }

  .badge {
    display: inline-flex;
  }

  .find {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--control-h);
    margin: var(--space-1) 0 var(--space-3);
    padding: 0 var(--space-2);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-muted);
  }

  .find:focus-within {
    border-color: var(--focus-ring);
    outline: var(--focus-width) solid var(--focus-ring);
  }

  input {
    flex: 1;
    width: 0;
    min-width: 0;
    min-height: calc(var(--control-h) - 2px);
    border: 0;
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
  }

  input:focus-visible {
    outline: none;
  }

  input::placeholder {
    color: var(--text-muted);
  }

  nav {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  ul {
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
    padding: var(--space-1) 10px;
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

  .item:focus-visible {
    outline-offset: -2px;
  }

  .item :global(.icon) {
    color: var(--text-muted);
  }

  .item.on {
    background: var(--selected);
    color: var(--text-strong);
    font-weight: var(--weight-medium);
  }

  .item.on :global(.icon) {
    color: var(--text);
  }

  .label {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .result {
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
  }

  .place {
    color: var(--text-muted);
    font-size: var(--text-tiny);
  }

  .none {
    padding: var(--space-2) 10px;
    color: var(--text-muted);
    font-size: var(--text-nav);
  }

  @media (pointer: coarse) {
    .item {
      min-height: var(--hit);
    }

    input {
      font-size: 16px;
    }
  }

  @media (hover: hover) {
    .back:hover {
      background: var(--hover);
    }

    .item:not(.on):hover {
      background: var(--hover);
      color: var(--text);
    }
  }
</style>
