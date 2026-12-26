<script lang="ts">
  import { splitGap } from '../lesson/typed'
  import { taskKeys } from './task-keys'
  // One question at a time, no help of any kind (no hints, no repair, no verdict until the run
  // is finished): segmented progress, the answer controls the item's InputSpec asks for, the
  // explorer for an item answered in a scene. What is entered is kept with the run for Resume.
  import { codeTask } from '../../lib/data/task-code'
  import { stripMarks } from '../../lib/ui/meaning'
  import { content } from '../../lib/bridge/content'
  import { topicTitle } from '../../lib/data/topic-title'
  import { t } from '../../lib/i18n'
  import { Button, Evidence } from '../../lib/ui'
  import AnswerInput from '../lesson/AnswerInput.svelte'
  import CodeWindow from '../lesson/CodeWindow.svelte'
  import Scene from '../lesson/Scene.svelte'
  import { localizedTopic } from '../lab/topic-text'
  import { SHIFT } from '../lesson/session'
  import { itemTopic, kindLabel, MIXED, practice } from './practice.svelte'

  const attempt = $derived(practice.attempt)
  const item = $derived(attempt?.status.current ?? null)
  const gap = $derived(item?.input.kind === 'text' && !!splitGap(item.prompt))
  /** A program in the question goes into its own window. */
  const program = $derived(item && !gap ? codeTask(item.prompt) : null)
  const idx = $derived(attempt?.status.cursor ?? 0)
  const total = $derived(attempt?.status.total ?? 0)
  // A mixed check names each item's own topic (its `source` pack).
  const topic = $derived(attempt ? content.topic(itemTopic(attempt.topic, item)) : undefined)
  const name = $derived(topicTitle(topic?.id, topic?.title))
  const eyebrow = $derived(attempt?.topic === MIXED ? `${kindLabel('mixed')} · ${name}` : name || (attempt?.topic ?? ''))
  const shift = $derived(item?.input.kind === 'scene' && topic ? SHIFT[topic.id] : undefined)
  /** A text field (numbers, expressions) has its own label; choices are labelled by the question. */
  const textual = $derived(item?.input.kind === 'numeric' || item?.input.kind === 'integer' || item?.input.kind === 'expression' || item?.input.kind === 'text')

  let field: HTMLInputElement | undefined = $state()
  let form: HTMLFormElement | undefined = $state()

  // The first control takes focus on every new question (and on Resume), so answering can start at once.
  $effect(() => {
    void idx
    void item
    queueMicrotask(() => {
      if (field) field.focus({ preventScroll: true })
      else form?.querySelector<HTMLElement>('[data-testid=choice], [data-testid=option], [data-testid=sequence] button:not([disabled]), [data-testid=scene-slider]')?.focus({ preventScroll: true })
    })
  })

  function submit(e?: SubmitEvent) {
    e?.preventDefault()
    void practice.answer()
  }
</script>

<svelte:window onkeydown={e => taskKeys(e, form)} />

