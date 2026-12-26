<script lang="ts">
  // The goal and its pace, then the next step with the one button that goes on.
  import { t, tn } from '../../lib/i18n'
  import { isLesson } from '../../lib/lessons/registry'
  import { router } from '../../lib/router/router.svelte'
  import { Button, IconButton } from '../../lib/ui'
  import { practice } from '../practice/practice.svelte'
  import { forecast, nextStep } from './overview.svelte'
  import { evidenceOf, goalLabel, openLesson, planStore, planUi, topicDone } from './plan.svelte'
  import { topicTitle } from './view'

  const settings = $derived(planStore.settings)
  const weeks = $derived(forecast(planStore.order, planStore.budget).weeks)
  const step = $derived(nextStep())
  const current = $derived(planStore.current)
  const allDone = $derived(planStore.order.length > 0 && planStore.order.every((id) => topicDone(evidenceOf(id))))

  /** The final check runs over topics; a goal made of lessons has none. */
  const lessons = $derived(planStore.order.some(isLesson))

  let editButton: HTMLButtonElement | undefined = $state()

  // Undo (header or toast) moves focus to Edit plan, see undoPlan (E8).
  $effect(() => {
    const el = editButton
    planUi.editButton = el
    return () => {
      if (planUi.editButton === el) planUi.editButton = undefined
    }
  })

  function finalCheck() {
    if (practice.request({ kind: 'exam' })) router.go('practice', 'training')
  }
</script>

<section class="strip" aria-label={t('plan.strip.label')} data-testid="plan-strip">
  <div class="goal">
    <p class="eyebrow">{t('plan.strip.goal')}</p>
    <div class="line">
      <h2 data-testid="plan-goal">{goalLabel(settings.goal)}</h2>
      <IconButton bind:element={editButton} icon="pencil-line" size="sm" label={t('plan.edit')} onclick={() => (planStore.sheet = 'edit')} />
    </div>
    <p class="meta" data-testid="plan-pace">
      <span>{tn('plan.strip.pace', settings.days, { minutes: settings.minutes })}</span>
      {#if weeks > 0}
        <span aria-hidden="true">·</span>
        <span data-testid="plan-horizon">{tn('plan.strip.weeks', weeks)}</span>
      {/if}
    </p>
  </div>

  <div class="next" data-testid="next-step">
    <div class="what">
      {#if !current}
        <p class="title">{t('plan.strip.ownTitle')}</p>
        <p class="meta">{t('plan.strip.ownLine')}</p>
      {:else if allDone}
        <p class="title">{t('plan.strip.done')}</p>
        {#if !lessons}<p class="meta">{t('plan.strip.doneLine')}</p>{/if}
      {:else}
        <p class="eyebrow">{t('plan.strip.next')}</p>
        <p class="title">{step?.title ?? topicTitle(current.topic)}</p>
        {#if step}<p class="meta">{topicTitle(step.topic)}</p>{/if}
      {/if}
    </div>
    {#if current && !(allDone && lessons)}
      <Button variant="primary" iconEnd="arrow-right" onclick={() => (allDone && !lessons ? finalCheck() : openLesson(step?.topic ?? current.topic))}>
        {allDone && !lessons ? t('plan.checks.final') : t('plan.strip.continue')}
      </Button>
    {/if}
  </div>
</section>

<style>
  .strip {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4) var(--space-6);
    margin-bottom: var(--space-4);
    padding: var(--space-4) var(--space-5);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-2xl);
    background: var(--surface);
    box-shadow: var(--shadow-1);
  }

  .goal {
    flex: 1 1 220px;
    min-width: 0;
  }

  .next {
    display: flex;
    flex: 2 1 320px;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3) var(--space-4);
    min-width: 0;
    padding-left: var(--space-6);
    border-left: var(--border) solid var(--line-strong);
  }

  .what {
    flex: 1 1 200px;
    min-width: 0;
  }

  .eyebrow,
  .meta {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    column-gap: var(--space-1);
  }

  .line {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  h2,
  .title {
    min-width: 0;
    color: var(--text-strong);
    font-size: var(--text-lead);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-h2);
    overflow-wrap: anywhere;
  }

  @media (max-width: 799px) {
    .next {
      flex-basis: 100%;
      padding: var(--space-3) 0 0;
      border-left: 0;
      border-top: var(--border) solid var(--line-strong);
    }

    .goal {
      flex-basis: 100%;
    }

    .next :global(.btn) {
      flex: 1 0 auto;
    }
  }

  @media (max-width: 649px) {
    .strip {
      padding: var(--space-4);
    }
  }
</style>
