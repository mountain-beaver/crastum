<script lang="ts">
  import type { Goal, GoalStep } from '../../lib/bridge/places'
  import { data } from '../../lib/data/app.svelte'
  import { places } from '../../lib/data/places.svelte'
  import { dueText } from '../../lib/format'
  import { t } from '../../lib/i18n'
  import { Button, Icon, IconButton } from '../../lib/ui'
  import { prefersReducedMotion } from '../../lib/ui/motion'
  import Preview from '../lab/Preview.svelte'
  import { evidenceOf } from './plan.svelte'
  import type { PlanId } from '../../lib/demo'
  import { links, nextReview, picture } from './goals'
  import NativeSelect from '../../lib/ui/NativeSelect.svelte'

  let { goal, busy, start, select, create }: {
    goal: Goal; busy: boolean; start: (s: GoalStep) => void; select: (id: string) => void; create: () => void
  } = $props()
  const filters = ['all', 'next', 'review', 'learning', 'settled', 'planned'] as const
  let filter = $state<typeof filters[number]>('all')
  let playing = $state(!prefersReducedMotion())
  const rows = $derived(goal.steps.filter(s => filter === 'all' || s.state === filter))
  const next = $derived(goal.steps.find(s => s.state === 'next') ?? goal.steps.find(s => s.state === 'review'))
  /** Everything was done for today and something still has to settle: the day it comes back. */
  const waiting = $derived(!next && goal.steps.some(s => s.state !== 'settled'))
  const back = $derived(waiting ? nextReview(goal, places.skills) : null)
</script>

