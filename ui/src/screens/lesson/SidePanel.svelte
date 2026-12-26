<script lang="ts">
  // The panels beside the conversation: the topic's notes and the attempts of its task.
  import { describeAnswer } from '../../lib/data/answer'
  import { t } from '../../lib/i18n'
  import { Empty, Icon, Sheet } from '../../lib/ui'
  import type { LessonPage } from './lesson-page.svelte'
  import NotesPanel from './NotesPanel.svelte'
  import { saveNote } from './session'

  let { page }: { page: LessonPage } = $props()

  const thread = $derived(page.thread)
</script>

{#if thread}
  <NotesPanel
    bind:open={page.notesOpen}
    {thread}
    title={page.title}
    oninput={() => thread && saveNote(thread)}
    onclose={page.onNotesClosed}
    onattach={() => page.attach('notes')}
    onfind={thread.messages.length ? (phrase) => page.find.openWith(phrase) : undefined}
  />
{/if}

{#if thread && page.topic}
  <Sheet bind:open={page.attemptsOpen} title={t('lesson.attempts.title')} description={thread.session?.view.prompt ?? ''}>
    {#if thread.tried.length}
      <ol class="attempts" data-testid="attempts">
        {#each thread.tried as x, i (x.receipt.attempt_id)}
          {@const ok = x.receipt.correct === true}
          <li class:ok>
            <Icon name={ok ? 'check' : 'x'} />
            <span class="choice">{x.answer ? describeAnswer(x.answer, thread.session?.view.input, page.sceneOf) : t('lesson.attempts.item', { n: i + 1 })}</span>
            <span class="verdict">{ok ? t('lesson.attempts.correct') : t('lesson.attempts.wrong')}</span>
          </li>
        {/each}
      </ol>
    {:else}
      <Empty title={t('lesson.attempts.emptyTitle')} line={t('lesson.attempts.emptyLine')} />
    {/if}
    {#if (thread.session?.view.hints_used ?? 0) > 0}<p class="attempts-note">{t('lesson.attempts.hintUsed')}</p>{/if}
  </Sheet>
{/if}

<style>
  .attempts {
    display: flex;
    flex-direction: column;
  }

  .attempts li {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 40px;
    border-bottom: var(--border) solid var(--line);
    color: var(--danger);
  }

  .attempts li.ok {
    color: var(--success);
  }

  .attempts :global(.icon) {
    width: var(--icon);
    height: var(--icon);
  }

  .attempts .choice {
    flex: 1;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }

  .attempts .verdict {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .attempts-note {
    margin-top: var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
</style>
