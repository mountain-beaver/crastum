<script lang="ts">
  // The card of a practice in the conversation (DESIGN_SYSTEM.md 4.2). State lives in the flow,
  // so the card can unmount and come back as it was; the consent sheet belongs to the screen.
  // Focus: when the control the learner used disappears, the next useful one takes it. A change
  // that arrives while the learner is elsewhere (the composer) never pulls focus back.
  import { tick, untrack } from 'svelte'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { t, tn } from '../../lib/i18n'
  import { Button, Icon } from '../../lib/ui'
  import MicroCheckStep from './MicroCheckStep.svelte'
  import type { PracticeFlow } from './practice.svelte'

  interface Props {
    flow: PracticeFlow
    /** Opens Settings, Models. */
    onconnect: () => void
    /** Opens Review. */
    onreview: () => void
    /** The card closed or finished: the learner goes on in the composer. */
    oncontinue: () => void
  }

  let { flow, onconnect, onreview, oncontinue }: Props = $props()

  const uid = $props.id()
  const step = $derived(flow.step)
  const grading = $derived(step?.kind === 'explain' && step.grading)
  /** A consent for an explain answer keeps its question on the screen. */
  const view = $derived(
    flow.phase === 'idle' || flow.phase === 'summary' || flow.phase === 'failed'
      ? flow.phase
      : flow.phase === 'open' || (flow.phase === 'consent' && grading)
        ? 'step'
        : 'waiting',
  )
  const summary = $derived(flow.summary)

  /** How far the step on the screen is: a change of it may remove the control in use. */
  const stage = $derived.by(() => {
    if (view !== 'step' || !step) return ''
    if (step.status !== 'open') return 'done'
    if (step.kind === 'core') return step.session ? 'answer' : step.error ? 'unavailable' : 'loading'
    return step.grading ? 'grading' : step.code ? 'failed' : 'answer'
  })
  const screen = $derived(`${view}/${view === 'step' ? flow.index : ''}/${stage}`)

  let root: HTMLElement | undefined = $state()
  /** The learner is working in this card. */
  let engaged = false
  let shown = ''

  $effect.pre(() => {
    const now = screen
    untrack(() => {
      const before = shown
      shown = now
      if (before && before !== now && (engaged || root?.contains(document.activeElement))) void tick().then(() => moveFocus(before, now))
    })
  })

  function moveFocus(from: string, to: string) {
    if (!root) return
    const active = document.activeElement
    const here = active !== null && active !== document.body && root.contains(active)
    const [fromView, fromIndex] = from.split('/')
    const [toView, toIndex, toStage] = to.split('/')
    const arrived = fromView !== toView || fromIndex !== toIndex
    const find = (selector: string) => root?.querySelector<HTMLElement>(selector)
    const id = (name: string) => find(`[data-testid=${name}]`)
    let next: HTMLElement | null | undefined
    if (toView === 'waiting') next = id('check-cancel')
    else if (toView === 'failed') next = id('check-connect') ?? id('check-retry')
    else if (toView === 'summary') next = find('h3')
    else if (toView !== 'step') return
    else if (arrived) next = id('check-prompt') ?? id('check-retry')
    // The help panel moves focus to the solution it has just shown.
    else if (toStage === 'done') next = here && active.closest('[data-testid=help-panel]') ? null : id('check-next')
    else if (here) return
    else if (toStage === 'grading') next = id('check-cancel')
    else if (toStage === 'failed' || toStage === 'unavailable') next = id('check-retry')
    else next = find('textarea, input, .chip') ?? id('check-prompt')
    next?.focus()
  }

  function cancel() {
    flow.cancel()
    if (flow.phase === 'idle') oncontinue()
  }

  function close() {
    flow.close()
    oncontinue()
  }

  /** Escape leaves what has nothing to lose: a wait, a failure, the result. */
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented) return
    if (view === 'waiting' || grading) cancel()
    else if (view === 'failed') close()
    else if (view === 'summary') oncontinue()
    else return
    e.preventDefault()
    e.stopPropagation()
  }
</script>

<svelte:document
  onpointerdown={(e) => {
    if (!root?.contains(e.target as Node)) engaged = false
  }}
/>

<div
  bind:this={root}
  data-testid="micro-check"
  data-phase={flow.phase}
  onfocusin={() => (engaged = true)}
  onfocusout={(e) => {
    if (e.relatedTarget && !root?.contains(e.relatedTarget as Node)) engaged = false
  }}
