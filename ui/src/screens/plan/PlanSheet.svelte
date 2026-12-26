<script lang="ts">
  // Edit plan, its preview and the placement preview, all in one sheet (D-53): right side on
  // desktop, bottom sheet on phones. Nothing changes until Apply.
  import { tick, untrack } from 'svelte'
  import { content } from '../../lib/bridge/content'
  import type { TopicId } from '../../lib/demo'
  import { t } from '../../lib/i18n'
  import { Button, Chip, Icon, Segmented, Sheet, Tag } from '../../lib/ui'
  import {
    applyPlacementOrder,
    applyPlan,
    budget,
    buildWeeks,
    DAY_OPTIONS,
    matchGoal,
    MINUTE_OPTIONS,
    normalizeGoal,
    orderFor,
    planStore,
    type PlanSettings,
    goalLabel,
  } from './plan.svelte'
  import { topicTitle } from './view'

  let open = $state(false)
  /** Kept while the sheet closes, so its content does not change during the exit animation. */
  let kind = $state<'edit' | 'placement'>('edit')
  let step = $state<'edit' | 'preview'>('edit')
  let draft = $state<PlanSettings>({ ...planStore.settings })
  let previewHeading: HTMLElement | undefined = $state()

  // The store asks for a sheet; local state follows and resets the form on every opening.
  $effect(() => {
    const want = planStore.sheet
    untrack(() => {
      if (!want) {
        open = false
        return
      }
      if (!open) {
        kind = want
        step = 'edit'
        draft = { ...planStore.settings, topics: [...planStore.settings.topics] }
      }
      open = true
    })
  })

  const goals = content.planGoals()
  // Phones would open the keyboard on every opening; there the sheet starts at its first control.
  const focusGoal = typeof matchMedia === 'function' && matchMedia('(pointer: fine)').matches
  const match = $derived(matchGoal(draft.goal))
  const goalText = $derived(normalizeGoal(draft.goal))
  /** Starting topics kept for a goal of the learner's own: the offered built-in topics the learner left checked. */
  const kept = $derived(match.kind === 'new' ? match.closest.filter((id) => draft.topics.includes(id)) : [])
  /** The settings the form would apply. */
  const candidate = $derived<PlanSettings>({
    goal: match.kind === 'known' ? match.goal : goalText,
    track: match.kind === 'known' ? match.goal : '',
    topics: kept,
    days: draft.days,
    minutes: draft.minutes,
  })
  const preview = $derived(buildWeeks(orderFor(candidate.track, null, candidate.topics)))
  const draftBudget = $derived(budget(draft.days, draft.minutes))
  const changed = $derived(
    candidate.goal !== planStore.settings.goal ||
      candidate.track !== planStore.settings.track ||
      candidate.topics.join() !== planStore.settings.topics.join() ||
      candidate.days !== planStore.settings.days ||
      candidate.minutes !== planStore.settings.minutes ||
      (planStore.passed?.length ?? 0) > 0,
  )
  const canApply = $derived(changed && goalText !== '')
  const placementWeeks = $derived(planStore.placementWeeks(planStore.placementDraft))
  const title = $derived(
    kind === 'placement' ? t('plan.placement.title') : step === 'edit' ? t('plan.sheet.edit') : t('plan.sheet.preview'),
  )

  const subjectOf = (id: TopicId) => {
    const topic = content.topic(id)
    return topic ? content.subject(topic.subject).name : ''
  }

  async function toPreview() {
    step = 'preview'
    await tick()
    previewHeading?.focus({ preventScroll: true })
  }

  async function backToEdit() {
    step = 'edit'
    await tick()
    document.getElementById('plan-goal-input')?.focus({ preventScroll: true })
  }

  /** A new goal text starts from all the topics that match it; the applied goal keeps its own choice. */
  function setGoal(text: string) {
    draft.goal = text
    const next = matchGoal(text)
    const same = normalizeGoal(text) === planStore.settings.goal
    draft.topics = next.kind === 'new' ? (same ? [...planStore.settings.topics] : [...next.closest]) : []
  }

  function keep(id: TopicId, on: boolean) {
    draft.topics = on ? [...draft.topics, id] : draft.topics.filter((x) => x !== id)
  }

  function goalKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && goalText) {
      e.preventDefault()
      toPreview()
    }
  }

  function close() {
    planStore.sheet = null
  }


  /** Runs once per opening: the sheet is closing after the first Apply (the panel is inert too). */
  function apply() {
    if (!open || planStore.sheet === null) return
    if (kind === 'placement') applyPlacementOrder(planStore.placementDraft)
    else if (canApply) applyPlan(candidate)
    else return
    close()
  }
