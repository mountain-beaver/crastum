<script lang="ts">
  import { codeTask } from '../../lib/data/task-code'
  // Review: today's due items from the core's FSRS queue, one at a time and interleaved across
  // topics by the core. Each answer goes through `reviewAnswer` with the learner's reasoning and
  // confidence (given before the verdict). Around the one card there is only quiet progress and,
  // at the bottom, the other ways to practise.
  import { onMount, tick, untrack } from 'svelte'
  import { t } from '../../lib/i18n'
  import { Button, Icon, PageHeading } from '../../lib/ui'
  import { prefersReducedMotion } from '../../lib/ui/motion'
  import type { Scope } from '../../lib/bridge/places'
  import { places } from '../../lib/data/places.svelte'
  import { scopeOf } from '../../lib/router/review-route'
  import { router } from '../../lib/router/router.svelte'
  import { isAhead } from '../places/open-review'
  import ReviewEntry from './ReviewEntry.svelte'
  import DayAnswers from './DayAnswers.svelte'
  import DayLine from './DayLine.svelte'
  import DaySummary from './DaySummary.svelte'
  import { dayOf } from './day'
  import OtherPractice from './OtherPractice.svelte'
  import PausedAttempt from './PausedAttempt.svelte'
  import { reasonLine, review } from './review.svelte'
  import ReviewCard from './ReviewCard.svelte'

  interface Props {
    onopen: (tab: 'training' | 'results') => void
    ondiscard: () => void
  }

  let { onopen, ondiscard }: Props = $props()

  const q = $derived(review.queue)
  const done = $derived(review.answered)
  const shown = $derived(done?.item ?? review.current)
  let running = $state(!!review.answered || review.busy || !!review.only)
  let offset = $state(0)
  $effect(() => {
    if (review.history.length < offset) offset = 0
  })
  const today = $derived(q ? dayOf(q, review.history, done) : null)
  const listed = $derived(review.history.slice(Math.min(offset, review.history.length)))
  const day = $derived(q && running ? dayOf({ ...q, answered_today: listed.length }, listed, done) : today)
  const entry = $derived(!running && !!(q?.items.length || places.skills.length))

  async function begin(scope?: Scope, ahead = false) {
    offset = review.history.length
    running = true
    if (scope || review.scope) await review.select(scope, ahead)
    await land()
  }

  async function back() {
    running = false
    offset = 0
    await review.select()
    await tick()
    column?.querySelector<HTMLElement>('h2')?.focus()
  }

  /** Counts "Next": each item gets a card of its own. */
  let turn = $state(0)
  let explain = $state(false)
  const spread = $derived(running && !!shown && (shown.task_view.input.kind === 'scene' || !!codeTask(shown.task_view.prompt) || (!!done && !done.receipt.correct && explain)))

  let card: ReviewCard | undefined = $state()
  let finished: HTMLElement | undefined = $state()
  let retry: HTMLButtonElement | undefined = $state()
  let column: HTMLDivElement | undefined = $state()

  // `review/<scope>` (Review and Prepare on a place page) starts at once, without the entry.
  $effect(() => {
    const scope = router.area === 'review' ? scopeOf(router.tab) : null
    const ahead = isAhead(router.tab)
    if (scope && places.port) untrack(() => void begin(scope, ahead))
  })
  onMount(() => () => review.leave())
  onMount(() => {
    if (router.area === 'review') return
    if (review.only) return void review.load().then(land)
    if (!running && review.scope) void review.select()
    else void review.load()
  })

  // Widening for a spread moves the parts by transform from where they stood (FLIP).
  let stood: [HTMLElement, DOMRect][] = []
  $effect.pre(() => {
    void spread
    stood = [...(column?.querySelectorAll<HTMLElement>('[data-spread-part]') ?? [])].map((el) => [el, el.getBoundingClientRect()])
  })
  $effect(() => {
    void spread
    if (prefersReducedMotion()) return
    const moved: HTMLElement[] = []
    for (const [el, from] of stood) {
      const to = el.getBoundingClientRect()
      const dx = from.left - to.left
      const dy = from.top - to.top
      // Only a change of width or side counts: the height follows the content.
      if (!el.isConnected || (Math.abs(dx) < 1 && Math.abs(from.width - to.width) < 1)) continue
      const frame = el.dataset.spreadPart === 'frame'
      el.style.transition = 'none'
      el.style.transform = `translate(${dx}px, ${dy}px)` + (frame ? ` scale(${from.width / to.width}, ${from.height / to.height})` : '')
      if (el.dataset.spreadPart === 'reply') el.style.opacity = '0.3'
      moved.push(el)
    }
    stood = []
    if (!moved.length) return
    void column?.getBoundingClientRect() // commit the start position
    for (const el of moved) for (const p of ['transition', 'transform', 'opacity']) el.style.removeProperty(p)
  })

  /** Where focus goes once the queue has been read again: the control it was on is gone. */
  async function land() {
    await tick()
    if (review.loadError) retry?.focus({ preventScroll: true })
    else if (entry) column?.querySelector<HTMLElement>('h2')?.focus()
    // The next item's first control takes it, so answering goes on. (Opening the screen leaves
    // focus on the page heading, and the touch keyboard closed.)
    else if (review.current) card?.focusAnswer()
    else finished?.focus({ preventScroll: true })
  }

  async function next() {
    if (review.loading) return
    await review.next()
    explain = false
    turn++
    await land()
  }

  async function withdraw(item: { pack: string; task: string }) {
    if (review.loading) return
    await review.withdraw(item.pack, item.task)
    explain = false
    turn++
    await land()
  }

  async function reload() {
    await review.load()
    await land()
  }
