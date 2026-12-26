<script lang="ts">
  import { taskKeys } from './task-keys'
  // One item of the queue: the question, then the learner's answer, then the verdict in its
  // place. `spread` puts the question (and its model) beside the answer on a wide screen.
  import { tick } from 'svelte'
  import { content } from '../../lib/bridge/content'
  import type { QueueEntry } from '../../lib/bridge/wire'
  import { describeAnswer } from '../../lib/data/answer'
  import { codeTask } from '../../lib/data/task-code'
  import { otherOf } from '../../lib/data/task-text'
  import { t } from '../../lib/i18n'
  import { Button, Evidence, Icon } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import RichText from '../../lib/ui/RichText.svelte'
  import AnswerInput from '../lesson/AnswerInput.svelte'
  import CodeWindow from '../lesson/CodeWindow.svelte'
  import { holdsOptions } from '../lesson/options-gate'
  import Scene from '../lesson/Scene.svelte'
  import { localizedTopic } from '../lab/topic-text'
  import { SHIFT } from '../lesson/session'
  import { splitGap } from '../lesson/typed'
  import { openLesson } from '../plan/plan.svelte'
  import Ladder from './Ladder.svelte'
  import TaskMenu from './TaskMenu.svelte'
  import { OUTCOME_ICON, resultLine } from './outcome'
  import { topicOfPack } from './practice.svelte'
  import { lessonOfPack } from '../../lib/lessons/registry'
  import { outcomeOf, repairOf, review, rightText, type Answered } from './review.svelte'

  interface Props {
    item: QueueEntry
    /** The verdict on this item, once answered. */
    done: Answered | null
    /** Nothing is queued after this one. */
    last: boolean
    spread: boolean
    /** The explanation of a wrong answer is open. */
    explain: boolean
    onnext: () => void
    onwithdraw?: () => void
  }

  let { item, done, last, spread, explain = $bindable(), onnext, onwithdraw }: Props = $props()

  const uid = $props.id()
  const input = $derived(item.task_view.input)
  const packTopic = $derived(topicOfPack(item.pack))
  /** What "Open lesson" leads to: the built-in topic or the ready lesson of the task's pack. */
  const home = $derived(packTopic ?? lessonOfPack(item.pack))
  const topic = $derived(input.kind === 'scene' && packTopic ? content.topic(packTopic) : undefined)
  const shift = $derived(topic ? SHIFT[topic.id] : undefined)
  /** The question keeps no colour, before and after the answer (D-117). */
  const question = $derived(stripMarks(item.task_view.prompt))
  /** A typed answer with a gap is written inside the question. */
  const gap = $derived(splitGap(question))
  const gapped = $derived(input.kind === 'text' && !!splitGap(item.task_view.prompt))
  const textual = $derived(input.kind === 'numeric' || input.kind === 'integer' || input.kind === 'expression' || (input.kind === 'text' && !gapped))
  /** A program in the task goes into its own window; a gap keeps the task as one sentence. */
  const program = $derived(gapped ? null : codeTask(item.task_view.prompt))
  const asked = $derived(program ? stripMarks(program.question) : question)
  const long = $derived(item.task_view.prompt.length > 180)
  const outcome = $derived(done ? outcomeOf(done.receipt) : null)
  const now = $derived(new Date(content.now().getTime()))
  const given = $derived(
    done ? describeAnswer(done.answer, input, topic ? { topic: topic.id, param: content.lesson(topic.id).scene.param } : {}) : '',
  )

  const right = $derived(done ? rightText(done.receipt, input) : '')
  const holdOptions = $derived(holdsOptions(input, item.task_view.prompt))
  const notKnown = $derived(!!done && (done.answer.kind === 'unknown' || done.receipt.feedback.kind === 'not_known'))
  const repair = $derived(done && !done.receipt.correct ? repairOf(done.receipt, input) : '')

  let optionsShown = $state(false)
  let field: HTMLInputElement | undefined = $state()
  let form: HTMLFormElement | undefined = $state()
  let verdict: HTMLHeadingElement | undefined = $state()
  let foot: HTMLDivElement | undefined = $state()

  /** The first control of the item. */
  export function focusAnswer() {
    if (field) field.focus({ preventScroll: true })
    else form?.querySelector<HTMLElement>('[data-testid=options-open], [data-testid=choice], [data-testid=option], [data-testid=sequence] button:not([disabled]), [data-testid=scene-slider]')?.focus({ preventScroll: true })
    form?.scrollIntoView({ block: 'nearest' })
  }

  /** A second Enter must not take away the verdict of a wrong answer before it is read. */
  let hold = $state(0)

  async function afterVerdict() {
    if (!review.answered) return
    if (!review.answered.receipt.correct) hold = Date.now() + 600
    await tick()
    // The verdict heading first: what follows it (the repair, the explanation) is read from there.
    verdict?.focus({ preventScroll: true })
    verdict?.scrollIntoView({ block: 'nearest' })
  }

  async function submit(e?: SubmitEvent) {
    e?.preventDefault()
    await review.answer()
    await afterVerdict()
  }

  async function submitUnknown() {
    await review.unknown()
    await afterVerdict()
  }

  // A phone keyboard takes half the screen: while the field has focus, Check stays in view.
  const keepCheckInView = () => {
    if (field && field === document.activeElement) foot?.scrollIntoView({ block: 'nearest' })
  }
  $effect(() => {
    const vv = window.visualViewport
    vv?.addEventListener('resize', keepCheckInView)
    return () => vv?.removeEventListener('resize', keepCheckInView)
  })
