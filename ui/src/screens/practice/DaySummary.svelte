<script lang="ts">
  // The queue has nothing to answer: today's results when there are any, the daily limit, or a
  // calm "all caught up" with somewhere to go on.
  import { content } from '../../lib/bridge/content'
  import type { ReviewQueue } from '../../lib/bridge/wire'
  import { dueText } from '../../lib/format'
  import { t, tn } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Row } from '../../lib/ui'
  import { resumeOf } from '../start/model'
  import { recentThreads, tally, type Day } from './day'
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

  const now = $derived(new Date(content.now().getTime()))
  const limit = $derived(q.held_back > 0)
  const caughtUp = $derived(!limit && day.done === 0)
  const sums = $derived.by(() => {
    if (!day.listed.length) return []
    const n = tally(day.listed)
    return (['first', 'picked', 'again', 'transfer'] as Outcome[]).filter((o) => o !== 'transfer' || n[o] > 0).map((o) => ({ o, n: n[o] }))
  })
  const nextDue = $derived(q.next_due_utc === null ? '' : t('practice.end.nextDue', { when: dueText(new Date(q.next_due_utc), now) }))
  const recent = $derived(
    recentThreads([...content.learnerThreads(), ...content.threads()]).flatMap((th) => resumeOf(th.id) ?? []),
  )
</script>

<div class="finished" class:card={!caughtUp} tabindex="-1" bind:this={element} data-testid="review-finished">
  {#if caughtUp}
    <div data-testid="review-empty">
      <h2>{t('practice.end.emptyTitle')}</h2>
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
    <h2>{limit ? t('practice.end.limitTitle') : t('practice.end.doneTitle')}</h2>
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
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-1);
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

  h3 {
    margin-bottom: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .rows {
    border-top: var(--border) solid var(--line);
  }

  .sums {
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
