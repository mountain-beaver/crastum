<script lang="ts">
  // What the model popover holds: the providers on the left, their models with a search, and
  // the effort of the chosen model. A choice shows at once and is saved behind it.
  import { onDestroy, onMount, tick } from 'svelte'
  import { reasonOf, type Effort } from '../lib/bridge/tutor'
  import { modelName, isAlias, programName, shownModel } from '../lib/data/model-name'
  import { withPick, type Pick } from '../lib/data/model-pick'
  import { planText, subscriptions } from '../lib/data/subscriptions.svelte'
  import { tutor } from '../lib/data/tutor.svelte'
  import { kindName, reasonLine } from '../lib/data/tutor-text'
  import { demoStorage } from '../lib/demo/storage'
  import { t } from '../lib/i18n'
  import { Icon, IconButton, toast } from '../lib/ui'
  import { trapTab } from '../lib/ui/focus'
  import { isMod, modShortcut } from '../lib/ui/platform'
  import Kbd from '../lib/ui/Kbd.svelte'
  import { knownModels, rememberModels } from '../screens/settings/models/catalogue.svelte'
  import LimitList from '../screens/settings/models/LimitList.svelte'
  import ProviderMark from '../screens/settings/models/ProviderMark.svelte'
  import EffortControl from './EffortControl.svelte'
  import { digitOf, effortOf, favouriteKeys, favouritesOf, groupsOf, optionsOf, railTags, rowsOf, STATUS_KEY, type Choice, type ModelOption } from './model-switcher'

  interface Props {
    onclose: () => void
    onmanage: () => void
  }
  let { onclose, onmanage }: Props = $props()

  const storageKey = 'model-favourites'
  const FAV = 'favourites'
  const config = $derived(withPick(tutor.config, tutor.pending))
  const options = $derived(optionsOf(config, (p) => tutor.statusOf(p)))
  const rail = $derived([...options].sort((a, b) => a.label.localeCompare(b.label)))
  const tags = $derived(railTags(options))
  const active = $derived(config?.providers.find((p) => p.id === config.slots.cheap))
  /** The models held at opening: their rows stay where they are while the picker is open. */
  const held = new Map(tutor.config?.providers.map((p) => [p.id, p.model]))
  let starred = $state(favouriteKeys(demoStorage.getJson(storageKey)))
  const rows = $derived(rowsOf(options, knownModels(tutor.config?.providers ?? []), held, starred))
  const favourites = $derived(favouritesOf(rows, starred))
  let view = $state('')
  let query = $state('')
  const searching = $derived(query.trim() !== '')
  const groups = $derived(groupsOf(rows, view, query, kindName))
  let checking = $state<string>()
  let error = $state('')
  let root: HTMLDivElement
  let input: HTMLInputElement
  let list: HTMLDivElement
  let alive = true

  onDestroy(() => (alive = false))

  onMount(() => {
    void subscriptions.refresh()
    const current = rows.find((r) => r.active)
    view = current && favourites.some((f) => f.key === current.key) ? FAV : (current?.id ?? rail[0]?.id ?? FAV)
    void tick().then(() => {
      const row = list.querySelector<HTMLElement>('.selected .item')
      row?.scrollIntoView({ block: 'nearest' })
      // A keyboard that pops up would cover the list on a touch screen.
      if (!matchMedia('(pointer: coarse)').matches) input.focus()
      else (row ?? root.querySelector<HTMLElement>('.rail button'))?.focus({ preventScroll: true })
    })
  })

  function show(next: string) {
    query = ''
    view = next
    list.scrollTop = 0
  }

  const reportedOf = (id: string) => tutor.provider(id)?.reported_model
  /** The catalogue text sits inside a sentence elsewhere; a row starts with a capital. */
  const defaultName = $derived.by(() => {
    const text = t('settings.models.defaultModel')
    return text.charAt(0).toUpperCase() + text.slice(1)
  })
  const nameOf = (o: Choice) => subscriptions.modelName(o.kind, o.model) || o.name || modelName(reportedOf(o.id) ?? '') || defaultName

  /** The quiet second line, only where it says something the name does not. */
  function detail(o: Choice): string {
    if (o.status !== 'ready') return t(STATUS_KEY[o.status])
    if (view === FAV && !searching) return o.label
    if (!o.model) return t('shell.model.programPicks')
    return isAlias(o.model) ? t('shell.model.newest') : ''
  }

  async function save(pick: Pick) {
    try {
      await tutor.choose(pick)
      const p = tutor.provider(pick.provider_id)
      if (!p || (alive && p.efforts?.length)) return
      onclose()
      // A provider that cannot answer yet says so on the trigger instead.
      if (pick.effort === undefined && tutor.statusOf(p) === 'ready') toast.show(t('shell.model.switched', { name: shownModel(p.model, p.reported_model) || p.label }))
    } catch (e) {
      // The settings were read again: the old choice is back on the trigger.
      onclose()
      toast.show(reasonLine(reasonOf(e)), { tone: 'alert' })
    }
  }

  /** `confirm` (Enter) closes at once; else the picker stays while the effort can be set. */
  function choose(row: Choice, confirm = false) {
    const target = config?.providers.find((p) => p.id === row.id)
    if (!target || !tutor.port || checking) return
    const model = row.model === target.model ? undefined : row.model || null
    if (model === undefined && active?.id === row.id) {
      if (confirm || !target.efforts?.length) onclose()
      return
    }
    if (confirm) onclose()
    void save({ provider_id: row.id, model })
  }

  function effort(level: Effort | null) {
    if (active) void save({ provider_id: active.id, effort: level })
  }

  async function star(row: Choice, origin: HTMLButtonElement) {
    starred = starred.includes(row.key) ? starred.filter((k) => k !== row.key) : [...starred, row.key]
    if (!demoStorage.setJson(storageKey, starred)) toast.show(t('tutor.picker.unsaved'), { tone: 'alert' })
    await tick()
    if (!origin.isConnected) input.focus()
  }

  async function check(o: Pick['provider_id']) {
    const p = tutor.provider(o)
    if (!tutor.port || !p || checking || tutor.pending) return
    checking = o
    error = ''
    try {
      const result = await tutor.port.test({ id: o })
      tutor.noteTest(o, result.code)
      if (result.code !== 'ok') error = reasonLine(result.code)
      rememberModels(p, result.code === 'ok' ? result.models : undefined)
    } catch (e) {
      const code = reasonOf(e)
      error = reasonLine(code)
      tutor.noteTest(o, code)
    } finally {
      checking = undefined
    }
  }

  const all = (selector: string) => [...root.querySelectorAll<HTMLButtonElement>(selector)]

  /** Arrows inside one column; returns whether the key was used. */
  function walk(items: HTMLButtonElement[], i: number, key: string): boolean {
    const to = key === 'ArrowDown' ? i + 1 : key === 'ArrowUp' ? (i < 0 ? -1 : i - 1) : key === 'Home' && i >= 0 ? 0 : key === 'End' && i >= 0 ? -1 : null
    if (to === null) return false
    items[(to + items.length) % items.length]?.focus()
    return true
  }

  function move(e: KeyboardEvent): boolean {
    const items = all('.item')
    const at = items.indexOf(e.target as HTMLButtonElement)
    const inRail = all('.rail button')
    const side = inRail.indexOf(e.target as HTMLButtonElement)
    if (e.target === input) {
      if (e.key !== 'Enter') return walk(items, -1, e.key)
      items[0]?.dataset.key && choose(rows.find((r) => r.key === items[0].dataset.key)!, true)
      return true
    }
    if (side >= 0) {
      if (e.key !== 'ArrowRight') return walk(inRail, side, e.key)
      ;(items[0] ?? input).focus()
      return true
    }
    if (at < 0) return false
    const row = rows.find((r) => r.key === items[at].dataset.key)
    if (e.key === 'Enter' && row) choose(row, true)
    else if (e.key === 'ArrowRight') items[at].parentElement?.querySelector<HTMLButtonElement>('.star')?.focus()
    else if (e.key === 'ArrowLeft') root.querySelector<HTMLButtonElement>('.rail [aria-pressed="true"]')?.focus()
    else if (e.key === 'ArrowUp' && at === 0) input.focus()
    else return walk(items, at, e.key)
    return true
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.isComposing) return
    if (e.key === 'Tab') {
      e.stopPropagation()
      return trapTab(root, e)
    }
    const n = isMod(e) ? digitOf(e.code) : 0
    if (e.key === 'Escape') onclose()
    else if (n) favourites[n - 1] && choose(favourites[n - 1])
    else if (e.ctrlKey || e.metaKey || e.altKey || !move(e)) return
    e.preventDefault()
    e.stopPropagation()
  }