{#if attempt && item}
  <!-- Focus moves between questions, so the new question is announced here (polite, whole text). -->
  <div class="sr-only" role="status" aria-live="polite" aria-atomic="true">
    {t('practice.exam.progress', { n: idx + 1, total })}. {stripMarks(program ? `${program.lead}\n${program.question}` : item.prompt)}
  </div>
  <div class="exam" data-testid="exam" data-kind={attempt.kind} data-input={item.input.kind} data-item-topic={topic?.id}>
    <div
      class="segments"
      role="progressbar"
      aria-label={t('practice.exam.progressLabel')}
      aria-valuemin="0"
      aria-valuemax={total}
      aria-valuenow={idx}
      aria-valuetext={t('practice.exam.progress', { n: idx + 1, total })}
    >
      {#each Array.from({ length: total }) as _, i (i)}
        <span class="seg" class:done={i < idx} class:now={i === idx}></span>
      {/each}
    </div>

    <form class="card" class:code={program} bind:this={form} onsubmit={submit} novalidate>
      <div class="ask">
        <p class="eyebrow" data-testid="exam-topic">{eyebrow}</p>
        {#if !gap}
          <div id="exam-question">
            {#if program?.lead}<p class="lead">{stripMarks(program.lead)}</p>{/if}
            <h2 class:lines={!program && item.prompt.includes('\n')}>{stripMarks(program ? program.question : item.prompt)}</h2>
          </div>
        {/if}
      </div>
      {#if program}
        <div class="program"><CodeWindow task={program} /></div>
      {/if}
      <div class="reply">
      {#if item.input.kind === 'scene' && topic}
        <div class="scene">
          <Scene topic={localizedTopic(topic)} thread={attempt.scene} />
        </div>
        {#if shift}
          <label class="shift">
            <span>{t('lesson.task.shiftLabel', { symbol: shift.symbol })}</span>
            <input type="range" min={shift.min} max={shift.max} step="1" bind:value={attempt.scene.shift} data-testid="scene-shift" />
            <output>{shift.symbol} = {String(attempt.scene.shift).replace('-', '−')}</output>
          </label>
        {/if}
      {:else}
        {#if textual}
          <label class="label" for="exam-answer">{t('practice.exam.label')}</label>
        {:else}
          <p class="label" id="exam-label">{t('practice.exam.label')}</p>
        {/if}
        <div class="field">
          <AnswerInput
            spec={item.input}
            prompt={item.prompt}
            promptId="exam-question"
            long={item.prompt.length > 180}
            near={attempt.near}
            draft={attempt.draft}
            bind:field
            disabled={attempt.busy}
            invalid={!!attempt.error}
            labelledby="exam-question"
            describedby={gap ? (attempt.error ? 'exam-error' : undefined) : attempt.error ? 'exam-question exam-error' : 'exam-question'}
            fieldId="exam-answer"
            signLabel={t('practice.exam.sign')}
            placeholder={item.input.kind === 'numeric' || item.input.kind === 'integer' ? t('practice.exam.placeholder') : undefined}
            enterkeyhint={idx + 1 === total ? 'done' : 'next'}
            onsubmit={() => submit()}
            oninput={() => practice.edited()}
          />
        </div>
      {/if}
      {#if attempt.error}
        <p class="error" id="exam-error" role="alert" data-testid="exam-error">{attempt.error}</p>
      {/if}
      <div class="evidence">
        <Evidence bind:draft={attempt.evidence} disabled={attempt.busy} />
      </div>
      <div class="foot">
        <Button type="submit" variant="primary" disabled={attempt.busy} iconEnd={idx + 1 === total ? 'check' : 'arrow-right'} data-testid="exam-next">
          {idx + 1 === total ? t('practice.exam.finish') : t('practice.exam.next')}
        </Button>
      </div>
      </div>
    </form>
    <p class="note">{t('practice.exam.note')}</p>
  </div>
{:else if attempt}
  <!-- Every item answered: the run is being scored, or scoring failed and can be retried. -->
  <div class="exam" data-testid="exam-finishing">
    <div class="card">
      <p class="eyebrow">{eyebrow}</p>
      <h2 id="exam-question">{t('practice.exam.finishing', { total })}</h2>
      {#if attempt.error}
        <p class="error" id="exam-error" role="alert" data-testid="exam-error">{attempt.error}</p>
      {:else}
        <p class="label" role="status">{t('practice.exam.scoring')}</p>
      {/if}
      <div class="foot">
        <Button variant="primary" disabled={attempt.busy} iconEnd="check" data-testid="exam-finish" onclick={() => void practice.finish()}>
          {t('practice.exam.finish')}
        </Button>
      </div>
    </div>
  </div>
{/if}

<style>
  .exam {
    container: exam / inline-size;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .segments {
    display: flex;
    gap: 2px;
  }

  .seg {
    flex: 1;
    height: 3px;
    border-radius: var(--radius-pill);
    background: var(--progress-track);
  }

  .seg.done {
    background: var(--accent);
  }

  .seg.now {
    background: var(--text-muted);
  }

  .card {
    display: flex;
    flex-direction: column;
    padding: var(--space-6);
    text-align: center;
    justify-content: center;
    min-height: 52vh;
  }

  .ask,
  .reply,
  .program {
    min-width: 0;
  }

  /* A flex column, as the card: margins between the controls keep their size. */
  .ask,
  .reply {
    display: flex;
    flex-direction: column;
  }

  .lines,
  .lead,
  .card.code :is(.ask, .reply) {
    text-align: left;
  }

  .lines,
  .lead {
    white-space: pre-wrap;
  }

  .lead {
    margin-top: var(--space-2);
    overflow-wrap: anywhere;
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .card.code { min-height: 0; }
  .card.code .program { margin-top: var(--space-4); }
  .card.code .foot { justify-content: flex-start; }
  .card.code :global(.choices),
  .card.code :global(.keys) { justify-content: flex-start; }

  @container exam (min-width: 780px) {
    .card.code {
      display: grid;
      grid-template-columns: minmax(0, 5fr) minmax(0, 7fr);
      grid-template-rows: auto 1fr;
      align-content: start;
      column-gap: var(--space-6);
    }

    .code .ask { grid-area: 1 / 1; }
    .code .reply { grid-area: 2 / 1; }
    .card.code .program { grid-area: 1 / 2 / 3 / 3; margin-top: 0; }
  }

  .eyebrow {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  h2 {
    margin-top: var(--space-2);
    color: var(--text-strong);
    overflow-wrap: anywhere;
    font-size: clamp(22px, 3vw, 29px);
    font-weight: var(--weight-medium);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-h2);
  }

  .label {
    margin-top: var(--space-6);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: var(--space-1);
  }

  .field :global(.field) {
    max-width: none;
  }

  .field :global(.field input) {
    min-height: var(--control-h-lg);
  }

  .scene {
    margin-top: var(--space-4);
  }

  .shift {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-top: var(--space-3);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
  }

  .shift span, .shift output { flex: none; white-space: nowrap; }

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

  .error {
    margin-top: var(--space-2);
    color: var(--danger);
    font-size: var(--text-meta);
  }

  .evidence {
    margin-top: var(--space-5);
  }

  .foot {
    display: flex;
    justify-content: center;
    margin-top: var(--space-5);
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .foot :global(.btn) {
    min-height: var(--control-h-lg);
    padding-inline: var(--space-5);
  }

  @media (max-width: 649px) {
    .card {
      padding: var(--space-5) var(--space-4);
    }

    .foot :global(.btn) {
      width: 100%;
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
