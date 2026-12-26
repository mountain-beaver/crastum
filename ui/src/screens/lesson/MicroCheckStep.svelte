<script lang="ts">
  // One task of a practice (MicroCheckCard.svelte): the prompt, the answer, its verdict and what
  // comes next. A core task is judged by atlas-core; an explain answer is a model's opinion and
  // never wears the success colour. Every text here came from a model: plain text before the
  // answer (D-117: no colour yet), rich text with its colours for what explains after it.
  // The parent keys this component by the step, so `step` stays the same for its lifetime.
  // Buttons that cannot act now stay focusable (aria-disabled), so focus is never dropped.
  import { untrack } from 'svelte'
  import type { Answer, Table } from '../../lib/bridge/wire'
  import { describeAnswer } from '../../lib/data/answer'
  import { codeTask } from '../../lib/data/task-code'
  import { buildTaskQuote, shownHelpQuote } from '../../lib/data/task-quote'
  import { otherOf, plainTable, returnTail } from '../../lib/data/task-text'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { t } from '../../lib/i18n'
  import { Button, DataTable, Icon } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import RichText from '../../lib/ui/RichText.svelte'
  import { taskKeys } from '../practice/task-keys'
  import TaskMenu from '../practice/TaskMenu.svelte'
  import AnswerInput from './AnswerInput.svelte'
  import CodeWindow from './CodeWindow.svelte'
  import HelpPanel from './HelpPanel.svelte'
  import { holdsOptions } from './options-gate'
  import { MAX_ANSWER, answerLength, returnOf, type PracticeFlow } from './practice.svelte'
  import type { Attachment } from './state.svelte'
  import { splitGap } from './typed'

  interface Props {
    flow: PracticeFlow
    /** Attaches this finished task to the composer (A2); omitted when Solo or an exam forbids the tutor. */
    onask?: (attachment: Attachment) => void
  }

  let { flow, onask }: Props = $props()

  let stepEl: HTMLDivElement | undefined = $state()
  let sampleOpen = $state(false)
  let optionsShown = $state(false)
  let optionsRevealed = $state(false)

  $effect(() => {
    if (optionsShown) optionsRevealed = true
  })

  const uid = $props.id()
  const step = untrack(() => flow.step!)
  const core = step.kind === 'core' ? step : null
  const explain = step.kind === 'explain' ? step : null

  const view = $derived(core?.session?.view ?? null)
  const finished = $derived(step.status !== 'open')
  const packId = $derived(core ? (core.session?.view.pack?.id ?? flow.practice?.pack?.pack_id ?? null) : null)
  const canUnknown = $derived(!!core && !!view && view.policy.hints && view.mode !== 'exam' && view.mode !== 'solo')
  const holdOptions = $derived(
    !!core &&
      !!view &&
      !finished &&
      !optionsRevealed &&
      core.tried.length === 0 &&
      view.attempts === 0 &&
      core.draft.key === null &&
      holdsOptions(view.input, view.prompt),
  )
  const returns = $derived(core ? returnOf(core) : null)
  const RETURNS = {
    tomorrow: 'lesson.check.returns.tomorrow',
    holds: 'lesson.check.returns.holds',
    later: 'lesson.check.returns.later',
  } as const
  const prompt = $derived(stripMarks(explain ? explain.prompt : (view?.prompt ?? (core?.error ? '' : t('lesson.task.loading')))))
  /** A typed answer with a gap is written inside the prompt. */
  const gapped = $derived(view?.input.kind === 'text' && !!splitGap(view.prompt))
  /** A program in the question goes into its own window, between the words and the answer. */
  const program = $derived(gapped ? null : codeTask(explain ? explain.prompt : (view?.prompt ?? '')))
  /** Wrong attempts so far: an open task has no right one, and a close answer records none. */
  const misses = $derived(finished ? 0 : (view?.attempts ?? 0))
  /** The session of a core task could not be opened. */
  const unavailable = $derived(!!core && !core.session && !!core.error)
  const grading = $derived(!!explain?.grading)
  const over = $derived(!!explain && answerLength(explain.text) > MAX_ANSWER)
  const problem = $derived(over ? t('lesson.check.tooLong', { max: MAX_ANSWER }) : step.error)
  const gradeFailure = $derived(explain?.code ? t('lesson.check.gradeFailed', { reason: reasonLine(explain.code) }) : null)
  const busy = $derived(!!core && (core.busy || core.hintBusy))
  const blocked = $derived(grading || over || busy || (!!core && !core.session))

  /** `viewed`: the solution was shown, so the task is neither solved nor wrong. */
  const verdict = $derived.by(() => {
    if (explain) return explain.grade?.verdict ?? null
    if (view?.outcome === 'solution_viewed') return 'viewed'
    if (core?.correct === true) return 'correct'
    return core?.correct === false ? 'wrong' : null
  })
  const verdictText = $derived.by(() => {
    switch (verdict) {
      case 'correct':
        return t('lesson.check.correct')
      case 'wrong':
        return t('lesson.check.wrong')
      case 'viewed':
        return t('lesson.result.solution')
      case 'solid':
        return t('lesson.check.verdict.solid')
      case 'partial':
        return t('lesson.check.verdict.partial')
      case 'missed':
        return t('lesson.check.verdict.missed')
      default:
        return ''
    }
  })
  const VERDICT_ICON = { correct: 'check', wrong: 'x', viewed: 'book-open', solid: 'check-check', partial: 'circle-dashed', missed: 'circle-alert' } as const

  /** The wrong answer to read beside the shown solution. */
  const own = $derived.by(() => {
    const miss = verdict === 'viewed' ? core?.tried.findLast((x) => x.receipt.correct === false) : null
    return miss && view ? describeAnswer(miss.answer, view.input) : null
  })

  const table: Table | null = $derived.by(() => {
    const scene = core?.session?.task.scene
    return scene && scene.type !== 'model' ? plainTable(scene.table) : null
  })

  function keyOf(a: Answer): string | null {
    if (a.kind === 'choice') return 'key' in a ? a.key : String(a.index)
    return a.kind === 'boolean' ? String(a.value) : null
  }

  function chipState(key: string): 'idle' | 'correct' | 'wrong' {
    const hit = core?.tried.filter((x) => keyOf(x.answer) === key) ?? []
    if (hit.some((x) => x.receipt.correct)) return 'correct'
    return hit.some((x) => x.receipt.correct === false) ? 'wrong' : 'idle'
  }

  const submit = () => {
    if (!blocked) void flow.submit()
  }

  function textKeys(e: KeyboardEvent) {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && !e.isComposing) {
      e.preventDefault()
      submit()
    }
  }

  function onStepKey(e: KeyboardEvent) {
    taskKeys(e, stepEl, { scoped: true, nextSelector: '[data-testid=check-next]', onSubmit: submit })
  }

  function askThis() {
    if (!onask || !finished) return
    if (core && view) {
      const last = core.tried.at(-1)
      const learnerAnswer = last ? describeAnswer(last.answer, view.input) : null
      const helpQuote = shownHelpQuote(view.help, (a) => describeAnswer(a, view.input))
      onask(
        buildTaskQuote({
          prompt,
          learnerAnswer,
          verdict: verdictText,
          explanation: helpQuote.explanation || null,
          rightAnswer: helpQuote.rightAnswer,
          label: t('lesson.check.askThis'),
        }),
      )
    } else if (explain) {
      const grade = explain.grade
      const lines: string[] = []
      if (grade?.matched_points.length) lines.push(`${t('lesson.check.matched')}: ${grade.matched_points.map((p) => stripMarks(p)).join('; ')}`)
      if (grade?.missing_points.length) lines.push(`${t('lesson.check.missing')}: ${grade.missing_points.map((p) => stripMarks(p)).join('; ')}`)
      if (grade?.feedback) lines.push(grade.feedback)
      onask(
        buildTaskQuote({
          prompt,
          learnerAnswer: explain.text.trim() || null,
          verdict: verdictText,
          explanation: lines.join('\n') || null,
          rightAnswer: sampleOpen ? explain.sample_answer : null,
          label: t('lesson.check.askThis'),
        }),
      )
    }
  }
