<script lang="ts">
  // One question at a time, no help of any kind (no hints, no repair, no verdict until the run
  // is finished): segmented progress, the answer controls the item's InputSpec asks for, the
  // explorer for an item answered in a scene. What is entered is kept with the run for Resume.
  import { content } from '../../lib/bridge/content'
  import { t } from '../../lib/i18n'
  import { Button, Evidence } from '../../lib/ui'
  import AnswerInput from '../lesson/AnswerInput.svelte'
  import Scene from '../lesson/Scene.svelte'
  import { SHIFT } from '../lesson/session'
  import { itemTopic, kindLabel, MIXED, practice } from './practice.svelte'

  const attempt = $derived(practice.attempt)
  const item = $derived(attempt?.status.current ?? null)
  const idx = $derived(attempt?.status.cursor ?? 0)
  const total = $derived(attempt?.status.total ?? 0)
  // A mixed check names each item's own topic (its `source` pack).
  const topic = $derived(attempt ? content.topic(itemTopic(attempt.topic, item)) : undefined)
  const eyebrow = $derived(attempt?.topic === MIXED ? `${kindLabel('mixed')} · ${topic?.title ?? ''}` : (topic?.title ?? attempt?.topic ?? ''))
  const shift = $derived(item?.input.kind === 'scene' && topic ? SHIFT[topic.id] : undefined)
  /** A text field (numbers, expressions) has its own label; choices are labelled by the question. */
  const textual = $derived(item?.input.kind === 'numeric' || item?.input.kind === 'integer' || item?.input.kind === 'expression')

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

{#if attempt && item}
  <!-- Focus moves between questions, so the new question is announced here (polite, whole text). -->
  <div class="sr-only" role="status" aria-live="polite" aria-atomic="true">
    {t('practice.exam.progress', { n: idx + 1, total })}. {item.prompt}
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

    <form class="card" bind:this={form} onsubmit={submit} novalidate>
      <p class="eyebrow" data-testid="exam-topic">{eyebrow}</p>
      <h2 id="exam-question">{item.prompt}</h2>
      {#if item.input.kind === 'scene' && topic}
        <div class="scene">
          <Scene {topic} thread={attempt.scene} />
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
            draft={attempt.draft}
            bind:field
            disabled={attempt.busy}
            invalid={!!attempt.error}
            labelledby="exam-question"
            describedby={attempt.error ? 'exam-question exam-error' : 'exam-question'}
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
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-1);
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
    font-size: var(--text-task);
    font-weight: var(--weight-semibold);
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
    justify-content: flex-end;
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
</style>
