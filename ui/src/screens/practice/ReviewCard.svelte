<script lang="ts">
  // One item of the queue: the question, then the learner's answer, then the verdict in its
  // place. `spread` puts the question (and its model) beside the answer on a wide screen.
  import { tick } from 'svelte'
  import { content } from '../../lib/bridge/content'
  import type { QueueEntry } from '../../lib/bridge/wire'
  import { describeAnswer } from '../../lib/data/answer'
  import { t } from '../../lib/i18n'
  import { Button, Evidence, Icon } from '../../lib/ui'
  import AnswerInput from '../lesson/AnswerInput.svelte'
  import Scene from '../lesson/Scene.svelte'
  import { SHIFT } from '../lesson/session'
  import { openLesson } from '../plan/plan.svelte'
  import Ladder from './Ladder.svelte'
  import { OUTCOME_ICON, resultLine } from './outcome'
  import { topicOfPack } from './practice.svelte'
  import { outcomeOf, repairOf, review, type Answered } from './review.svelte'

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
  }

  let { item, done, last, spread, explain = $bindable(), onnext }: Props = $props()

  const uid = $props.id()
  const input = $derived(item.task_view.input)
  const packTopic = $derived(topicOfPack(item.pack))
  const topic = $derived(input.kind === 'scene' && packTopic ? content.topic(packTopic) : undefined)
  const shift = $derived(topic ? SHIFT[topic.id] : undefined)
  const textual = $derived(input.kind === 'numeric' || input.kind === 'integer' || input.kind === 'expression')
  const outcome = $derived(done ? outcomeOf(done.receipt) : null)
  const now = $derived(new Date(content.now().getTime()))
  const given = $derived(
    done ? describeAnswer(done.answer, input, topic ? { topic: topic.id, param: content.lesson(topic.id).scene.param } : {}) : '',
  )

  let field: HTMLInputElement | undefined = $state()
  let form: HTMLFormElement | undefined = $state()
  let verdict: HTMLHeadingElement | undefined = $state()
  let foot: HTMLDivElement | undefined = $state()

  /** The first control of the item. */
  export function focusAnswer() {
    if (field) field.focus({ preventScroll: true })
    else form?.querySelector<HTMLElement>('[data-testid=choice], [data-testid=option], [data-testid=sequence] button:not([disabled]), [data-testid=scene-slider]')?.focus({ preventScroll: true })
    form?.scrollIntoView({ block: 'nearest' })
  }

  async function submit(e?: SubmitEvent) {
    e?.preventDefault()
    await review.answer()
    if (!review.answered) return
    await tick()
    // The verdict heading first: what follows it (the repair, the explanation) is read from there.
    verdict?.focus({ preventScroll: true })
    verdict?.scrollIntoView({ block: 'nearest' })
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

<form
  class="card"
  class:spread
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
    <p class="eyebrow">{item.pack_title}</p>
    {#if done}
      <p class="prompt">{item.task_view.prompt}</p>
    {:else}
      <h2 class="question" class:long={item.task_view.prompt.length > 180} id="{uid}-q">{item.task_view.prompt}</h2>
    {/if}
    {#if input.kind === 'scene'}
      {#if topic && review.scene}
        <div class="model">
          <Scene {topic} thread={review.scene} />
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

  <div class="reply" class:asking={!done} data-spread-part="reply">
    {#if done && outcome}
      {@const r = done.receipt}
      <div class="verdict">
        <h2 class="line" class:ok={r.correct} id="{uid}-verdict" tabindex="-1" bind:this={verdict}>
          <Icon name={r.correct ? 'check' : 'x'} />
          {r.correct ? t('practice.reviews.correct') : t('practice.reviews.wrong')}
        </h2>
        <p class="result" data-testid="review-due">
          <Icon name={OUTCOME_ICON[outcome]} />
          <span>{resultLine(outcome, r.due_utc, now)}</span>
        </p>
      </div>
      <p class="given">{t('practice.reviews.yours', { answer: given })}</p>
      {#if !r.correct}
        <Ladder repair={repairOf(r)} explanation={r.explanation} topic={packTopic} bind:open={explain} />
      {:else if r.explanation}
        <p class="why">{r.explanation}</p>
      {/if}
      <div class="foot">
        <Button variant="primary" iconEnd="arrow-right" data-testid="review-next" onclick={onnext}>
          {last ? t('practice.reviews.finish') : t('practice.reviews.continue')}
        </Button>
      </div>
    {:else}
      {#if input.kind !== 'scene'}
        <div class="answer">
          {#if textual}
            <span class="label" id="{uid}-label">{t('practice.reviews.label')}</span>
          {/if}
          <AnswerInput
            spec={input}
            draft={review.draft}
            bind:field
            disabled={review.busy}
            invalid={!!review.error}
            labelledby={textual ? `${uid}-label` : `${uid}-q`}
            describedby={review.error ? `${uid}-q ${uid}-err` : `${uid}-q`}
            signLabel={t('practice.exam.sign')}
            onsubmit={() => void submit()}
            oninput={() => (review.error = null)}
          />
        </div>
      {/if}
      {#if review.error}
        <p class="error" id="{uid}-err" role="alert" data-testid="review-error">{review.error}</p>
      {/if}
      <Evidence bind:draft={review.evidence} disabled={review.busy} quiet />
      <div class="foot" bind:this={foot}>
        {#if input.kind === 'scene' && !topic}
          {#if packTopic}<Button onclick={() => openLesson(packTopic)}>{t('practice.reviews.openLesson')}</Button>{/if}
        {:else}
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
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-1);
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

  .eyebrow {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .question {
    overflow-wrap: anywhere;
    color: var(--text-strong);
    font-size: var(--text-task);
    font-weight: var(--weight-semibold);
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
  .why,
  .given {
    overflow-wrap: anywhere;
    color: var(--text-muted);
    font-size: var(--text-small);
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
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-h2);
    outline-offset: 4px;
    scroll-margin-top: var(--space-8);
  }

  .line.ok {
    color: var(--success);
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

  @media (max-width: 649px), (max-height: 480px) {
    .card {
      gap: var(--space-3);
      padding: var(--space-4);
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
</style>
