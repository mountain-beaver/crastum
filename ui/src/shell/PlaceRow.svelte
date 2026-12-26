<script lang="ts">
  import type { Subject } from '../lib/bridge/places'
  import { t, tn } from '../lib/i18n'
  import { router } from '../lib/router/router.svelte'
  import { Icon, IconButton } from '../lib/ui'
  import { PLACE_ICON } from './place-icons'

  let { subject, folder, title, expanded, due = 0, days, ontoggle, onnavigate, onmove, onmenu }: {
    subject: Subject
    folder?: string
    title: string
    expanded: boolean
    due?: number
    days?: number | null
    ontoggle: () => void
    onnavigate: () => void
    onmove: (id: string) => void
    /** A folder's actions (edit, delete). */
    onmenu?: (anchor: HTMLButtonElement) => void
  } = $props()

  const area = $derived(folder ? 'folder' : 'subject')
  const active = $derived(router.area === area && router.tab === (folder ?? subject))
  let over = $state(false)

  function drag(e: DragEvent) {
    if (!e.dataTransfer?.types.includes('application/x-crastum-topic')) return
    e.preventDefault()
    over = true
  }
  function drop(e: DragEvent) {
    e.preventDefault()
    over = false
    const id = e.dataTransfer?.getData('application/x-crastum-topic')
    if (id) onmove(id)
  }
</script>

<div class:active class:over role="group" aria-label={title} ondragover={drag} ondragleave={() => over = false} ondrop={drop}>
  <button type="button" class="arrow" aria-label={t('shell.place.toggle', { title })} aria-expanded={expanded} onclick={ontoggle}>
    <Icon name={expanded ? 'chevron-down' : 'chevron-right'} />
  </button>
  <button type="button" class="link" class:folder={!!folder} aria-current={active ? 'page' : undefined}
    onclick={() => { router.go(area, folder ?? subject); onnavigate() }}>
    <Icon name={folder ? 'folder-closed' : PLACE_ICON[subject]} />
    <span class="truncate">{title}</span>
    {#if due}
      <small class="hot" aria-hidden="true">{due}</small>
      <span class="sr-only">{tn('shell.review.due', due)}</span>
    {:else if days != null && days >= 0}
      <small class:hot={days <= 3}>{days ? t('shell.place.days', { count: days }) : t('shell.place.today')}</small>
    {/if}
  </button>
  {#if onmenu}
    <IconButton icon="ellipsis" size="sm" label={t('shell.place.actions', { title })} aria-haspopup="menu" data-testid="place-row-menu"
      onclick={(e) => onmenu(e.currentTarget)} />
  {/if}
</div>

<style>
  div { display: flex; border-radius: var(--radius-md); }
  button { display: flex; align-items: center; min-height: max(34px, var(--hit)); border: 0; background: transparent; padding: 0; cursor: pointer; border-radius: inherit; }
  .arrow { justify-content: center; width: 28px; color: var(--text-muted); }
  .arrow :global(.icon) { width: 12px; }
  .link { flex: 1; min-width: 0; gap: 8px; padding-right: 10px; font-weight: var(--weight-medium); color: var(--fg-nav); }
  .link :global(.icon) { color: var(--subject); }
  .folder { font-weight: var(--weight-regular); font-size: 13px; }
  small { margin-left: auto; font-size: var(--text-meta); color: var(--text-muted); white-space: nowrap; }
  .hot { color: var(--warning); }
  .active { background: var(--selected); box-shadow: var(--selection-shadow); }
  @media (hover: hover) {
    div:not(.active):hover { background: var(--hover); }
    .arrow:hover { color: var(--text-strong); }
  }
  div.over { background: var(--subject-soft); }
  @media (pointer: coarse), (max-width: 649px) { .arrow { width: var(--hit); } }
</style>