</script>

<svelte:window onkeydown={e => taskKeys(e, form)} />

{#snippet control()}
  <AnswerInput
    spec={input}
    draft={review.draft}
    hold={holdOptions}
    bind:shown={optionsShown}
    settled={!!done}
    bind:field
    disabled={review.busy}
    invalid={!!review.error}
    labelledby={textual ? `${uid}-label` : `${uid}-q`}
    describedby={[gapped ? '' : `${uid}-q`, review.error ? `${uid}-err` : ''].filter(Boolean).join(' ') || undefined}
    prompt={item.task_view.prompt}
    promptId="{uid}-q"
    {long}
    near={review.near}
    signLabel={t('practice.exam.sign')}
    onsubmit={() => void submit()}
    oninput={() => {
      review.error = null
      review.near = null
    }}
  />
{/snippet}

<form
  class="card"
  class:spread
  class:code={program}
  bind:this={form}
  onsubmit={submit}
  onfocusin={() => requestAnimationFrame(keepCheckInView)}
  novalidate
  aria-labelledby={done ? `${uid}-verdict` : `${uid}-q`}
  aria-busy={review.busy}
  data-testid={done ? 'review-verdict' : 'review-item'}
  data-pack={item.pack}
  data-task={item.task}
  data-kind={item.kind}
  data-correct={done?.receipt.correct}
  data-grade={done?.receipt.grade}
>
  <div class="frame" data-spread-part="frame" aria-hidden="true"></div>
  <div class="ask" data-spread-part="ask">
    <div class="head">
      <p class="eyebrow">{item.pack_title}</p>
      <TaskMenu pack_id={item.pack} task_id={item.task} onwithdrawn={() => onwithdraw?.()} />
    </div>
    {#if gapped && !done}
      <div class="answer">{@render control()}</div>
    {:else}
      <div class="words" class:lines={!program && question.includes('\n')} id={done ? undefined : `${uid}-q`}>
        {#if program?.lead}<p class="lead">{stripMarks(program.lead)}</p>{/if}
        {#if done}
          <p class="prompt">{#if gap && gapped && done.receipt.correct}{gap.before}<strong>{given}</strong>{gap.after}{:else}{asked}{/if}</p>
        {:else}
          <h2 class="question" class:long={!program && long}>{asked}</h2>
        {/if}
      </div>
    {/if}
    {#if input.kind === 'scene'}
      {#if topic && review.scene}
        <div class="model">
          <Scene topic={localizedTopic(topic)} thread={review.scene} />
        </div>
        {#if shift}
          <label class="shift">
            <span>{t('lesson.task.shiftLabel', { symbol: shift.symbol })}</span>
            <input type="range" min={shift.min} max={shift.max} step="1" bind:value={review.scene.shift} data-testid="scene-shift" />
            <output>{shift.symbol} = {String(review.scene.shift).replace('-', '−')}</output>
          </label>
        {/if}
      {:else if !done}
        <p class="note">{t('practice.reviews.inLesson')}</p>
      {/if}
    {/if}
  </div>

  {#if program}
    <div class="program"><CodeWindow task={program} /></div>
  {/if}

  <div class="reply" class:asking={!done} data-spread-part="reply">
    {#if done && outcome}
      {@const r = done.receipt}
      <div class="verdict">
        <h2 class="line" class:ok={r.correct} class:neutral={notKnown} id="{uid}-verdict" tabindex="-1" bind:this={verdict}>
          <Icon name={r.correct ? 'check' : notKnown ? 'circle-help' : 'x'} />
          {r.correct ? t('practice.reviews.correct') : notKnown ? t('common.answer.unknown') : t('practice.reviews.wrong')}
        </h2>
        <p class="result" data-testid="review-due">
          <Icon name={OUTCOME_ICON[outcome]} />
          <span>{resultLine(outcome, r.due_utc, now, otherOf(item.task_view))}</span>
        </p>
      </div>
      {#if !notKnown && (!gapped || !r.correct)}<p class="given">{t('practice.reviews.yours', { answer: given })}</p>{/if}
      {#if right}
        <p class="right" data-testid="review-right"><span class="key">{t('lesson.hint.answer')}</span> <strong>{right}</strong></p>
      {/if}
      {#if !r.correct && repair}
        <Ladder {repair} explanation={r.explanation} topic={home} bind:open={explain} />
      {:else if r.explanation}
        <div class="why"><RichText text={r.explanation} links="on" testid="review-explanation" /></div>
      {/if}
      <div class="foot">
        <Button variant="primary" iconEnd="arrow-right" data-testid="review-next" data-hold-until={hold || undefined} onclick={onnext}>
          {last ? t('practice.reviews.finish') : t('practice.reviews.continue')}
        </Button>
      </div>
    {:else}
      {#if input.kind !== 'scene' && !gapped}
        <div class="answer">
          {#if textual}
            <span class="label" id="{uid}-label">{t('practice.reviews.label')}</span>
          {/if}
          {@render control()}
        </div>
      {/if}
      {#if review.error}
        <p class="error" id="{uid}-err" role="alert" data-testid="review-error">{review.error}</p>
      {/if}
      <Evidence bind:draft={review.evidence} disabled={review.busy} quiet />
      <div class="foot" bind:this={foot}>
        {#if input.kind === 'scene' && !topic}
          {#if home}<Button onclick={() => openLesson(home)}>{t('practice.reviews.openLesson')}</Button>{/if}
        {:else}
          <Button variant="quiet" disabled={review.busy} data-testid="review-unknown" onclick={() => void submitUnknown()}>{t('common.answer.unknown')}</Button>
          <Button type="submit" variant="primary" disabled={review.busy} data-testid="review-check">{t('practice.reviews.check')}</Button>
        {/if}
      </div>
    {/if}
  </div>
</form>

<style>
  .card {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: var(--space-4);
    padding: var(--space-6);
    isolation: isolate;
    scroll-margin-block: var(--space-3);
    animation: card-in var(--dur-panel) var(--ease-spring);
  }

  .card:not(.spread) {
    text-align: center;
    min-height: 55vh;
    align-content: center;
  }
  .card:not(.spread) :is(.foot, .verdict) { justify-content: center; }
  .card:not(.spread) :global(.evidence .row) { justify-content: center; }
  .card :global(.sentence input) {
    background-color: var(--surface-raised);
    margin-inline: 3px;
    max-width: calc(100% - 6px);
  }
  .card:not(.spread) :global(.ladder) { text-align: left; }
  .words {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  .words.lines,
  .card.code :is(.ask, .reply) {
    text-align: left;
  }

  .words.lines :is(h2, p),
  .lead {
    white-space: pre-wrap;
  }

  .lead {
    overflow-wrap: anywhere;
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .program { min-width: 0; }

  .card.code:not(.spread) { min-height: 0; }
  .card.code :is(.foot, .verdict) { justify-content: flex-start; }
  .card.code :global(.evidence .row),
  .card.code :global(.choices),
  .card.code :global(.keys) { justify-content: flex-start; }

  .prompt strong { color: var(--success); }
  .card .prompt { font-size: clamp(22px, 3vw, 29px); }

  @keyframes card-in {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }

  /* The card's face is its own box, so it can stretch by transform when the card widens. */
  .frame {
    position: absolute;
    inset: 0;
    z-index: -1;

    transform-origin: top left;
  }

  .frame,
  .ask,
  .reply {
    transition:
      transform var(--dur-panel) var(--ease-spring),
      opacity var(--fade-panel) var(--ease-out);
  }

  .ask,
  .reply {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-2);
  }

  .card:not(.spread):not(.code) .head {
    grid-template-columns: var(--hit) minmax(0, 1fr) var(--hit);
  }

  .card:not(.spread):not(.code) .head .eyebrow {
    grid-column: 2;
  }

  .card:not(.spread):not(.code) .head :global(.task-menu) {
    grid-column: 3;
    justify-self: end;
  }

  .eyebrow {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .question {
    overflow-wrap: anywhere;
    color: var(--text-strong);
    font-size: clamp(22px, 3vw, 29px);
    font-weight: var(--weight-medium);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-h2);
  }

  .question.long {
    font-size: var(--text-lead);
    font-weight: var(--weight-medium);
    line-height: var(--leading-body);
    letter-spacing: var(--tracking-body);
  }

  .prompt {
    overflow-wrap: anywhere;
    color: var(--text);
    font-size: var(--text-lead);
  }

  .model :global(.scene) {
    border-color: var(--line);
  }

  .shift {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
  }

  .shift span, .shift output { flex: none; white-space: nowrap; }

  .shift input {
    flex: 1;
    min-width: 96px;
    max-width: 240px;
    accent-color: var(--accent);
  }

  @media (pointer: coarse) {
    .shift input {
      min-height: var(--hit);
    }
  }

  .answer {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  /* The field takes the card's width; long options wrap inside their chip. */
  .answer :global(.field) {
    max-width: none;
  }

  .answer :global(.field input) {
    min-height: var(--control-h-lg);
  }

  .answer :global(.chip) {
    max-width: 100%;
    padding-block: var(--space-1);
    overflow-wrap: anywhere;
    text-align: left;
  }

  .label {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .note,
  .why :global(.rich) {
    color: inherit;
    font-size: inherit;
  }

  .why,
  .given {
    overflow-wrap: anywhere;
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  /* The look of a shown solution (HelpPanel): a quiet card. */
  .right {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface-sunken);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    font-size: var(--text-body);
    line-height: var(--leading-body);
  }

  .right .key {
    color: var(--text-muted);
    font-weight: var(--weight-medium);
  }

  .right strong {
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  .verdict {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-4);
    animation: verdict-in var(--fade-base) var(--ease-out);
  }

  @keyframes verdict-in {
    from {
      opacity: 0;
    }
  }

  .line {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--danger);
    font-size: var(--text-h2);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-h2);
    outline-offset: 4px;
    scroll-margin-top: var(--space-8);
  }

  .line.ok {
    color: var(--success);
  }

  .line.neutral {
    color: var(--text-strong);
  }

  .result {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
  }

  .result :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    color: var(--text-muted);
  }

  .error {
    color: var(--danger);
    font-size: var(--text-small);
  }

  .foot {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    scroll-margin-bottom: var(--space-3);
  }

  .foot :global(.btn) {
    min-height: var(--control-h-lg);
    padding-inline: var(--space-5);
  }

  @container review (min-width: 780px) {
    .card.spread {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      column-gap: var(--space-8);
    }

    .spread .reply {
      padding-left: var(--space-6);
      border-left: var(--border) solid var(--line);
    }

    /* A model is answered on the left: its Check waits at the foot, where the model ends. */
    .spread .reply.asking {
      justify-content: flex-end;
    }
  }

  @container review (min-width: 780px) {
    .card.spread.code {
      grid-template-columns: minmax(0, 5fr) minmax(0, 7fr);
      grid-template-rows: auto 1fr;
      column-gap: var(--space-6);
    }

    .code .ask { grid-area: 1 / 1; }
    .spread.code .reply,
    .spread.code .reply.asking {
      grid-area: 2 / 1;
      justify-content: flex-start;
      padding-left: 0;
      border-left: 0;
    }
    .code .program { grid-area: 1 / 2 / 3 / 3; }
  }

  @media (max-width: 649px), (max-height: 480px) {
    .card {
      gap: var(--space-3);
      padding: var(--space-4);
    }

    .foot {
      flex-direction: column-reverse;
    }

    .foot :global(.btn) {
      width: 100%;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .card {
      animation-name: verdict-in;
      animation-duration: var(--fade-base);
    }
  }
  .card :global(.choices), .card :global(.keys) { justify-content: center; }
  .card :global(.sentence:not(.long)) { font-size: clamp(22px, 3vw, 29px); font-weight: var(--weight-medium); }
  .card :global(.sequence) { text-align: left; }
  .card :global(.choices) { counter-reset: option; }
  .card :global(.choices .chip)::before {
    counter-increment: option;
    content: counter(option);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
  @media (pointer: coarse) { .card :global(.choices .chip)::before { display: none; } }
</style>