</script>

{#snippet control()}
  {#if core && view}
    <AnswerInput
      spec={view.input}
      draft={core.draft}
      settled={finished}
      hold={holdOptions}
      bind:shown={optionsShown}
      disabled={view.input.kind === 'text' && core.busy}
      invalid={!!core.error}
      {chipState}
      labelledby="{uid}-prompt"
      describedby="{uid}-status"
      prompt={view.prompt}
      promptId="{uid}-prompt"
      sentenceTestid="check-prompt"
      near={core.near}
      onsubmit={submit}
      oninput={() => flow.edited()}
    />
  {/if}
{/snippet}

<!-- Keys 1-9 and Enter act only while focus is inside this step (V4). -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="step" bind:this={stepEl} onkeydown={onStepKey}>
  <div class="step-head">
    <div class="badge" data-testid="check-badge" data-kind={core ? 'core' : 'ai'} aria-describedby="{uid}-trust">
      <Icon name={core ? 'sigma' : 'wand-sparkles'} />
      {core ? t('lesson.check.core') : t('lesson.check.ai')}
    </div>
    {#if core && packId}
      <TaskMenu pack_id={packId} task_id={core.task_id} onwithdrawn={() => void flow.withdraw(step)} />
    {/if}
  </div>

  {#if gapped}
    <div class="answer">{@render control()}</div>
  {:else if program}
    <div class="words" id="{uid}-prompt" tabindex="-1" data-testid="check-prompt">
      {#if program.lead}<p class="lead">{stripMarks(program.lead)}</p>{/if}
      <p class="prompt">{stripMarks(program.question)}</p>
    </div>
    <CodeWindow task={program} />
  {:else if prompt}
    <p class="prompt" id="{uid}-prompt" tabindex="-1" data-testid="check-prompt">{prompt}</p>
  {/if}

  {#if table}
    <DataTable
      caption={table.caption || t('lesson.task.table')}
      columns={table.columns.map((c, i) => ({ key: String(i), label: c }))}
      rows={table.rows.map((r) => Object.fromEntries(r.map((c, i) => [String(i), c ?? '–'])))}
    />
  {/if}

  {#if core?.session && view}
    {#if !gapped}
      <div class="answer">{@render control()}</div>
    {/if}
  {:else if explain}
    <div class="answer">
      <label class="sr-only" for="{uid}-text">{t('lesson.check.answer')}</label>
      <textarea
        id="{uid}-text"
        rows="4"
        value={explain.text}
        readonly={grading || finished}
        placeholder={t('lesson.check.explainPlaceholder')}
        aria-describedby="{uid}-prompt {uid}-status"
        aria-invalid={!!problem}
        data-testid="check-explain"
        oninput={(e) => {
          explain.text = e.currentTarget.value
          flow.edited()
        }}
        onkeydown={textKeys}></textarea>
    </div>
  {/if}

  <!-- Stays mounted: a verdict that appears is read once. -->
  <div class="status" id="{uid}-status" role="status">
    {#if grading}
      <p class="line waiting">
        <span class="pulse" aria-hidden="true"></span>
        <span>{t('lesson.check.checking')}</span>
      </p>
    {:else if verdict}
      {#key core?.tried.length}
        <p class="line verdict {verdict}" data-testid="check-result" data-verdict={verdict}>
          <Icon name={VERDICT_ICON[verdict]} />
          <span>{verdictText}</span>
        </p>
      {/key}
    {/if}
    {#if own}
      <p class="line note" data-testid="check-own">{t('practice.reviews.yours', { answer: own })}</p>
    {/if}
    {#if core?.unchanged}
      <p class="line note">{t('lesson.check.unchanged')}</p>
    {/if}
    {#if returns}
      <p class="line note" data-testid="check-returns" data-returns={returns}>{t(RETURNS[returns], { tail: returnTail(otherOf(core?.session?.task)) })}</p>
    {/if}
  </div>

  {#if problem || gradeFailure}
    <p class="line problem" role="alert">
      <Icon name="circle-alert" />
      <span>{problem ?? gradeFailure}</span>
    </p>
  {/if}

  {#if explain}
    {@const grade = explain.grade}
    <div class="reveal" class:open={!!grade}>
      <div class="inner">
        {#if grade}
          <div class="result">
            {#if grade.matched_points.length}
              <div>
                <p class="sub">{t('lesson.check.matched')}</p>
                <ul>
                  {#each grade.matched_points as point, i (i)}<li>{stripMarks(point)}</li>{/each}
                </ul>
              </div>
            {/if}
            {#if grade.missing_points.length}
              <div>
                <p class="sub">{t('lesson.check.missing')}</p>
                <ul>
                  {#each grade.missing_points as point, i (i)}<li>{stripMarks(point)}</li>{/each}
                </ul>
              </div>
            {/if}
            {#if grade.feedback}<div class="text"><RichText text={grade.feedback} links="on" testid="check-feedback" /></div>{/if}
            <details data-testid="check-sample" bind:open={sampleOpen}>
              <summary>{t('lesson.check.sample')}</summary>
              <div class="text"><RichText text={explain.sample_answer} links="on" /></div>
            </details>
          </div>
        {/if}
      </div>
    </div>
  {/if}

  <div class="actions">
    {#if finished}
      <Button variant="primary" iconEnd="arrow-right" data-testid="check-next" onclick={() => void flow.next()}>
        {flow.index + 1 < flow.steps.length ? t('lesson.check.next') : t('lesson.check.finish')}
      </Button>
      {#if onask}
        <Button variant="quiet" data-testid="check-ask" onclick={askThis}>{t('lesson.check.askThis')}</Button>
      {/if}
    {:else}
      {#if unavailable}
        <Button variant="secondary" data-testid="check-retry" onclick={() => void flow.load()}>{t('lesson.check.retry')}</Button>
      {:else}
        <Button variant="primary" aria-disabled={blocked ? 'true' : undefined} data-testid={explain?.code ? 'check-retry' : 'check-submit'} onclick={submit}>
          {explain?.code ? t('lesson.check.retry') : t('lesson.check.submit')}
        </Button>
        {#if canUnknown}
          <Button
            variant="quiet"
            aria-disabled={busy ? 'true' : undefined}
            data-testid="check-unknown"
            onclick={() => {
              if (!busy) void flow.dontKnow()
            }}
          >
            {t('common.answer.unknown')}
          </Button>
        {/if}
      {/if}
      {#if grading}
        <Button variant="quiet" data-testid="check-cancel" onclick={() => flow.cancel()}>{t('lesson.check.cancel')}</Button>
      {/if}
      {#if flow.phase === 'open'}
        <Button variant="quiet" class="skip" aria-disabled={busy ? 'true' : undefined} data-testid="check-skip" onclick={() => void flow.skip()}>
          {t('lesson.check.skip')}
        </Button>
      {/if}
    {/if}
  </div>

  {#if core && view?.policy.hints}
    <HelpPanel
      help={view.help}
      nextHint={finished ? null : view.next_hint}
      offered={view.solution_offered && !finished}
      {busy}
      solution={misses >= 2 ? 'open' : 'held'}
      onsolution={() => void flow.showSolution()}
      onhint={() => void flow.requestHint()}
      onoffer={() => void flow.offerSolution()}
      onconfirm={() => void flow.confirmSolution()}
      ondecline={() => void flow.declineSolution()}
      renderAnswer={(a) => describeAnswer(a, view.input)}
    />
  {/if}

  <p class="trust" id="{uid}-trust">{core ? t('lesson.check.coreLine') : t('lesson.check.aiLine')}</p>
</div>

<style>
  .step {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
    animation: step-in var(--fade-base) var(--ease-out);
  }

  @keyframes step-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }

  @keyframes step-fade {
    from {
      opacity: 0;
    }
  }

  .step-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .badge {
    display: flex;
    align-items: center;
    font-size: var(--text-meta);
    color: var(--text-muted);
    gap: var(--space-1);
  }

  .badge :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .prompt {
    color: var(--text-strong);
    font-size: var(--text-task);
    font-weight: var(--weight-semibold);
    line-height: 1.36;
    letter-spacing: var(--tracking-h2);
    white-space: pre-wrap;
    text-wrap: pretty;
  }

  .lead {
    color: var(--text-muted);
    font-size: var(--text-small);
    white-space: pre-wrap;
  }

  .words:focus-visible,
  .prompt:focus-visible {
    outline-offset: 4px;
    border-radius: var(--radius-sm);
  }

  .answer {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .answer :global(.chip) {
    max-width: 100%;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  textarea {
    width: 100%;
    min-height: 96px;
    padding: var(--space-2) var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-strong);
    font: inherit;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    resize: vertical;
  }

  textarea::placeholder {
    color: var(--text-muted);
  }

  textarea[aria-invalid='true'] {
    border-color: var(--control-border-strong);
  }

  textarea[readonly] {
    background: var(--surface-sunken);
  }

  @media (pointer: coarse) {
    textarea {
      font-size: 16px;
    }
  }

  .status {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  /* An empty region takes no room but stays in the tree, so what arrives in it is announced. */
  .status:not(:has(*)) {
    margin-top: calc(-1 * var(--space-3));
  }

  .line {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    color: var(--text);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    animation: step-in var(--fade-base) var(--ease-out);
  }

  .line :global(.icon) {
    flex: none;
    width: var(--icon);
    height: var(--icon);
    margin-top: 3px;
  }

  .verdict {
    font-weight: var(--weight-semibold);
  }

  /* Success and danger belong to the core's verdicts only. */
  .correct {
    color: var(--success);
  }

  .wrong,
  .problem :global(.icon) {
    color: var(--danger);
  }

  .viewed,
  .solid,
  .partial,
  .missed {
    color: var(--text-strong);
  }

  .waiting,
  .note {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .pulse {
    flex: none;
    width: 8px;
    height: 8px;
    margin-top: 7px;
    border-radius: var(--radius-pill);
    background: var(--accent);
    animation: pulse var(--dur-pulse) var(--ease-move) infinite;
  }

  @keyframes pulse {
    50% {
      opacity: 0.3;
    }
  }

  .reveal {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    transition:
      grid-template-rows var(--dur-panel) var(--ease-spring),
      opacity var(--fade-panel) var(--ease-out);
  }

  .reveal:not(.open) {
    margin-top: calc(-1 * var(--space-3));
  }

  .reveal.open {
    grid-template-rows: 1fr;
    opacity: 1;
  }

  .inner {
    min-height: 0;
    min-width: 0;
    overflow: hidden;
  }

  .result {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    color: var(--text);
    font-size: var(--text-small);
    line-height: var(--leading-body);
  }

  .sub {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-semibold);
  }

  ul {
    margin: var(--space-1) 0 0;
    padding-left: var(--space-5);
    list-style: disc;
  }

  .text :global(.rich) {
    font-size: var(--text-small);
  }

  summary {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--hit);
    color: var(--accent-text);
    font-weight: var(--weight-medium);
    cursor: pointer;
  }

  summary::before {
    content: '';
    width: 6px;
    height: 6px;
    border: solid currentColor;
    border-width: 1.5px 1.5px 0 0;
    transform: rotate(45deg);
    transition: transform var(--dur-fast) var(--ease-out);
  }

  details[open] summary::before {
    transform: rotate(135deg);
  }

  /* The summary is inside a clipped box: its focus ring is drawn inwards. */
  summary:focus-visible {
    outline-offset: -2px;
    border-radius: var(--radius-sm);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .actions :global(.skip) {
    margin-left: auto;
  }

  .actions :global(.btn[aria-disabled='true']) {
    opacity: 0.45;
    cursor: default;
  }

  .trust {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  @media (prefers-reduced-motion: reduce) {
    .step,
    .line {
      animation-name: step-fade;
    }

    .pulse {
      animation: none;
    }

    summary::before {
      transition: none;
    }
  }
</style>