>
  {#if view !== 'idle'}
    <!-- Escape from any control inside; the region itself takes no focus. -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <section class="card" aria-labelledby="{uid}-title" {onkeydown}>
      <header class="head">
        <h3 id="{uid}-title" tabindex="-1">{view === 'summary' ? t('lesson.check.done') : t('lesson.check.title')}</h3>
        {#if view === 'step'}
          <p class="progress" data-testid="check-progress">{t('lesson.check.progress', { n: flow.index + 1, total: flow.steps.length })}</p>
        {/if}
      </header>

      {#if view === 'waiting'}
        <div role="status">
          <p class="lead">
            <span class="pulse" aria-hidden="true"></span>
            <span>{flow.phase === 'consent' ? t('lesson.check.consent') : t('lesson.check.preparing')}</span>
          </p>
          {#if flow.phase === 'preparing'}<p class="quiet">{t('lesson.check.preparingLine')}</p>{/if}
        </div>
        <div class="actions">
          <Button variant="quiet" data-testid="check-cancel" onclick={cancel}>{t('lesson.check.cancel')}</Button>
        </div>
      {:else if view === 'failed'}
        <div role="alert">
          {#if flow.code === 'needs_model'}
            <p class="lead">{t('lesson.check.noModel')}</p>
          {:else}
            <p class="lead">{t('lesson.check.failed')}</p>
            <p class="quiet">{reasonLine(flow.code)}</p>
          {/if}
        </div>
        <div class="actions">
          {#if flow.code === 'needs_model'}
            <Button variant="primary" data-testid="check-connect" onclick={onconnect}>{t('lesson.check.connect')}</Button>
          {:else}
            <Button variant="secondary" icon="refresh-cw" data-testid="check-retry" onclick={() => void flow.again()}>{t('lesson.check.retry')}</Button>
          {/if}
          <Button variant="quiet" data-testid="check-close" onclick={close}>{t('lesson.check.close')}</Button>
        </div>
      {:else if view === 'step'}
        {#key step}
          <MicroCheckStep {flow} />
        {/key}
      {:else}
        <div class="summary" role="status" data-testid="check-summary">
          {#if summary.total > 0}
            <p class="score">{t('lesson.check.solved', { n: summary.independent, total: summary.total })}</p>
          {/if}
          {#if summary.helped}<p class="quiet">{tn('lesson.check.helped', summary.helped)}</p>{/if}
          {#if summary.retried}<p class="quiet">{tn('lesson.check.retried', summary.retried)}</p>{/if}
          {#if summary.skipped}<p class="quiet">{tn('lesson.check.skipped', summary.skipped)}</p>{/if}
          {#if summary.explained}<p class="quiet">{tn('lesson.check.explained', summary.explained)}</p>{/if}
        </div>
        {#if summary.addedToReview > 0}
          <div class="review">
            <p data-testid="check-review"><Icon name="calendar-days" /><span>{tn('lesson.check.review', summary.addedToReview)}</span></p>
            <Button variant="quiet" iconEnd="arrow-right" data-testid="check-open-review" onclick={onreview}>{t('lesson.check.openReview')}</Button>
          </div>
        {/if}
        <div class="actions">
          <Button variant="secondary" data-testid="check-continue" onclick={oncontinue}>{t('lesson.check.continue')}</Button>
          <Button variant="quiet" data-testid="check-again" onclick={() => void flow.again()}>{t('lesson.check.again')}</Button>
        </div>
      {/if}
    </section>
  {/if}
</div>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
    padding: var(--space-4) var(--space-5) var(--space-5);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-2xl);
    background: var(--surface);
    box-shadow: var(--shadow-1);
    overflow-wrap: anywhere;
    animation: card-in var(--fade-base) var(--ease-out);
  }

  @keyframes card-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }

  @keyframes card-fade {
    from {
      opacity: 0;
    }
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-1) var(--space-3);
  }

  h3 {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-semibold);
  }

  h3:focus-visible {
    outline-offset: 4px;
    border-radius: var(--radius-sm);
  }

  .progress {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-variant-numeric: tabular-nums;
  }

  .lead {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    color: var(--text-strong);
    font-size: var(--text-body);
    line-height: var(--leading-body);
  }

  .quiet {
    color: var(--text-muted);
    font-size: var(--text-small);
    line-height: var(--leading-body);
  }

  .pulse {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: var(--radius-pill);
    background: var(--accent);
    animation: pulse var(--dur-pulse) var(--ease-move) infinite;
  }

  @keyframes pulse {
    50% {
      opacity: 0.3;
    }
  }

  .summary {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .summary:not(:has(*)) {
    display: none;
  }

  .score {
    color: var(--text-strong);
    font-size: var(--text-h2);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-h2);
  }

  .review {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-1) var(--space-3);
    padding-top: var(--space-2);
    border-top: var(--border) solid var(--line);
  }

  .review p {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text);
    font-size: var(--text-small);
  }

  .review p :global(.icon) {
    flex: none;
    width: var(--icon);
    height: var(--icon);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  @media (max-width: 649px) {
    .card {
      padding: var(--space-3) var(--space-4) var(--space-4);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .card {
      animation-name: card-fade;
    }

    .pulse {
      animation: none;
    }
  }
</style>
