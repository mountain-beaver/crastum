<script lang="ts">
  // The folders of a subject. A topic dragged onto a card moves into that folder.
  import type { Folder } from '../../lib/bridge/places'
  import type { ThreadSummary } from '../../lib/bridge/wire'
  import { daysLeft, places } from '../../lib/data/places.svelte'
  import { data } from '../../lib/data/app.svelte'
  import { t, tn } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Icon } from '../../lib/ui'

  let { folders }: { folders: { folder: Folder; topics: ThreadSummary[] }[] } = $props()

  let over = $state<string | null>(null)

  function drag(e: DragEvent, id: string) {
    if (!e.dataTransfer?.types.includes('application/x-crastum-topic')) return
    e.preventDefault()
    over = id
  }
  function drop(e: DragEvent, folder: Folder) {
    e.preventDefault()
    over = null
    const id = e.dataTransfer?.getData('application/x-crastum-topic')
    if (id) void places.move(id, folder.subject, folder.id)
  }
</script>

<ul class="cards">
  {#each folders as { folder, topics } (folder.id)}
    {@const days = daysLeft(folder.test_date, data.now)}
    <li>
      <button type="button" class="card" class:over={over === folder.id} data-testid="folder-card"
        onclick={() => router.go('folder', folder.id)} ondragover={(e) => drag(e, folder.id)} ondragleave={() => (over = null)} ondrop={(e) => drop(e, folder)}>
        <span class="top">
          <Icon name="folder-closed" />
          {#if days !== null && days >= 0}
            <small class:hot={days <= 3}>{days ? t('shell.place.days', { count: days }) : t('shell.place.today')}</small>
          {/if}
        </span>
        <strong>{folder.name}</strong>
        <small>{tn('shell.place.topicCount', topics.length)}</small>
      </button>
    </li>
  {/each}
</ul>

<style>
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 200px), 1fr)); gap: var(--space-3); }
  .card { display: grid; gap: var(--space-2); width: 100%; height: 100%; padding: var(--space-4); border: var(--border) solid var(--line-strong); border-radius: var(--radius-md); background: var(--surface-raised); color: var(--text); text-align: left; cursor: pointer; }
  .card.over { background: var(--subject-soft); border-color: var(--subject); }
  .top { display: flex; justify-content: space-between; color: var(--subject); }
  strong { overflow-wrap: anywhere; }
  small { color: var(--text-muted); font-size: var(--text-meta); }
  .hot { color: var(--warning); }
  @media (hover: hover) {
    .card:hover { border-color: var(--subject); }
  }
</style>
