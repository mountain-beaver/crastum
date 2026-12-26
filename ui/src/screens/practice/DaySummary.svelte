<script lang="ts">
  // The queue has nothing to answer: today's results when there are any, the daily limit, or a
  // calm "all caught up" with somewhere to go on.
  import { content } from '../../lib/bridge/content'
  import type { ReviewQueue } from '../../lib/bridge/wire'
  import { returnTail } from '../../lib/data/task-text'
  import { dueText } from '../../lib/format'
  import { t, tn } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Row } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import { resumable, resumeOf } from '../start/model'
  import { portion, sureWrong, tomorrowOther, recentThreads, tally, type Day } from './day'
  import type { Outcome } from './review.svelte'
  import { outcomeLabel } from './outcome'

  interface Props {
    q: ReviewQueue
    day: Day
    onmore: () => void
    /** The finished state, which takes focus after the last answer. */
    element?: HTMLElement
  }

  let { q, day, onmore, element = $bindable() }: Props = $props()

  const uid = $props.id()
  const now = $derived(new Date(content.now().getTime()))
  const limit = $derived(q.held_back > 0)
  const caughtUp = $derived(!limit && day.done === 0)
  const sums = $derived.by(() => {
    if (!day.listed.length) return []
    const n = tally(day.listed)
    return (['first', 'picked', 'again', 'transfer'] as Outcome[]).filter((o) => o !== 'transfer' || n[o] > 0).map((o) => ({ o, n: n[o] }))
  })
  /** Up to three names, then how many more. */
  const named = (names: string[]) =>
    names.length > 3 ? t('practice.end.andMore', { names: names.slice(0, 3).join(', '), count: names.length - 3 }) : names.join(', ')
  const sure = $derived(sureWrong(day.listed))
  const sureKeys = $derived(new Set(sure.map((a) => `${a.item.pack}/${a.item.task}`)))
  const rest = $derived(sure.length ? day.listed.filter((a) => !sureKeys.has(`${a.item.pack}/${a.item.task}`)) : day.listed)
  const words = $derived(portion(rest, now))
  const right = $derived(day.listed.filter(a => a.receipt.correct).length)
  // Short months end with a dot of their own in Russian, German and others: one dot is enough.
  const nextDue = $derived(q.next_due_utc === null ? '' : t('practice.end.nextDue', { when: dueText(new Date(q.next_due_utc), now) }).replace(/\.\.$/, '.'))
  const recent = $derived(
    recentThreads(resumable()).flatMap((th) => resumeOf(th.id) ?? []),
  )
</script>

<div class="finished" class:card={!caughtUp} tabindex="-1" bind:this={element} data-testid="review-finished">
  {#if caughtUp}
    <div data-testid="review-empty">
      <h2>{t(nextDue ? 'practice.end.emptyTitle' : 'practice.pick.nothing')}</h2>
      <p class="line" data-testid="review-next-due">{nextDue || t('practice.end.emptyNone')}</p>
    </div>
    {#if recent.length}
      <section aria-labelledby="go-on">
        <h3 id="go-on">{t('practice.end.goOn')}</h3>
        <div class="rows">
          {#each recent as r (r.thread.id)}
            <Row icon="messages-square" title={r.title} fact={r.state} onclick={() => router.openThread(r.thread.id)} />
          {/each}
        </div>
      </section>
    {/if}
  {:else}
    <div class="overview">
    {#if day.listed.length}
      <div class="score" class:perfect={right === day.listed.length} aria-hidden="true">{right}/{day.listed.length}</div>
    {/if}
    <div>
    <h2>{t(limit ? 'practice.end.limitTitle' : !day.listed.length ? 'practice.end.doneTitle' :
      right === day.listed.length ? 'practice.pick.held' : 'practice.pick.again')}</h2>
    {#if limit}<p class="line">{tn('practice.end.limitLine', q.held_back)}</p>{/if}
    {#if sums.length}
      <dl class="sums" aria-label={t('practice.end.sums')}>
        {#each sums as s (s.o)}
          <div data-testid="sum" data-outcome={s.o}>
            <dt>{outcomeLabel(s.o)}</dt>
            <dd>{s.n}</dd>
          </div>
        {/each}
      </dl>
    {/if}
    </div>
    </div>
    {#if sure.length}
      <section class="sure" aria-labelledby="{uid}-sure" data-testid="day-sure">
        <h3 id="{uid}-sure">{t('practice.day.sure')}</h3>
        <ul class="sure-list">
          {#each sure as a (`${a.item.pack}/${a.item.task}`)}
            <li>{stripMarks(a.item.task_view.title || a.item.task_view.prompt)}</li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if words.holds.length}<p class="line words" data-testid="portion-holds">{t('practice.end.holds', { names: named(words.holds) })}</p>{/if}
    {#if words.tomorrow.length}<p class="line words" data-testid="portion-tomorrow">{t('practice.end.tomorrow', { names: named(words.tomorrow), tail: returnTail(tomorrowOther(rest, now)) })}</p>{/if}
    {#if day.earlier}<p class="line" data-testid="day-earlier">{tn('practice.day.earlier', day.earlier)}</p>{/if}
    {#if nextDue && !limit}<p class="line" data-testid="review-next-due">{nextDue}</p>{/if}
    <div class="actions">
      <Button variant="primary" onclick={() => router.go('start')}>{t('practice.end.start')}</Button>
      <Button onclick={onmore}>{t('practice.end.more')}</Button>
    </div>
  {/if}
</div>

<style>
  .finished {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    outline-offset: 4px;
    animation: end-in var(--fade-panel) var(--ease-out);
  }

  @keyframes end-in {
    from {
      opacity: 0;
    }
  }

  .card {
    padding: var(--space-6);
  }
  .overview {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-6);
  }
  .overview > div:last-child { flex: 1 1 300px; }
  .score {
    flex: none;
    display: grid;
    place-items: center;
    width: 108px;
    aspect-ratio: 1;
    border-radius: 50%;
    border: 10px solid var(--warning);
    font-size: 26px;
    color: var(--text-strong);
  }
  .score.perfect { border-color: var(--success); }
  .card .words {
    padding: 14px 18px;
    border-radius: var(--radius-md);
    background-color: var(--surface-raised);
    color: var(--text);
  }

  h2 {
    color: var(--text-strong);
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-heading);
  }

  .line {
    margin-top: var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .card .line {
    margin: 0;
  }

  /* The names come from packs and models: any length wraps. */
  .words {
    overflow-wrap: anywhere;
  }

  h3 {
    margin-bottom: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .rows {
    border-top: var(--border) solid var(--line);
  }

  .sure-list {
    margin: 0;
    padding: 0;
    list-style: none;
    border-top: var(--border) solid var(--line);
  }

  .sure-list li {
    padding: var(--space-2) 0;
    border-bottom: var(--border) solid var(--line);
    color: var(--text);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }

  .sums {
    margin-top: 16px;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4) var(--space-8);
  }

  /* The number reads large above its name; in the DOM the name comes first. */
  .sums div {
    display: flex;
    flex-direction: column-reverse;
    justify-content: flex-end;
  }

  dt {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  dd {
    margin: 0;
    color: var(--text-strong);
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-heading);
    font-variant-numeric: tabular-nums;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  @media (max-width: 649px) {
    .card {
      padding: var(--space-5) var(--space-4);
    }

    h2 {
      font-size: 24px;
    }
  }
</style>