</script>

<svelte:document onvisibilitychange={() => document.visibilityState === 'visible' && review.wake()} />

<div class="review" data-testid="review" data-queue={q ? q.items.map((x) => x.kind).join(' ') : undefined}>
  <PageHeading text={t('practice.title')} hidden />
  {#if !entry && day && day.total > 0 && !review.loadError}<DayLine {day} />{/if}

  <div class="column" class:entry class:spread bind:this={column}>
    <PausedAttempt {ondiscard} />

    {#if review.loadError}
      <div class="box" data-testid="review-load-error">
        <p class="error" role="alert"><Icon name="circle-alert" />{review.loadError}</p>
        <div><Button bind:element={retry} onclick={() => void reload()}>{t('action.retry')}</Button></div>
      </div>
    {:else if q && day}
      {#if entry}
        <ReviewEntry count={q.items.length} onbegin={begin} />
      {/if}
      {#if running}
        <Button size="sm" variant="ghost" icon="chevron-left" disabled={review.busy || !!done || review.loading} onclick={back}>{t('practice.back')}</Button>
      {/if}
      {#if !entry && day.total > 0 && (shown || day.done > 0)}
        <div class="meta" data-spread-part="meta">
          <DayAnswers {day} today={today ?? day} limit={q.limit} heldBack={q.held_back} />
        </div>
      {/if}
      {#if shown && running}
        {#key `${turn} ${shown.pack}/${shown.task}/${shown.kind}`}
          <ReviewCard bind:this={card} item={shown} {done} last={day.waiting === 0} {spread} bind:explain onnext={() => void next()} onwithdraw={() => void withdraw(shown)} />
        {/key}
        {#if !done}
          <p class="reason" data-spread-part="reason" data-testid="review-reason" data-reason={shown.kind === 'delayed_transfer' ? 'transfer' : shown.reason}>
            <Icon name={shown.kind === 'delayed_transfer' ? 'timer' : shown.reason === 'repair' ? 'rotate-ccw' : 'refresh-cw'} />
            <span>{reasonLine(shown)}</span>
          </p>
        {/if}
      {:else if !shown}
        <DaySummary {q} {day} bind:element={finished} onmore={() => onopen('training')} />
      {/if}
    {:else}
      <div class="box loading" role="status" data-testid="review-loading">
        <span class="sr-only">{t('practice.loading')}</span>
        <span class="bone short"></span>
        <span class="bone"></span>
        <span class="bone field"></span>
      </div>
    {/if}
  </div>

  <OtherPractice {onopen} />
</div>

<!-- Always mounted: each verdict is announced whole (E8). -->
<div class="sr-only" role="status" aria-live="polite" aria-atomic="true">{review.announcement}</div>

<style>
  .review {
    display: flex;
    flex-direction: column;
    min-height: 100%;
    container: review / inline-size;
  }

  .column {
    position: relative;
    width: min(var(--start-max), 100% - 2 * var(--page-gutter));
    margin: 0 auto;
    padding-top: clamp(16px, 6vh, 64px);
  }

  .column.entry { width: min(920px, 100% - 2 * var(--page-gutter)); }
  .column > :global(.btn) { margin-bottom: 12px; }
  .column.entry :global(.finished) { margin-top: var(--space-6); }

  @container review (min-width: 780px) {
    .column.spread {
      width: min(var(--page-max), 100% - 2 * var(--page-gutter));
    }
  }

  .meta,
  .reason {
    transition: transform var(--dur-panel) var(--ease-spring);
  }

  /* The counter's popover hangs from this row. */
  .meta {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    margin-bottom: var(--space-2);
    margin-left: calc(-1 * var(--space-2));
  }

  .reason {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-4);
    padding: 0 var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .reason :global(.icon) {
    flex: none;
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .box {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-6);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }

  .error {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    color: var(--danger);
    font-size: var(--text-small);
  }

  .error :global(.icon) {
    flex: none;
    margin-top: 3px;
  }

  /* A still outline of the card while the queue is read (nothing moves). */
  .bone {
    display: block;
    height: 18px;
    border-radius: var(--radius-sm);
    background: var(--progress-track);
  }

  .bone.short {
    width: 35%;
    height: 12px;
  }

  .bone.field {
    height: var(--control-h-lg);
    margin-top: var(--space-3);
  }

  @media (max-width: 649px) {
    .column {
      padding-top: var(--space-3);
    }
  }

  @media (max-height: 480px) {
    .column {
      padding-top: var(--space-2);
    }

    .reason {
      margin-top: var(--space-2);
    }
  }

  /* A touch keyboard takes half the screen: the bottom line leaves while a text field has focus. */
  @media (max-width: 649px), (max-height: 480px), (pointer: coarse) {
    .review:has(:global(:is(input[type='text'], textarea):focus)) > :global(.other) {
      display: none;
    }
  }
</style>
