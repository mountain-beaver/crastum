<script lang="ts">
  // The topics of a place: open one, drag it onto a folder, or move it with the menu (the same
  // from the keyboard). A placed lesson opens as its page.
  import type { ThreadSummary } from '../../lib/bridge/wire'
  import { places, threadName } from '../../lib/data/places.svelte'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { IconButton } from '../../lib/ui'
  import Menu from '../../lib/ui/Menu.svelte'
  import { moveTargets } from '../../shell/move-targets'

  let { topics }: { topics: ThreadSummary[] } = $props()

  let menu: { topic: ThreadSummary; anchor: HTMLButtonElement } | null = $state.raw(null)

  function close(returnFocus: boolean) {
    const anchor = menu?.anchor
    menu = null
    if (returnFocus) anchor?.focus({ preventScroll: true })
  }

  async function move(id: string, subject: Parameters<typeof places.move>[1], folder: string | null) {
    close(false)
    if (!(await places.move(id, subject, folder))) return
    // The row may have left the page: the heading takes the focus it had.
    document.querySelector<HTMLElement>('#main h1[data-page-heading]')?.focus({ preventScroll: true })
  }
</script>

<ul class="topics">
  {#each topics as topic (topic.id)}
    {@const title = threadName(topic)}
    <li data-testid="place-topic">
      <button type="button" class="open" draggable={!!places.port} ondragstart={(e) => e.dataTransfer?.setData('application/x-crastum-topic', topic.id)}
        onclick={() => router.openThread(topic.id)}>{title}</button>
      {#if places.port}
        <IconButton icon="ellipsis" size="sm" label={t('shell.place.moveTopic', { title })} aria-haspopup="menu"
          aria-expanded={menu?.topic.id === topic.id} data-testid="place-topic-menu"
          onclick={(e) => { menu = menu?.topic.id === topic.id ? null : { topic, anchor: e.currentTarget } }} />
      {/if}
    </li>
  {/each}
</ul>
{#if menu}
  {@const topic = menu.topic}
  <Menu anchor={menu.anchor} label={t('shell.place.move')} items={moveTargets((subject, folder) => void move(topic.id, subject, folder), topic)} onclose={close} />
{/if}

<style>
  .topics { display: flex; flex-direction: column; gap: 2px; }
  li { display: flex; align-items: center; gap: var(--space-2); border-bottom: var(--border) solid var(--hairline); }
  .open { flex: 1; min-width: 0; min-height: var(--hit); padding: var(--space-2) 0; border: 0; background: transparent; color: var(--text); text-align: left; overflow-wrap: anywhere; cursor: pointer; }
  @media (hover: hover) {
    .open:hover { color: var(--text-strong); }
  }
</style>
