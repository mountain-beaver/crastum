<script lang="ts">
  // The task in progress (C4, D-52), laid out as in the GPT prototype: a progress row (segments,
  // "Task n of m", the phase), the prompt with its help ladder, one compact answer row (the
  // choices its InputSpec asks for, or the scene note, and Check), the reasoning and confidence
  // row, and one feedback line with a glyph and the next step. A choice only selects; Check sends
  // it (D-71: the same unchanged answer is not graded twice). Every verdict is the core's
  // receipt. A wrong answer says why where help is allowed: the pack's repair of a known mistake,
  // or where to look or what to do next; a run without help (Solo, or a policy without hints)
  // gets "Not correct." alone. Help is the ladder of HelpPanel, read from the session view, so a
  // reload shows it again. The result after a correct answer follows the core's outcome (Verdict).
  // Answered chips and Check stay focusable (aria-disabled), so focus is never dropped (I1).
  // The feedback region stays mounted (E8).
  import type { Answer, Table } from '../../lib/bridge/wire'
  import type { Topic } from '../../lib/demo'
  import { tick } from 'svelte'
  import { content } from '../../lib/bridge/content'
  import { describeAnswer } from '../../lib/data/answer'
  import { buildTaskQuote, shownHelpQuote } from '../../lib/data/task-quote'
  import { otherOf, plainTable } from '../../lib/data/task-text'
  import { t } from '../../lib/i18n'
  import { Button, DataTable, Evidence, Icon } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import AnswerInput from './AnswerInput.svelte'
  import HelpPanel from './HelpPanel.svelte'
  import Verdict from './Verdict.svelte'
  import { wrongReason } from './format'
  import { saveAnswerAside } from './aside'
  import { splitGap } from './typed'
  import { SHIFT, beginTask, confirmSolution, declineSolution, nextTask, offerSolution, requestHint, retryLesson, submit, taskPosition } from './session'
  import type { Attachment, LessonThread } from './state.svelte'

  interface Props {
    topic: Topic
    thread: LessonThread
    /** Title of the next topic and how to open it. */
    next: { title: string; open: () => void } | null
    /** Every step of the goal was worked through. */
    allDone?: boolean
    /** The explorer's second parameter changed (saved with the thread). */
    onshift?: () => void
    /** Attaches this finished task to the composer (A2); omitted when Solo or an exam forbids the tutor. */
    onask?: (attachment: Attachment) => void
  }

  let { topic, thread, next, allDone = false, onshift, onask }: Props = $props()

  const uid = $props.id()
  const view = $derived(thread.session?.view ?? null)
  const input = $derived(view?.input ?? null)
  /** A typed answer with a gap is written inside the prompt. */
  const gapped = $derived(input?.kind === 'text' && !!view && !!splitGap(view.prompt))
  const last = $derived(thread.last)
  const solved = $derived(thread.solved)
  /** The task ended: solved, or its solution was shown. It takes no more answers or help. */
  const finished = $derived(solved || view?.phase === 'done')
  const viewed = $derived(view?.outcome === 'solution_viewed')
  /** The last submission: right once the task is solved, else the latest receipt, none before the first. */
  const lastCorrect = $derived(solved ? true : (last?.receipt.correct ?? null))
  /** Picked from a few options (weak evidence on a first try), as against typed or set in a scene. */
  const typed = $derived(!input || !['choice', 'choice_index', 'boolean', 'multi_select', 'sequence'].includes(input.kind))
  const hints = $derived(!!view?.policy.hints && !thread.solo)
  const reason = $derived(hints ? wrongReason(last?.receipt, input ?? undefined) : null)
  const position = $derived(taskPosition(thread, topic))
  const following = $derived(finished ? nextTask(thread, topic) : null)
  const sceneOf = $derived({ topic: topic.id, param: content.lesson(topic.id).scene.param })
  const shift = $derived(input?.kind === 'scene' ? SHIFT[topic.id] : undefined)
  /** A choice is picked before Check can send it (the other kinds are checked as they stand). */
  const picked = $derived(
    !input || !['choice', 'choice_index', 'boolean'].includes(input.kind) || (input.kind === 'boolean' ? thread.answer.bool !== null : thread.answer.key !== null),
  )
  /** Progress marks: finished, the one in progress, the rest. */
  const marks = $derived(
    position ? Array.from({ length: position.total }, (_, i) => (i < position.n - 1 || (i === position.n - 1 && solved) ? 'complete' : i === position.n - 1 ? 'current' : '')) : [],
  )
  /** The task's own values (a plotted function or a table), shown as a table. */
  const table: Table | null = $derived.by(() => {
    const sc = thread.session?.task.scene
    return sc && sc.type !== 'model' ? plainTable(sc.table) : null
  })

  function keyOf(a: Answer | null): string | null {
    if (!a) return null
    if (a.kind === 'choice') return 'key' in a ? a.key : String(a.index)
    if (a.kind === 'boolean') return String(a.value)
    return null
  }

  function chipState(key: string): 'idle' | 'correct' | 'wrong' {
    const hit = thread.tried.filter((x) => keyOf(x.answer) === key)
    if (hit.some((x) => x.receipt.correct)) return 'correct'
    if (hit.some((x) => x.receipt.correct === false)) return 'wrong'
    return 'idle'
  }

  const readable = (a: Answer) => describeAnswer(a, input ?? undefined, sceneOf)

  /** Nothing is sent while the core answers or before a choice is picked (Check stays focusable, aria-disabled). */
  const check = async () => {
    if (thread.busy || !picked) return
    await submit(thread, topic)
    await tick()
    // A right answer typed and sent with Enter ends where a press of Check does.
    if (finished && field && document.activeElement === field) checkButton?.focus()
  }
  let checkButton: HTMLButtonElement | undefined = $state()

  let prompt: HTMLElement | undefined = $state()
  let field: HTMLInputElement | undefined = $state()

  /** Opens the next task; focus goes to its prompt, so the new question is read (the button is gone). */
  async function openNext(task: string) {
    await beginTask(thread, topic, task)
    await tick()
    ;(gapped ? field : prompt)?.focus()
  }
  const shiftId = $derived(`${uid}-shift`)

  function askThis() {
    if (!onask || !finished || !view) return
    const helpQuote = shownHelpQuote(view.help, readable)
    const explanation = [reason, helpQuote.explanation].filter(Boolean).join('\n')
    onask(
      buildTaskQuote({
        prompt: stripMarks(view.prompt),
        learnerAnswer: last?.answer ? readable(last.answer) : null,
        verdict: viewed ? t('lesson.result.solution') : solved ? t('lesson.task.phaseChecked') : null,
        explanation: explanation || null,
        rightAnswer: viewed ? helpQuote.rightAnswer : null,
        label: t('lesson.check.askThis'),
      }),
    )
  }
