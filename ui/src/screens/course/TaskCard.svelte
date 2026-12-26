<script lang="ts">
  // One task of a lesson. A wrong answer gets the explanation of its own mistake and stays in the
  // field; after the right one the core's receipt decides what is said and when it comes back.
  import { tick } from 'svelte'
  import type { Answer } from '../../lib/bridge/wire'
  import { describeAnswer } from '../../lib/data/answer'
  import { otherOf } from '../../lib/data/task-text'
  import { t } from '../../lib/i18n'
  import { Button, Icon } from '../../lib/ui'
  import AnswerInput from '../lesson/AnswerInput.svelte'
  import HelpPanel from '../lesson/HelpPanel.svelte'
  import type { CourseTask } from './tasks.svelte'

  let { task, n, total }: { task: CourseTask; n: number; total: number } = $props()
  const uid = $props.id()

  const view = $derived(task.view)
  const session = $derived(task.session?.view)
  const choice = $derived(view?.input.kind === 'choice')
  const how = $derived(t(otherOf(view) === 'example' ? 'common.return.example' : 'common.return.numbers'))
  const wrong = $derived(!task.finished && task.receipt?.correct === false)
  /** The option that was just refused, marked until another one is picked. */
  const refused = $derived(wrong && task.given?.kind === 'choice' && 'key' in task.given ? task.given.key : null)
  const chosen = $derived(task.solved && task.given?.kind === 'choice' && 'key' in task.given ? task.given.key : null)

  const result = $derived.by(() => {
    if (!task.finished || !session) return ''
    if (session.outcome === 'solution_viewed') return t('course.result.solution', { how })
    if (session.attempts > 1) return t('course.result.again', { how })
    if (session.hints_used > 0) return t('course.result.help', { how })
    return t('course.result.first')
  })

  let field: HTMLInputElement | undefined = $state()
  let verdict: HTMLElement | undefined = $state()

  async function check() {
    if (task.busy || task.finished) return
    await task.submit()
    await tick()
    // The button is gone after a right answer; after a wrong one the learner goes on typing.
    if (task.finished) verdict?.focus({ preventScroll: true })
    else field?.focus({ preventScroll: true })
    verdict?.scrollIntoView({ block: 'nearest' })
  }

  /** "b = 1" stays on one line. */
  const glued = (text: string) => text.replaceAll(' = ', '\u00a0=\u00a0')
  const readable = (a: Answer) => describeAnswer(a, view?.input)
</script>

