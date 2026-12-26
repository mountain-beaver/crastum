<script lang="ts">
  // The plan as a line by weeks, the linear equivalent of the map: every topic with its state,
  // what it builds on and its tasks. The weeks are an estimate from what is left and the pace.
  import { packIdOf } from '../../lib/data/app.svelte'
  import type { TopicId } from '../../lib/demo'
  import { t, tn } from '../../lib/i18n'
  import { isLesson } from '../../lib/lessons/registry'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Empty, Icon, Row, Tag } from '../../lib/ui'
  import { practice, type PracticeKind } from '../practice/practice.svelte'
  import { categoryName } from './map.svelte'
  import MapsNotice from './MapsNotice.svelte'
  import Mark from './Mark.svelte'
  import OtherMaps from './OtherMaps.svelte'
  import { forecast, nextStep } from './overview.svelte'
  import { evidenceOf, matchGoal, openLesson, planStore, topicDone } from './plan.svelte'
  import Section from './Section.svelte'
  import { topicSheet } from './sheet.svelte'
  import { routeGroups, statusText, taskName, topicCards, topicTitle, type TopicCard } from './view'

  const uid = $props.id()
  const cards = $derived(new Map(topicCards().map((c) => [c.id as string, c])))
  const route = $derived(forecast(planStore.order, planStore.budget))
  const groups = $derived(routeGroups(route.stops))
  const outside = $derived([...cards.values()].filter((c) => !c.inPlan))
  const next = $derived(nextStep())
  const current = $derived(planStore.current && !topicDone(evidenceOf(planStore.current.topic)) ? planStore.current.topic : null)

  /** Topics the learner opened or closed; the current one is open by itself. */
  let toggled: Record<string, boolean> = $state({})
  const isOpen = (id: string) => toggled[id] ?? id === current

  /** The goal is one of the learner's own: with topics kept, with matches left out, or with no match at all. */
  const ownGoal = $derived.by(() => {
    if (planStore.weeks.length) return 'plan.route.startingPoint'
    const match = matchGoal(planStore.settings.goal)
    return match.kind === 'new' && match.closest.length ? 'plan.route.leftOut' : 'plan.route.noTopics'
  })
  const lead = $derived(
    [
      t('plan.route.budget', planStore.budget),
      planStore.startingPoint ? t(ownGoal, { goal: planStore.settings.goal }) : '',
      planStore.passed?.length ? t('plan.route.placementApplied') : '',
    ]
      .filter(Boolean)
      .join(' '),
  )

  const weekName = (week: number | null) => (week === null ? t('plan.route.finished') : week === 1 ? t('plan.route.thisWeek') : t('plan.route.week', { n: week }))

  function check(kind: PracticeKind) {
    if (practice.request({ kind })) router.go('practice', 'training')
  }

  function practise(topic: TopicId) {
    if (practice.request({ kind: 'review', topic })) router.go('practice', 'training')
  }

  let list: HTMLDivElement | undefined = $state()
</script>