</script>

{#snippet control()}
  {#if view && input && input.kind !== 'scene'}
    <AnswerInput
      spec={input}
      draft={thread.answer}
      settled={finished}
      disabled={thread.busy}
      invalid={!!thread.error}
      {chipState}
      labelledby="{uid}-prompt"
      describedby="{uid}-feedback"
      prompt={view.prompt}
      promptId="{uid}-prompt"
      near={thread.near}
      bind:field
      onsubmit={check}
      oninput={() => {
        thread.error = null
        thread.unchanged = false
        thread.near = null
        saveAnswerAside(thread)
      }}
    />
  {/if}
{/snippet}

<section class="question" aria-labelledby="{uid}-prompt" aria-busy={!view} data-testid="question" data-task={view?.task}>
  {#if !view}
    {#if thread.error}
      <p class="prompt" id="{uid}-prompt" role="alert" data-testid="lesson-error">{thread.error}</p>
      <div class="next">
        <Button size="sm" disabled={thread.busy} data-testid="lesson-retry" onclick={() => void retryLesson(thread, topic)}>{t('lesson.task.reload')}</Button>
      </div>
    {:else}
      <p class="prompt" id="{uid}-prompt">{t('lesson.task.loading')}</p>
    {/if}
  {:else}
    <div class="progress">
      {#if position}
        <span class="marks" aria-hidden="true">
          {#each marks as mark, i (i)}<i class={mark}></i>{/each}
        </span>
        <p class="step" data-testid="task-position">{t('lesson.task.position', position)}</p>
      {/if}
      <span class="bar" aria-hidden="true"></span>
      <p class="phase" data-testid="task-phase">
        <Icon name={viewed ? 'book-open' : solved ? 'circle-check' : 'target'} />
        <span>{viewed ? t('lesson.task.phaseViewed') : solved ? t('lesson.task.phaseChecked') : t('lesson.task.phasePredict')}</span>
      </p>
    </div>
    {#if gapped}
      {@render control()}
    {:else}
      <p class="prompt" id="{uid}-prompt" tabindex="-1" bind:this={prompt}>{stripMarks(view.prompt)}</p>
    {/if}

    {#if table}
      <DataTable
        caption={table.caption || t('lesson.task.table')}
        columns={table.columns.map((c, i) => ({ key: String(i), label: c }))}
        rows={table.rows.map((r) => Object.fromEntries(r.map((c, i) => [String(i), c ?? '–'])))}
      />
    {/if}

    {#if input?.kind === 'scene' && shift}
      <label class="shift" for={shiftId}>
        <span>{t('lesson.task.shiftLabel', { symbol: shift.symbol })}</span>
        <input
          id={shiftId}
          type="range"
          min={shift.min}
          max={shift.max}
          step="1"
          bind:value={thread.shift}
          disabled={finished}
          data-testid="scene-shift"
          oninput={() => onshift?.()}
        />
        <output for={shiftId}>{shift.symbol} = {String(thread.shift).replace('-', '−')}</output>
      </label>
    {/if}

    <!-- One compact row: the choices (or the scene note) and Check. Reasoning and confidence sit
         right under it and are read when Check is pressed, so they come before the verdict (D-62). -->
    <div class="answers" data-testid="answers">
      {#if !gapped}{@render control()}{/if}
      <Button
        variant="primary"
        class="check"
        bind:element={checkButton}
        iconEnd="arrow-right"
        aria-disabled={finished || thread.busy || !picked ? 'true' : undefined}
        aria-describedby="{uid}-feedback"
        data-testid="check"
        onclick={check}>{t('lesson.task.check')}</Button
      >
      {#if input?.kind === 'scene'}<p class="aside">{t('lesson.task.sceneAside')}</p>{/if}
    </div>
    {#if !finished}
      <div class="reflection">
        <Evidence bind:draft={thread.evidence} disabled={thread.busy} />
      </div>
    {/if}
  {/if}

  <div class="feedback" id="{uid}-feedback" data-testid="feedback">
    {#if thread.error && view}
      <p class="line error-line" role="alert" data-testid="answer-error">
        <Icon name="circle-alert" />
        <span>{thread.error}</span>
      </p>
    {/if}
    {#if view}
      <Verdict outcome={view.outcome} lastCorrect={thread.near ? null : lastCorrect} attempts={view.attempts} {typed} unchanged={thread.unchanged} {reason} other={otherOf(thread.session?.task)} />
    {/if}
  </div>

  {#if view && hints}
      <HelpPanel
        help={view.help}
        nextHint={finished ? null : view.next_hint}
        offered={view.solution_offered && !finished}
        busy={thread.hintBusy || thread.busy}
        onhint={() => void requestHint(thread)}
        onoffer={() => void offerSolution(thread)}
        onconfirm={() => void confirmSolution(thread)}
        ondecline={() => void declineSolution(thread)}
        renderAnswer={readable}
      />
    {/if}

  {#if finished && (following || next || allDone || onask)}
    <div class="next">
      {#if following}
        <Button variant="quiet" iconEnd="arrow-right" size="sm" data-testid="next-task" onclick={() => void openNext(following.id)}>
          {t('lesson.task.next', { title: following.title })}
        </Button>
      {:else if next}
        <Button variant="quiet" iconEnd="arrow-right" size="sm" data-testid="next-topic" onclick={next.open}>
          {t('lesson.next', { title: next.title })}
        </Button>
      {:else if allDone}
        <p class="all" data-testid="goal-done">{t('course.next.done')}</p>
      {/if}
      {#if onask}
        <Button variant="quiet" size="sm" data-testid="question-ask" onclick={askThis}>{t('lesson.check.askThis')}</Button>
      {/if}
    </div>
  {/if}
</section>

<style>
  .question {
    padding: var(--space-4);
    border-radius: var(--radius-2xl);
    background: var(--surface);
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .prompt {
    margin: 0 0 var(--space-1);
    color: var(--text-strong);
    font-size: var(--text-task);
    font-weight: var(--weight-semibold);
    line-height: 1.36;
    letter-spacing: var(--tracking-h2);
    text-wrap: pretty;
  }

  .prompt:focus-visible {
    outline-offset: 4px;
    border-radius: var(--radius-sm);
  }

  /* Progress row: segments, "Task n of m", the phase. */
  .progress {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--space-3);
    min-height: var(--control-h-sm);
    margin-top: var(--space-1);
  }

  .marks {
    display: flex;
    gap: 3px;
  }

  .marks i {
    display: block;
    width: 14px;
    height: 4px;
    border-radius: var(--radius-xs);
    background: var(--line-strong);
    transition: background-color var(--dur-base) var(--ease-out);
  }

  .marks i.complete {
    background: var(--success);
  }

  .marks i.current {
    background: var(--accent);
  }

  .step {
    color: var(--text);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .bar {
    width: 1px;
    height: 14px;
    background: var(--line-strong);
  }

  .phase {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .phase :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    color: var(--accent-text);
  }

  /* One compact row: the choices (or the scene note) and Check, as in the prototype. */
  .answers {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
  }

  .answers :global(.choices) {
    gap: var(--space-2);
  }

  .answers :global(.typed) {
    flex: 1 1 100%;
  }

  .answers :global(.choices .chip),
  .answers :global(.check) {
    min-height: var(--control-h-lg);
    padding: 0 var(--space-5);
    border-radius: var(--radius-md);
  }

  .answers :global(.choices .chip) {
    min-width: 84px;
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .answers :global(.choices .chip.selected) {
    background: var(--accent-soft);
    color: var(--accent-text);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  .answers :global(.choices .chip.correct) {
    background: var(--tag-success-bg);
    box-shadow: none;
  }

  .answers :global(.choices .chip.wrong) {
    background: var(--surface);
    box-shadow: none;
  }

  .answers :global(.check) {
    font-size: var(--text-small);
  }

  /* Nothing to check yet, or already checked: an outlined, quiet Check, not a faded primary. */
  .answers :global(.check:disabled),
  .answers :global(.check[aria-disabled='true']) {
    border-color: var(--control-border);
    background: var(--surface);
    color: var(--text-muted);
    opacity: 1;
    cursor: default;
  }

  @media (hover: hover) {
    .answers :global(.check[aria-disabled='true']:hover) {
      background: var(--surface);
    }
  }

  /* Reasoning and confidence: a divided row under the answers (prototype's "reflection"). */
  .reflection {
    padding-top: var(--space-2);
    border-top: var(--border) solid var(--line);
  }

  .reflection :global(.row) {
    gap: var(--space-2) var(--space-3);
  }

  .reflection :global(.levels) {
    gap: var(--space-1);
    padding: 0;
    border: 0;
  }

  .reflection :global(.levels button) {
    min-width: var(--control-h-sm);
    min-height: var(--control-h-sm);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
  }

  .reflection :global(.levels button.on) {
    border-color: var(--control-border-strong);
  }

  @media (max-width: 649px) {
    .progress {
      gap: 0 var(--space-2);
    }

    .step,
    .phase {
      white-space: nowrap;
    }

    .marks {
      gap: 2px;
    }

    .marks i {
      width: 6px;
    }

    .answers :global(.choices) {
      flex: 1 1 100%;
    }

    .answers :global(.choices .chip) {
      flex: 1;
      min-width: 0;
      padding: 0 var(--space-2);
    }

    .answers :global(.check) {
      flex: 1 1 100%;
    }
  }

  /* The divider gives its width on the narrowest phones. */
  @media (max-width: 400px) {
    .bar {
      display: none;
    }
  }

  .feedback {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .line {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    color: var(--text);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    animation: line-in var(--fade-base) var(--ease-out);
  }

  @keyframes line-in {
    from {
      opacity: 0;
      transform: translateY(2px);
    }
  }

  /* Reduced motion: a short fade only (D-50). */
  @keyframes line-fade {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .line {
      animation-name: line-fade;
    }
  }

  .line :global(.icon) {
    flex: none;
    width: var(--icon);
    height: var(--icon);
    margin-top: 3px;
  }

  .all {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .next {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin: calc(-1 * var(--space-1)) 0 0 calc(var(--space-6) - var(--space-3));
  }

  .aside {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .shift {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    color: var(--text);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
  }

  .shift input {
    width: min(240px, 60%);
    accent-color: var(--accent);
  }

  /* A finger needs the full hit height (E3); the track stays centred. */
  @media (pointer: coarse) {
    .shift input {
      min-height: var(--hit);
    }
  }

  .error-line :global(.icon) {
    color: var(--danger);
  }
</style>