</script>

<Sheet bind:open {title} onclose={close}>
  {#if kind === 'edit' && step === 'edit'}
    <div class="form">
      <div class="field">
        <label class="name" for="plan-goal-input">{t('plan.sheet.goal')}</label>
        <input
          id="plan-goal-input"
          class="text"
          type="text"
          autocomplete="off"
          maxlength="120"
          placeholder={t('plan.sheet.goalPlaceholder')}
          aria-describedby="plan-goal-hint"
          data-initial-focus={focusGoal ? '' : undefined}
          value={goalLabel(draft.goal)}
          oninput={(e) => setGoal(e.currentTarget.value)}
          onkeydown={goalKey}
        />
        <p class="hint" id="plan-goal-hint">{t('plan.sheet.goalHint')}</p>
        <div class="suggest" role="group" aria-label={t('plan.sheet.suggestions')}>
          {#each goals as g, i (g)}
            <Chip
              toggle
              state={match.kind === 'known' && match.goal === g ? 'selected' : 'idle'}
              data-initial-focus={!focusGoal && i === 0 ? '' : undefined}
              onclick={() => setGoal(g)}
            >
              {goalLabel(g)}
            </Chip>
          {/each}
        </div>
      </div>
      <div class="field">
        <span class="name" id="plan-days-name">{t('plan.sheet.days')}</span>
        <div class="stepper" role="group" aria-labelledby="plan-days-name">
          <Button
            aria-label={t('plan.sheet.daysLess')}
            disabled={draft.days <= DAY_OPTIONS[0]}
            onclick={() => (draft.days -= 1)}>−</Button
          >
          <span class="value" role="status" data-testid="plan-days">{t('plan.sheet.daysValue', { n: draft.days })}</span>
          <Button
            aria-label={t('plan.sheet.daysMore')}
            disabled={draft.days >= DAY_OPTIONS[DAY_OPTIONS.length - 1]}
            onclick={() => (draft.days += 1)}>+</Button
          >
        </div>
      </div>
      <div class="field minutes">
        <span class="name" aria-hidden="true">{t('plan.sheet.minutes')}</span>
        <Segmented
          value={String(draft.minutes)}
          onchange={(v) => (draft.minutes = Number(v))}
          label={t('plan.sheet.minutes')}
          options={MINUTE_OPTIONS.map((n) => ({ value: String(n), label: String(n) }))}
        />
      </div>
    </div>
  {:else if kind === 'edit'}
    <h3 class="goal" tabindex="-1" bind:this={previewHeading}>{goalLabel(candidate.goal)}</h3>
    <p class="sum">
      {t('plan.sheet.summary', { days: draft.days, minutes: draft.minutes, total: draftBudget.total })}
    </p>
    <p class="muted">{t('plan.sheet.budget', { study: draftBudget.study, free: draftBudget.free })}</p>
    {#if match.kind === 'new'}
      <p class="note newtopic" data-testid="plan-new-topic">
        <Icon name="info" />
        <span><strong>{t('plan.sheet.newTopic')}.</strong> {t('plan.sheet.newTopicNote')}</span>
      </p>
      {#if match.closest.length}
        <fieldset class="field start">
          <legend class="name">{t('plan.sheet.closest')}</legend>
          <p class="hint">{t('plan.sheet.closestHint')}</p>
          {#each match.closest as id (id)}
            <label class="choice">
              <input
                type="checkbox"
                name="plan-start"
                value={id}
                checked={kept.includes(id)}
                onchange={(e) => keep(id, e.currentTarget.checked)}
              />
              <span class="what">
                <span class="topic">{topicTitle(id)}</span>
                <span class="step">{subjectOf(id)}</span>
              </span>
            </label>
          {/each}
        </fieldset>
      {:else}
        <p class="field start none" data-testid="plan-no-match">
          <strong>{t('plan.sheet.noMatch')}</strong>
          <span class="hint">{t('plan.sheet.noMatchHint')}</span>
        </p>
      {/if}
      {#if kept.length}
        <ol class="weeks" role="list" aria-label={t('plan.sheet.startWeeks')}>
          {#each preview as w (w.week)}
            <li>
              <span class="wk">{t('plan.sheet.week', { week: w.week })}</span>
              <span class="what">
                <span class="topic">{topicTitle(w.topic)}</span>
                <span class="step">{w.step}</span>
              </span>
            </li>
          {/each}
        </ol>
      {/if}
      <p class="note">
        <Icon name="info" />
        <span>
          {#if !changed}{t('plan.sheet.unchanged')}
          {:else if !kept.length}{t('plan.sheet.applyEmpty')}
          {:else}{t('plan.sheet.note')}{/if}
        </span>
      </p>
    {:else}
      <ol class="weeks" role="list" aria-label={t('plan.sheet.weeks')}>
        {#each preview as w (w.week)}
          <li>
            <span class="wk">{t('plan.sheet.week', { week: w.week })}</span>
            <span class="what">
              <span class="topic">{topicTitle(w.topic)}</span>
              <span class="step">{w.step}</span>
            </span>
          </li>
        {/each}
        <li class="final">
          <span class="wk"><Icon name="target" /></span>
          <span class="what"><span class="topic">{t('plan.sheet.final')}</span></span>
        </li>
      </ol>
      <p class="note">
        <Icon name="info" />
        <span>{changed ? t('plan.sheet.note') : t('plan.sheet.unchanged')}</span>
      </p>
    {/if}
  {:else}
    <p class="muted">{t('plan.placement.intro')}</p>
    <ol class="weeks" role="list" aria-label={t('plan.sheet.weeks')}>
      {#each placementWeeks as w (w.week)}
        <li>
          <span class="wk">{t('plan.sheet.week', { week: w.week })}</span>
          <span class="what">
            <span class="topic">{topicTitle(w.topic)}</span>
            <span class="step">{w.step}</span>
          </span>
          {#if planStore.placementDraft.includes(w.topic)}<Tag tone="success">{t('plan.placement.passed')}</Tag>{/if}
        </li>
      {/each}
    </ol>
  {/if}

  {#snippet footer()}
    {#if kind === 'placement'}
      <Button onclick={close}>{t('plan.placement.keep')}</Button>
      <Button variant="primary" disabled={!planStore.placementDraft.length} onclick={apply}>{t('plan.placement.apply')}</Button>
    {:else if step === 'edit'}
      <Button onclick={close}>{t('plan.sheet.cancel')}</Button>
      <Button variant="primary" iconEnd="arrow-right" disabled={!goalText} onclick={toPreview}>{t('plan.sheet.toPreview')}</Button>
    {:else}
      <Button onclick={backToEdit}>{t('plan.sheet.back')}</Button>
      <Button variant="primary" disabled={!canApply} onclick={apply}>{t('plan.sheet.apply')}</Button>
    {/if}
  {/snippet}
</Sheet>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .name {
    margin-bottom: var(--space-1);
    padding: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .text {
    min-height: var(--control-h);
    padding: 0 var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-strong);
    font-size: var(--text-small);
  }

  .text::placeholder {
    color: var(--text-muted);
  }

  .hint {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .suggest {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }

  .newtopic {
    margin-top: var(--space-4);
  }

  .start {
    margin-top: var(--space-4);
  }

  /* Phone keyboards: 16 px stops the browser zooming the page on focus. */
  @media (pointer: coarse) {
    .text {
      font-size: 16px;
    }
  }

  fieldset.field {
    margin: 0;
    padding: 0;
    border: 0;
  }

  .choice {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--control-h);
    padding: var(--space-2) var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--surface);
    color: var(--text);
    font-size: var(--text-small);
    cursor: pointer;
  }

  .choice + .choice {
    margin-top: var(--space-2);
  }

  .choice:has(input:checked) {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .choice input {
    margin: 0;
    accent-color: var(--accent);
  }

  .none {
    gap: var(--space-1);
  }

  .none strong {
    color: var(--text);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .choice:has(input:focus-visible) {
    outline: var(--focus-width) solid var(--focus-ring);
    outline-offset: var(--focus-offset);
  }

  .stepper {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .stepper :global(.btn) {
    min-width: var(--hit);
    font-size: var(--text-h2);
  }

  .value {
    min-width: 72px;
    color: var(--text);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
    text-align: center;
  }

  .minutes {
    align-items: flex-start;
  }

  .minutes :global(button) {
    min-width: var(--hit);
  }

  @media (hover: hover) {
    .choice:hover {
      border-color: var(--control-border-strong);
    }
  }

  .goal {
    color: var(--text-strong);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
  }

  .goal:focus-visible {
    outline-offset: 4px;
  }

  .sum {
    margin-top: var(--space-1);
    color: var(--text);
    font-size: var(--text-small);
  }

  .muted {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .weeks {
    margin: var(--space-4) 0;
    border-top: var(--border) solid var(--line);
  }

  .weeks li {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) 0;
    border-bottom: var(--border) solid var(--line);
  }

  .wk {
    display: flex;
    flex: none;
    align-items: center;
    width: 56px;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .wk :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .what {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .topic {
    color: var(--text);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .step {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .note {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .note :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    margin-top: 2px;
  }
</style>