<section class="hero" data-testid="next-step">
  {#if next}
    {@const image = picture(next, !goal.id)}
    {@const related = links(goal, next)}
    {@const i = goal.steps.indexOf(next)}
    {@const prev = related.before.at(-1) ?? goal.steps[i - 1]}
    {@const after = related.after[0] ?? goal.steps[i + 1]}
    <div>
      <p class="eyebrow"><Icon name="play" />{t(next.state === 'review' ? 'plan.goal.review' : 'plan.goal.topic')} · {t('plan.goal.minutes', { n: next.minutes })}</p>
      <h2>{next.title}</h2>
      <p>{next.about}</p>
      {#if next.state !== 'review'}<p class="reason">{t(`plan.goal.${goal.reason ?? 'order'}`)}</p>{/if}
      <Button class="go" iconEnd="arrow-right" disabled={busy} onclick={() => start(next)}>
        {t(next.thread_id || (!goal.id && (goal.reason === 'gap' || evidenceOf(next.id as PlanId).attempts > 0)) ? 'plan.strip.continue' : 'plan.goal.start')}
      </Button>
    </div>
    {#if image}
      <div class="picture">
        <Preview id={image} {playing} />
        <IconButton icon={playing ? 'pause' : 'play'} label={t(playing ? 'plan.goal.pause' : 'plan.goal.play')} onclick={() => playing = !playing} />
      </div>
    {:else if prev || after}
      <div class="chain" aria-hidden="true">
        {#if prev}<span>{prev.title}</span><Icon name="arrow-right" />{/if}
        <span class="here">{next.title}</span>
        {#if after}<Icon name="arrow-right" /><span>{after.title}</span>{/if}
      </div>
    {/if}
  {:else if waiting}
    <div>
      <h2>{back === null ? t('practice.pick.later') : t('practice.reviews.rowNone', { when: dueText(new Date(back), new Date(data.now)) })}</h2>
      <p>{t('plan.goal.done')}</p>
      <Button class="go" icon="plus" onclick={create}>{t('plan.goal.new')}</Button>
    </div>
  {:else}
    <div>
      <h2>{t(goal.steps.length ? 'plan.strip.done' : 'plan.route.emptyTitle')}</h2>
      <p>{t(goal.steps.length ? 'plan.goal.done' : 'plan.strip.ownLine')}</p>
      <Button class="go" icon="plus" onclick={create}>{t('plan.goal.new')}</Button>
    </div>
  {/if}
</section>

<div class="heading">
  <h2>{t('plan.view.route')}</h2>
  <label><Icon name="sliders-horizontal" />{t(`plan.goal.${filter}`)}<Icon name="chevron-down" />
    <NativeSelect label={t('plan.goal.all')} value={filter} onchange={v => filter = v as typeof filter}
      options={filters.map(id => ({ value: id, label: `${t(`plan.goal.${id}`)} · ${goal.steps.filter(s => id === 'all' || s.state === id).length}` }))} />
  </label>
</div>
<ol data-testid="route">
  {#each rows as s (s.id)}
    <li data-testid="route-stop" data-topic={s.id} data-state={s.state}>
      <button onclick={() => select(s.id)} aria-haspopup="dialog">
        <span class="mark">
          {#if s.state === 'settled'}<Icon name="check" />{:else if s.state === 'review'}<Icon name="history" />{:else}<i></i>{/if}
        </span>
        <span><strong>{s.title}</strong><small>{s.about}</small></span>
        <span data-testid="route-state">{t(`plan.goal.${s.state}`)}</span><Icon name="chevron-right" />
      </button>
    </li>
  {:else}
    <li class="empty">{t('plan.goal.none')}</li>
  {/each}
</ol>

<style>
  .hero :global(.go .icon) { color: inherit; }
  .hero {
    display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.05fr); align-items: center;
    gap: 24px; min-height: 226px; padding: 26px 30px; border-radius: 14px;
    background: radial-gradient(90% 160% at 78% 50%, var(--subject-soft), transparent 70%),
      linear-gradient(100deg, var(--subject-layer), var(--surface));
  }
  .hero h2 { font-size: 25px; line-height: 32px; letter-spacing: -.025em; margin: 12px 0 6px; }
  h2 { color: var(--text-strong); font-weight: 600; }
  .eyebrow, .chain, label, .heading { display: flex; align-items: center; gap: 9px; }
  .eyebrow, .picture { color: var(--subject); }
  .eyebrow { font-weight: 500; font-size: 14px; }
  .eyebrow :global(.icon) { width: 13px; fill: currentColor; }
  .reason { margin-top: 4px; font-size: 14px; }
  .hero :global(.go) { min-height: max(42px, var(--hit)); margin-top: 20px; padding: 0 16px; background: var(--subject); color: var(--bg); border: none; }
  .picture { position: relative; }
  .picture :global(svg:not(.icon)) { height: 232px; border: 0; }
  .picture :global(button) { position: absolute; right: 0; bottom: 0; }
  .chain { justify-content: center; color: var(--text-muted); font-size: 14px; }
  .chain span { flex: 1; padding: 12px; text-align: center; background: var(--surface); border-radius: 10px; }
  .chain .here { color: var(--subject); font-weight: 600; }
  .heading { justify-content: space-between; margin: 32px 0 8px; padding-bottom: 8px; border-bottom: 1px solid var(--line); }
  .heading h2 { font-size: 18px; }
  label { position: relative; padding-inline: 8px; color: var(--text-muted); min-height: 44px; font-size: 14px; border-radius: 8px; }
  label :global(select) { position: absolute; inset: 0; width: 100%; opacity: 0; cursor: pointer; }
  label:focus-within { outline: 2px solid var(--text-strong); }
  ol { margin: 0 -12px; padding: 0; list-style: none; }
  li { position: relative; }
  button {
    display: grid; grid-template-columns: 28px minmax(0, 1fr) auto 16px; align-items: center; gap: 12px;
    width: 100%; min-height: 74px; padding: 10px 20px 10px 12px; text-align: start; color: var(--text-muted);
    border: 0; background: transparent; border-radius: 10px; font: inherit; font-size: 14px; cursor: pointer;
  }
  strong, small { display: block; }
  strong { font-size: 15.5px; font-weight: 500; color: var(--text-strong); }
  small { font-size: 14px; color: var(--text-muted); line-height: 20px; }
  .mark { width: 22px; height: 22px; justify-self: center; display: grid; place-items: center; border-radius: 50%; }
  li:not(:last-child)::after, li:not(:first-child)::before {
    content: ''; position: absolute; pointer-events: none; left: 26px; height: calc(50% - 15px); border-left: 1px solid var(--line-strong);
  }
  li::before { top: 0; }
  li::after { bottom: 0; }
  i { width: 12px; height: 12px; border-radius: 50%; border: 1.5px solid currentColor; }
  [data-state=next] button { background: var(--subject-soft); }
  [data-state=next] button, [data-state=next] strong, [data-state=learning] button { color: var(--subject); }
  [data-state=next] i { background: currentColor; box-shadow: 0 0 0 5px var(--subject-soft); }
  [data-state=learning] i { background: linear-gradient(to right, currentColor 50%, transparent 50%); }
  [data-state=review] button { color: var(--warning); }
  [data-state=settled] .mark { color: var(--success); background: var(--success-soft); }
  .empty { color: var(--text-muted); padding: 16px; }
  @media (hover: hover) {
    li button:hover, label:hover { background: var(--hover); }
    .hero :global(.go:hover) { filter: brightness(.92); }
  }
  @media (max-width: 760px) {
    .hero { grid-template-columns: minmax(0, 1fr); padding: 20px 18px; }
    .picture :global(svg:not(.icon)) { height: auto; }
    .chain { gap: 5px; }
    .chain span { padding: 8px 4px; font-size: 12px; }
    button { gap: 7px; padding-right: 12px; font-size: 13px; }
    small { font-size: 13px; }
  }
</style>