</script>

{#snippet starIcon()}
  <svg class="star-icon" aria-hidden="true" viewBox="0 0 24 24">
    <path d="M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9Z" />
  </svg>
{/snippet}

{#snippet option(o: Choice)}
  {@const hint = favourites.findIndex((f) => f.key === o.key) + 1}
  {@const second = detail(o)}
  <div class="row" class:selected={o.active}>
    <button class="item" type="button" aria-pressed={o.active} data-testid="model-option" data-id={o.id}
      data-model={o.model} data-key={o.key} aria-keyshortcuts={hint && hint < 10 ? modShortcut(String(hint)) : undefined}
      onclick={() => choose(o)}>
      {#if searching || view === FAV}<ProviderMark kind={o.kind} label={o.label} />{/if}
      <span class="words">
        <span class="name">{nameOf(o)}</span>
        {#if second}<small class:warn={o.status !== 'ready'}>{second}</small>{/if}
      </span>
      {#if hint && hint < 10}<span class="key" aria-hidden="true"><Kbd keys={['mod', String(hint)]} plain /></span>{/if}
      <span class="mark" aria-hidden="true">
        {#if o.active && tutor.pending}<span class="busy"></span>{:else if o.active}<Icon name="check" />{/if}
      </span>
    </button>
    <button type="button" class="star" aria-label={t('tutor.picker.star', { name: `${o.label} · ${nameOf(o)}` })}
      aria-pressed={starred.includes(o.key)} onclick={(e) => void star(o, e.currentTarget)}
      onkeydown={(e) => { if (e.key === 'ArrowLeft') e.currentTarget.parentElement?.querySelector('button')?.focus() }}>
      {@render starIcon()}
    </button>
  </div>
{/snippet}

{#snippet heading(p: { id: string; label: string; kind: ModelOption['kind'] })}
  {@const own = tutor.provider(p.id)?.has_key ? undefined : subscriptions.of(p.kind)}
  {@const plan = planText(p.kind, own?.plan)}
  <div class="head">
    <h3>{p.label}{#if p.label !== kindName(p.kind)}<span>{` · ${kindName(p.kind)}`}</span>{/if}{#if plan}<span data-testid="plan">{` · ${plan}`}</span>{/if}</h3>
    {#if !p.kind.endsWith('_cli')}
      <IconButton icon="refresh-cw" size="sm" label={t('settings.detected.refresh') + ' · ' + p.label}
        aria-busy={checking === p.id} aria-disabled={!!checking || !!tutor.pending} onclick={() => void check(p.id)} />
    {/if}
  </div>
  {#if own?.limits.length && !searching}<div class="limits"><LimitList limits={own.limits} short /></div>{/if}
  {#if checking === p.id}<p role="status">{t('settings.provider.testing')}</p>{/if}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div bind:this={root} class="picker" {onkeydown}>
  <div class="rail" role="group" aria-label={t('tutor.picker.providers')}>
    <button type="button" aria-label={t('tutor.picker.fav')} title={t('tutor.picker.fav')} aria-pressed={!searching && view === FAV} onclick={() => show(FAV)}>
      {@render starIcon()}
    </button>
    {#each rail as o (o.id)}
      <button type="button" aria-label={o.label} title={o.label} aria-pressed={!searching && view === o.id} onclick={() => show(o.id)}>
        <ProviderMark kind={o.kind} label={o.label} />
        {#if tags.has(o.id)}<span class="tag" aria-hidden="true">{tags.get(o.id)}</span>{/if}
        {#if o.status !== 'ready'}<span class="flag" aria-hidden="true"></span>{/if}
      </button>
    {/each}
    <button type="button" class="manage" data-testid="model-manage" aria-label={t('shell.model.manage')} title={t('shell.model.manage')} onclick={onmanage}>
      <Icon name="plus" />
    </button>
  </div>

  <div class="main">
    <div class="search">
      <Icon name="search" />
      <input bind:this={input} bind:value={query} aria-label={t('tutor.picker.find')} placeholder={t('tutor.picker.find')}
        autocomplete="off" spellcheck="false" oninput={() => (list.scrollTop = 0)} />
      <IconButton icon="x" size="sm" label={t('common.sheet.close')} tip={false} onclick={onclose} />
    </div>

    <div class="list" bind:this={list} aria-busy={!!tutor.pending}>
      {#if searching}
        {#each groups as g (g.id)}
          {@render heading(g)}
          {#each g.rows as o (o.key)}{@render option(o)}{/each}
        {:else}
          <p role="status">{t('tutor.picker.none')}</p>
        {/each}
      {:else if view === FAV}
        <div class="head"><h3>{t('tutor.picker.fav')}</h3></div>
        {#each favourites as o (o.key)}{@render option(o)}{:else}<p>{t('tutor.picker.empty')}</p>{/each}
      {:else}
        {#each groups as g (g.id)}
          {@render heading(g)}
          {#each g.rows as o (o.key)}{@render option(o)}{/each}
        {/each}
      {/if}
      {#if error}<p class="warn" role="alert">{error}</p>{/if}
    </div>

    {#if active?.efforts?.length}
      <EffortControl efforts={active.efforts} value={effortOf(active)} fallback={active.default_effort} saving={!!tutor.pending}
        model={shownModel(active.model, active.reported_model) || programName(active.label)} onpick={effort} onconfirm={onclose} />
    {/if}
  </div>
</div>

<style>
  .picker {
    display: grid;
    grid-template-columns: 56px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    height: 100%;
  }
  .rail {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-2) 6px;
    overflow-y: auto;
    overscroll-behavior: contain;
    background: var(--bg-sidebar);
    scrollbar-width: none;
  }
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  button {
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-strong);
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      opacity var(--fade-fast) var(--ease-out);
  }
  .rail button {
    position: relative;
    display: grid;
    flex: none;
    place-items: center;
    width: 100%;
    height: max(40px, var(--hit));
    padding: 0;
    color: var(--text-muted);
  }
  .rail [aria-pressed='true'] {
    background: var(--selected);
    box-shadow: var(--selection-shadow);
    color: var(--text-strong);
  }
  .rail .manage {
    margin-top: auto;
  }
  .tag {
    position: absolute;
    right: 3px;
    bottom: 3px;
    padding: 0 3px;
    border-radius: var(--radius-xs);
    background: var(--surface-raised);
    color: var(--text);
    font-size: var(--text-tiny);
    font-weight: var(--weight-semibold);
    line-height: 12px;
  }
  .flag {
    position: absolute;
    top: 8px;
    right: 8px;
    width: 6px;
    height: 6px;
    border-radius: var(--radius-pill);
    background: var(--warning);
  }
  .search {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: var(--space-2) var(--space-2) 0;
    padding: 0 var(--space-1) 0 var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text-muted);
  }
  .search :global(.icon) {
    flex: none;
    width: var(--icon-sm);
    height: var(--icon-sm);
  }
  .search:focus-within {
    box-shadow: inset 0 0 0 var(--border) var(--control-border);
  }
  input {
    flex: 1;
    min-width: 0;
    min-height: max(36px, var(--hit));
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text-strong);
    font-size: var(--text-nav);
  }
  input:focus-visible {
    outline: none;
  }
  input::placeholder {
    color: var(--text-muted);
  }
  .list {
    flex: 1;
    min-height: 0;
    padding: var(--space-1) var(--space-2) var(--space-2);
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
  }
  .limits {
    padding: 0 var(--space-2) var(--space-2);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    min-height: 32px;
    padding-inline-start: var(--space-2);
  }
  h3,
  p {
    margin: 0;
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
    overflow-wrap: anywhere;
  }
  h3 span,
  p {
    font-weight: var(--weight-regular);
  }
  p {
    padding: var(--space-2);
  }
  .warn {
    color: var(--warning);
  }
  .row {
    display: flex;
    align-items: center;
    border-radius: var(--radius-md);
    transition: background-color var(--dur-fast) var(--ease-out);
  }
  .row + .row {
    margin-top: 2px;
  }
  .selected {
    background: var(--selected);
    box-shadow: var(--selection-shadow);
  }
  .item {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    min-height: max(40px, var(--hit));
    padding: 4px 0 4px var(--space-2);
    text-align: left;
  }
  .words {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .name {
    display: block;
    font-size: var(--text-nav);
  }
  small {
    display: block;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
  .key {
    flex: none;
    font-size: var(--text-tiny);
    white-space: nowrap;
  }
  .mark {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--icon);
    color: var(--accent-text);
  }
  .busy {
    width: 7px;
    height: 7px;
    border-radius: var(--radius-pill);
    background: var(--accent);
    animation: pulse var(--dur-pulse) var(--ease-move) infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.25;
    }
  }
  .star {
    display: grid;
    flex: none;
    place-items: center;
    width: max(32px, var(--hit));
    height: max(32px, var(--hit));
    padding: 0;
    color: var(--text-muted);
  }
  .star-icon {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linejoin: round;
  }
  .star[aria-pressed='true'] .star-icon {
    fill: var(--flare);
    stroke: var(--flare);
  }
  button:focus-visible {
    outline-offset: -2px;
  }
  @media (hover: hover) {
    .rail button:hover,
    .row:not(.selected):hover {
      background: var(--hover);
    }
    .rail button:hover {
      color: var(--text-strong);
    }
    /* An empty star waits for the pointer or the keys, so the names stay calm. */
    .row:not(:hover):not(:focus-within) .star[aria-pressed='false'] {
      opacity: 0;
    }
  }
  @media (max-width: 649px) {
    input {
      font-size: 16px;
    }
  }
</style>