{#snippet topic(c: TopicCard, through: number | null)}
  {@const open = isOpen(c.id)}
  <li class="stop" class:current={c.id === current} class:done={c.status.kind === 'done'} data-testid="route-stop" data-topic={c.id} data-state={c.status.kind}>
    <span class="marker" aria-hidden="true">
      {#if c.status.kind === 'done'}<Icon name="check" />{:else if c.position}{c.position}{:else}<Icon name="circle-dashed" />{/if}
    </span>
    <div class="card">
      <div class="head">
        <h3>
          <button type="button" class="toggle" aria-expanded={open} aria-controls="{uid}-{c.id}" onclick={() => (toggled[c.id] = !open)}>
            <span>{c.title}</span>
            <Icon name={open ? 'chevron-up' : 'chevron-down'} />
          </button>
        </h3>
        {#if c.id === current}<Tag tone="current">{t('plan.route.current')}</Tag>{/if}
      </div>
      <p class="state">
        <span data-testid="route-state">{statusText(c.status)}</span>
        {#each c.requires as r (r)}<span>{t('plan.topic.buildsOn', { topic: topicTitle(r) })}</span>{/each}
        {#if through}<span>{t('plan.route.through', { n: through })}</span>{/if}
      </p>
      {#if !open && c.tasks.length}
        <div class="squares">
          {#each c.tasks as n (n.id)}
            <Mark category={n.category} weak={n.weak} task={n.id} label={taskName(n)} next={next?.topic === c.id && next.task === n.id} />
          {/each}
        </div>
      {/if}
      <div class="fold" class:open id="{uid}-{c.id}">
        <div class="inner" inert={!open}>
          {#if c.tasks.length}
            <ul class="tasks" aria-label={t('plan.route.tasks', { topic: c.title })}>
              {#each c.tasks as n (n.id)}
                {@const isNext = next?.topic === c.id && next.task === n.id}
                <li>
                  <button type="button" class="task" data-testid="route-task" data-task={n.id} aria-haspopup="dialog" onclick={() => topicSheet.open(packIdOf(c.id), n.id)}>
                    <Mark category={n.category} weak={n.weak} next={isNext} />
                    <span class="name">{n.title}</span>
                    <span class="what">
                      {#if isNext}<span class="next">{t('plan.strip.next')}</span>{/if}
                      <span>{categoryName(n.category)}{n.weak ? `, ${t('plan.task.fading')}` : ''}</span>
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
          <div class="actions">
            {#if c.id === current}
              <Button iconEnd="arrow-right" onclick={() => openLesson(c.id)}>{t('plan.strip.continue')}</Button>
            {/if}
            {#if c.id !== current}<Button onclick={() => openLesson(c.id)}>{t('plan.route.openTopic')}</Button>{/if}
            {#if !isLesson(c.id)}<Button variant="ghost" onclick={() => practise(c.id as TopicId)}>{t('plan.route.practice')}</Button>{/if}
            <Button variant="ghost" aria-haspopup="dialog" onclick={() => topicSheet.open(packIdOf(c.id))}>{t('plan.route.topicMap')}</Button>
          </div>
        </div>
      </div>
    </div>
  </li>
{/snippet}

<div class="route" data-testid="route" bind:this={list} tabindex="-1">
  <p class="lead" data-testid="route-lead">{lead}</p>
  <MapsNotice onread={() => list?.focus({ preventScroll: true })} />

  {#each groups as g (g.week)}
    <section class="group" aria-labelledby="{uid}-week-{g.week}" data-testid="route-week">
      <h2 id="{uid}-week-{g.week}">{weekName(g.week)}</h2>
      <ol>
        {#each g.stops as s (s.topic)}
          {@render topic(cards.get(s.topic)!, s.from !== null && s.to !== null && s.to > s.from ? s.to : null)}
        {/each}
      </ol>
    </section>
  {:else}
    <Empty title={t('plan.route.emptyTitle')} line={t('plan.route.emptyLine')} />
  {/each}
  {#if route.weeks > 0}<p class="estimate">{tn('plan.route.estimate', route.weeks)}</p>{/if}

  <!-- Checks run over topics; a goal made of lessons has none of its own. -->
  {#if planStore.weeks.length && !planStore.order.some(isLesson)}
    <Section title={t('plan.checks.title')} list>
      <Row icon="clipboard-check" title={t('plan.checks.quick')} fact={t('plan.checks.quickFact')} onclick={() => check('quick')} />
      <Row icon="scan-eye" title={t('plan.checks.placement')} fact={t('plan.checks.placementFact')} onclick={() => check('placement')} />
      <Row icon="target" title={t('plan.checks.final')} fact={t('plan.checks.finalFact')} onclick={() => check('exam')} />
    </Section>
  {/if}

  {#if outside.length}
    <section class="group" aria-labelledby="{uid}-outside">
      <h2 id="{uid}-outside">{t('plan.topic.outside')}</h2>
      <ol>
        {#each outside as c (c.id)}{@render topic(c, null)}{/each}
      </ol>
    </section>
  {/if}
  <OtherMaps />
</div>

<style>
  .route {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  .route:focus-visible {
    outline-offset: 4px;
  }

  .route :global(.section) {
    margin-bottom: 0;
  }

  .lead,
  .estimate {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .estimate {
    margin-top: calc(-1 * var(--space-3));
    font-size: var(--text-meta);
  }

  h2 {
    margin-bottom: var(--space-3);
    font-size: var(--text-h2);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-h2);
  }

  ol,
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .stop {
    position: relative;
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr);
    gap: var(--space-3);
    padding-bottom: var(--space-3);
  }

  /* The line runs from one marker to the next. */
  .stop:not(:last-child)::before {
    content: '';
    position: absolute;
    top: 38px;
    bottom: 0;
    left: 13px;
    border-left: var(--border) solid var(--line-strong);
  }

  .marker {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    margin-top: var(--space-3);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-variant-numeric: tabular-nums;
  }

  .current .marker {
    border-color: var(--accent);
    color: var(--accent-text);
  }

  .done .marker {
    border-color: var(--success);
    color: var(--success);
  }

  .card {
    min-width: 0;
    padding: var(--space-3) 0;
  }

  .current .card {
    padding: var(--space-3) var(--space-4) var(--space-4);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-2xl);
    background: var(--surface);
    box-shadow: var(--shadow-1);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  h3 {
    flex: 1 1 160px;
    min-width: 0;
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
  }

  .toggle,
  .task {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: var(--hit);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-strong);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .toggle {
    justify-content: space-between;
    gap: var(--space-2);
    padding: 0;
  }

  .toggle span,
  .name {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .toggle :global(.icon) {
    flex: none;
    color: var(--text-muted);
  }

  .state {
    display: flex;
    flex-wrap: wrap;
    column-gap: var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .squares {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: var(--space-2);
  }

  .fold {
    display: grid;
    grid-template-rows: 0fr;
    visibility: hidden;
    opacity: 0;
    transition:
      grid-template-rows var(--dur-panel-exit) var(--ease-move),
      opacity var(--fade-panel-exit) var(--ease-move),
      visibility 0s var(--dur-panel-exit);
  }

  .fold.open {
    grid-template-rows: 1fr;
    visibility: visible;
    opacity: 1;
    transition:
      grid-template-rows var(--dur-panel) var(--ease-spring),
      opacity var(--fade-panel) var(--ease-out);
  }

  .inner {
    min-height: 0;
    /* Room for the focus ring of the rows. */
    margin: 0 -4px;
    padding: 0 4px;
    overflow: hidden;
  }

  .tasks {
    margin-top: var(--space-2);
  }

  .tasks li {
    border-top: var(--border) solid var(--line);
  }

  .task {
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-3);
    padding: var(--space-2) var(--space-1);
    font-size: var(--text-small);
  }

  .name {
    flex: 1 1 150px;
    color: var(--text);
  }

  .what {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .next {
    color: var(--accent-text);
    font-weight: var(--weight-medium);
  }

  @media (hover: hover) {
    .task:hover {
      background: var(--hover);
    }
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding: var(--space-3) 0 4px;
  }

  @media (max-width: 649px) {
    .actions > :global(.btn:first-child) {
      flex: 1 0 100%;
    }
  }
</style>
