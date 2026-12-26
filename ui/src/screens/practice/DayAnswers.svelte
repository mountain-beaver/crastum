<script lang="ts">
  // "4 of 7": where today stands. Pressing it opens what has been answered today, with each
  // outcome and when it returns. What is still to come is never listed.
  import { tick } from 'svelte'
  import { content } from '../../lib/bridge/content'
  import { otherOf } from '../../lib/data/task-text'
  import { t, tn } from '../../lib/i18n'
  import { Icon } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import type { Day } from './day'
  import { OUTCOME_ICON, resultLine } from './outcome'
  import { outcomeOf } from './review.svelte'

  interface Props {
    day: Day
    today: Day
    limit: number
    heldBack: number
  }

  let { day, today, limit, heldBack }: Props = $props()
  const uid = $props.id()
  const now = $derived(new Date(content.now().getTime()))

  let open = $state(false)
  let root: HTMLDivElement | undefined = $state()
  let button: HTMLButtonElement | undefined = $state()
  let panel: HTMLDivElement | undefined = $state()

  async function toggle() {
    open = !open
    if (!open) return
    await tick()
    panel?.focus({ preventScroll: true })
  }

  function onkeydown(e: KeyboardEvent) {
    if (!open || e.key !== 'Escape') return
    e.preventDefault()
    open = false
    button?.focus()
  }

  function onpointerdown(e: PointerEvent) {
    if (!open || root?.contains(e.target as Node)) return
    open = false
    // After the press has moved focus: it comes back here unless another control took it.
    setTimeout(() => {
      const at = document.activeElement
      if (!at || at === document.body || at.id === 'main') button?.focus({ preventScroll: true })
    })
  }

  // Tabbing out closes it; focus is already where the learner sent it.
  function onfocusout(e: FocusEvent) {
    const to = e.relatedTarget as Node | null
    if (to && !root?.contains(to)) open = false
  }
</script>

<svelte:window {onkeydown} {onpointerdown} />

<div class="answers" bind:this={root} {onfocusout}>
  <button
    bind:this={button}
    type="button"
    class="count"
    aria-haspopup="dialog"
    aria-expanded={open}
    aria-controls={open ? `${uid}-pop` : undefined}
    aria-label={t('practice.day.countLabel', { n: day.n, total: day.total })}
    data-testid="review-today"
    onclick={() => void toggle()}
  >
    <span>{t('practice.day.count', { n: day.n, total: day.total })}</span>
    <Icon name="chevron-down" />
  </button>
  {#if open}
    <div class="pop" id="{uid}-pop" role="dialog" aria-labelledby="{uid}-title" tabindex="-1" bind:this={panel} data-testid="day-popover">
      <h2 id="{uid}-title">{t('practice.day.title')}</h2>
      {#if today.listed.length}
        <ul>
          {#each today.listed as a, i (i)}
            {@const o = outcomeOf(a.receipt)}
            <li data-testid="day-answer" data-outcome={o}>
              <span class="glyph" class:again={o === 'again'} aria-hidden="true"><Icon name={OUTCOME_ICON[o]} /></span>
              <span class="what">{stripMarks(a.item.task_view.title || a.item.task_view.prompt)}</span>
              <span class="result">{resultLine(o, a.receipt.due_utc, now, otherOf(a.item.task_view))}</span>
            </li>
          {/each}
        </ul>
      {:else if !today.earlier}
        <p class="quiet">{t('practice.day.none')}</p>
      {/if}
      {#if today.earlier}<p class="quiet" data-testid="day-earlier">{tn('practice.day.earlier', today.earlier)}</p>{/if}
      <p class="quiet">{t('practice.day.limit', { answered: today.done, limit })}</p>
      {#if heldBack > 0}<p class="quiet">{tn('practice.day.heldBack', heldBack)}</p>{/if}
    </div>
  {/if}
</div>

<style>
  /* The popover hangs from the row the counter sits in, so it never leaves the column. */
  .count {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-width: var(--hit);
    min-height: var(--hit);
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
    transition: background-color var(--dur-fast) var(--ease-out);
  }

  .count :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    color: var(--text-muted);
  }

  @media (hover: hover) {
    .count:hover {
      background: var(--hover);
    }
  }

  .pop {
    position: absolute;
    top: calc(100% + var(--space-1));
    left: 0;
    z-index: var(--z-header);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    width: min(380px, 100%);
    max-height: min(360px, 55dvh);
    padding: var(--space-4);
    overflow: auto;
    overscroll-behavior: contain;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    box-shadow: var(--shadow-2);
    transform-origin: top left;
    animation: pop-in var(--dur-panel) var(--ease-spring);
  }

  @keyframes pop-in {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.98);
    }
  }

  h2 {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-semibold);
  }

  li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: var(--space-2);
    padding: var(--space-2) 0;
    border-bottom: var(--border) solid var(--line);
  }

  .glyph {
    grid-row: span 2;
    padding-top: 2px;
    color: var(--success);
  }

  .glyph.again {
    color: var(--warning);
  }

  .glyph :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .what {
    display: -webkit-box;
    overflow: hidden;
    overflow-wrap: anywhere;
    color: var(--text);
    font-size: var(--text-small);
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .result,
  .quiet {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
</style>