{#if view}
  <section class="task" class:choice id="task-{task.id}" tabindex="-1" aria-labelledby="{uid}-title" data-testid="course-task" data-task={task.id} data-state={task.finished ? 'done' : wrong ? 'wrong' : 'open'}>
    <header>
      <h3 id="{uid}-title">{view.title}</h3>
      <span aria-label={t('course.task', { n, total })}>{n}/{total}</span>
    </header>
    <p class="prompt" id="{uid}-prompt">{glued(view.prompt)}</p>

    {#if !task.finished || task.given}
      <div class="answer">
        <AnswerInput
          spec={view.input}
          draft={task.draft}
          chipState={(key) => (key === chosen ? 'correct' : key === refused && task.draft.key === key ? 'wrong' : 'idle')}
          settled={task.finished}
          disabled={task.busy}
          invalid={!!task.error}
          labelledby="{uid}-prompt"
          describedby="{uid}-said"
          placeholder={t(view.input.kind === 'expression' ? 'course.task.expression' : 'course.task.answer')}
          enterkeyhint="done"
          near={task.near}
          onsubmit={() => void check()}
          oninput={() => {
            task.error = null
            task.near = null
            task.unchanged = false
          }}
          bind:field
        />
        {#if !task.finished}
          <Button variant="primary" aria-disabled={task.busy ? 'true' : undefined} data-testid="course-check" onclick={() => void check()}>{t('lesson.task.check')}</Button>
        {/if}
      </div>
    {/if}

    <div class="said" id="{uid}-said" role="status" tabindex="-1" bind:this={verdict} data-testid="course-said">
      {#if task.error}
        <p class="bad"><Icon name="circle-alert" /><span>{task.error()}</span></p>
      {:else if task.unchanged}
        <p><Icon name="info" /><span>{t('course.task.unchanged')}</span></p>
      {:else if result}
        <p class="good"><Icon name={session?.outcome === 'solution_viewed' ? 'book-open' : 'check'} /><span>{result}</span></p>
      {:else if wrong}
        {#key task.attempts}
          <p class="bad"><Icon name="x" /><span><strong>{t('course.task.wrong')}</strong> {task.wrongLine}</span></p>
        {/key}
      {/if}
    </div>

    <HelpPanel
      help={session?.help ?? []}
      nextHint={task.finished ? null : (session?.next_hint ?? (session ? null : 'principle'))}
      offered={!!session?.solution_offered && !task.finished}
      busy={task.busy}
      onhint={() => void task.hint()}
      onoffer={() => void task.offer()}
      onconfirm={() => void task.confirm()}
      ondecline={() => void task.decline()}
      renderAnswer={readable}
    />
  </section>
{/if}

<style>
  .task {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin-inline: calc(-1 * var(--space-6));
    padding: var(--space-6);
    border-radius: 20px;
    background: var(--surface);
    scroll-margin-top: var(--space-4);
  }

  .task + :global(.task) {
    margin-top: var(--space-4);
  }

  .task:focus-visible,
  .said:focus-visible {
    outline: none;
  }

  header {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
    color: var(--text-muted);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
  }

  h3 {
    font-size: inherit;
    font-weight: var(--weight-medium);
  }

  .prompt {
    color: var(--text-strong);
    font-size: 17px;
    font-weight: var(--weight-medium);
    line-height: 1.5;
    white-space: pre-line;
    overflow-wrap: anywhere;
    text-wrap: pretty;
  }

  .answer {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--space-3);
  }

  .answer :global(.field) {
    flex: 1 1 180px;
  }

  .answer :global(.field input) {
    min-height: 42px;
    border-color: transparent;
    background: var(--surface-raised);
    font-size: 17px;
  }

  .answer :global(.btn) {
    min-height: 42px;
  }

  .answer :global(.aside) {
    flex: 1 0 100%;
    order: 1;
    margin-top: calc(-1 * var(--space-1));
  }

  /* Options are sentences here: one under another, each as wide as the card. */
  .choice .answer {
    flex-direction: column;
  }

  .answer :global(.choices) {
    flex-direction: column;
    align-self: stretch;
  }

  .answer :global(.choices .chip) {
    justify-content: flex-start;
    min-height: 44px;
    padding: 9px 14px;
    border-color: transparent;
    border-radius: 10px;
    background: var(--surface-raised);
    font-size: 15px;
    line-height: 1.45;
    text-align: start;
    white-space: normal;
  }

  .answer :global(.choices .chip.selected) {
    background: var(--pressed);
    color: var(--text-strong);
  }

  .answer :global(.choices .chip.settled) {
    background: transparent;
  }

  .said:empty {
    display: none;
  }

  .said p {
    display: grid;
    grid-template-columns: 18px 1fr;
    gap: var(--space-2);
    color: var(--text);
    font-size: 15px;
    line-height: 1.55;
    animation: appear var(--fade-panel) var(--ease-out);
  }

  .said strong {
    color: var(--text-strong);
    font-weight: var(--weight-medium);
  }

  .said :global(.icon) {
    margin-top: 4px;
    color: var(--text-muted);
  }

  .bad :global(.icon) {
    color: var(--danger);
  }

  .good :global(.icon) {
    color: var(--success);
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  @media (max-width: 1099px) {
    .task {
      margin-inline: calc(-1 * var(--space-2));
      padding: var(--space-5) var(--space-4);
      border-radius: var(--radius-2xl);
    }

    .prompt {
      font-size: 16px;
    }
  }
</style>
