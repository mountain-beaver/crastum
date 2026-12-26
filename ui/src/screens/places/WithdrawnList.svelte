<script lang="ts">
  // Tasks taken out of the review for this place: folded by default, with a quiet button to put each back.
  import { tick } from 'svelte'
  import type { TaskRef, WithdrawnTask } from '../../lib/bridge/places'
  import { places } from '../../lib/data/places.svelte'
  import { knownTitle } from '../../lib/data/topic-title'
  import { t } from '../../lib/i18n'
  import { Button, Icon } from '../../lib/ui'
  import { focusAfterRestore, shortPrompt } from './place-view'

  interface Props {
    tasks: WithdrawnTask[]
    onrestore?: (ref: TaskRef) => Promise<boolean>
  }

  let { tasks, onrestore = (ref) => places.restoreTask(ref) }: Props = $props()

  const uid = $props.id()
  let summaryEl: HTMLElement | undefined = $state()
  let listEl: HTMLUListElement | undefined = $state()
  let busy = $state<string | null>(null)

  async function restore(task: WithdrawnTask, index: number) {
    const key = `${task.pack_id}/${task.task_id}`
    if (busy) return
    busy = key
    const ok = await onrestore({ pack_id: task.pack_id, task_id: task.task_id })
    busy = null
    if (!ok) return
    await tick()
    focusAfterRestore(listEl, summaryEl, index)
  }
</script>

<details class="withdrawn" data-testid="withdrawn">
  <summary bind:this={summaryEl} id="{uid}-title">
    {t('shell.withdrawn.title')} · {tasks.length}
    <span class="chevron" aria-hidden="true"><Icon name="chevron-down" /></span>
  </summary>
  <ul bind:this={listEl} aria-labelledby="{uid}-title">
    {#each tasks as task, i (`${task.pack_id}/${task.task_id}`)}
      {@const key = `${task.pack_id}/${task.task_id}`}
      {@const prompt = shortPrompt(task.prompt)}
      <li data-testid="withdrawn-row">
        <div class="info">
          <b>{knownTitle(task.title)}</b>
          {#if prompt}<p class="prompt">{prompt}</p>{/if}
          {#if task.reason}<small class="reason" data-testid="withdrawn-reason">{t(`practice.task.why.${task.reason}`)}</small>{/if}
        </div>
        <Button variant="quiet" size="sm" data-testid="withdrawn-restore" disabled={busy === key} onclick={() => void restore(task, i)}>
          {t('practice.task.restore')}
        </Button>
      </li>
    {/each}
  </ul>
</details>

<style>
  .withdrawn {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  summary {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: var(--control-h-sm);
    border-radius: var(--radius-md);
    list-style: none;
    cursor: pointer;
  }

  summary::-webkit-details-marker {
    display: none;
  }

  @media (hover: hover) {
    summary:hover {
      color: var(--text-strong);
    }
  }

  .chevron {
    display: inline-flex;
    transition: transform var(--dur-panel) var(--ease-spring);
  }

  [open] .chevron {
    transform: rotate(180deg);
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: var(--space-2) 0 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    min-height: var(--hit);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text);
  }

  .info {
    display: grid;
    flex: 1 1 12rem;
    gap: 2px;
    min-width: 0;
  }

  b {
    font-weight: var(--weight-medium);
    overflow-wrap: anywhere;
  }

  .prompt {
    margin: 0;
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-meta);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .reason {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
</style>
