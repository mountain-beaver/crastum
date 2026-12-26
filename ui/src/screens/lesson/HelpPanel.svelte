<script lang="ts">
  // The help ladder of a task, purely presentational (props only; no session or thread state, so
  // another screen can use it): the levels already shown with their labels, oldest first (a
  // reload restores them from the view), the button (Hint, Next hint, Show solution), its price
  // line, and the confirmation of the solution ("This counts as help.") with its two buttons
  // (UX-FLOWS 6.1, HLP-9). The view does not tell how many levels a task has, so the button
  // never shows a total ("Next hint", not "Next hint · 2 of 3"). A hint comes before the answer
  // and is drawn without colour; the steps of the solution explain the answer and keep theirs
  // (D-117).
  import type { Snippet } from 'svelte'
  import type { Answer, Help, HintContent, HintLevel } from '../../lib/bridge/wire'
  import { t } from '../../lib/i18n'
  import { Button } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import RichText from '../../lib/ui/RichText.svelte'
  import { SYMBOL } from './format'

  interface Props {
    /** The help shown so far (`view.help`), oldest first. */
    help: Help[]
    /** The level a hint request gives next (`view.next_hint`); null when nothing is left to ask. */
    nextHint: HintLevel | null
    /** The solution was offered and waits for its confirmation (`view.solution_offered`). */
    offered: boolean
    /** A request is on its way: the buttons stay in place but send nothing. */
    busy: boolean
    /** A formative task: hints are free. */
    formative?: boolean
    /** Help cannot be asked now. */
    disabled?: boolean
    /**
     * The solution button: `ladder` offers it when it is next; `held` keeps it back (only hints);
     * `open` shows it as its own button beside the hints, through `onsolution`.
     */
    solution?: 'ladder' | 'held' | 'open'
    onsolution?: () => void
    onhint: () => void
    onoffer: () => void
    onconfirm: () => void
    ondecline: () => void
    /** The answer in the learner's words (an option's text, a number, a scene value). */
    renderAnswer?: (a: Answer) => string
    /** The steps of a solution are shown elsewhere (one at a time on a model): do not list them. */
    stepless?: boolean
    /** Something of the screen's own under a shown level (a way to see it on a model). */
    extra?: Snippet<[number]>
  }

  let { help, nextHint, offered, busy, formative = false, disabled = false, onhint, onoffer, onconfirm, ondecline, renderAnswer, stepless = false, extra, solution = 'ladder', onsolution }: Props = $props()

  const uid = $props.id()
  const label = (level: HintLevel) =>
    level === 'attention'
      ? t('tutor.reply.hintLevel.attention')
      : level === 'principle'
        ? t('tutor.reply.hintLevel.principle')
        : level === 'example'
          ? t('tutor.reply.hintLevel.example')
          : t('tutor.reply.hintLevel.solution')

  /** The text of one shown level. */
  function lines(c: HintContent): { text: string; answer: string; steps: string[] } {
    switch (c.kind) {
      case 'text':
      case 'example':
        return { text: stripMarks(c.text), answer: '', steps: [] }
      case 'focus':
        return { text: c.text ? stripMarks(c.text) : (c.param ? t('lesson.hint.focus', { param: SYMBOL[c.param] ?? c.param }) : ''), answer: '', steps: [] }
      case 'solution':
        return { text: '', answer: renderAnswer?.(c.goal as unknown as Answer) ?? '', steps: c.steps ?? [] }
      case 'answer':
        return { text: '', answer: renderAnswer?.(c.answer) ?? '', steps: c.steps ?? [] }
    }
  }

  const solutionNext = $derived(nextHint === 'worked_example')
  const first = $derived(help.length === 0)
  /** What the button says: Hint, then Next hint, then Show solution. */
  const caption = $derived(solutionNext ? t('lesson.hint.showSolution') : first ? t('lesson.hint') : t('lesson.hint.next'))
  /** The price is stated before the first hint; the solution states its own in the confirmation. */
  const price = $derived(!first || solutionNext ? '' : formative ? t('lesson.hint.free') : t('lesson.hint.price'))
  const blocked = $derived(busy || disabled)

  // Focus follows the learner's action: the button is replaced by the confirmation, the
  // confirmation by the button or by the solution, so it never falls to the page.
  let panel: HTMLElement | undefined = $state()
  let want: 'offer' | 'ask' | 'level' | null = null
  let shownBefore = 0

  $effect(() => {
    const n = help.length
    const isOffered = offered
    if (!want || !panel) return
    // A request that failed leaves `want` set: the next level that does appear takes the focus.
    if (want === 'offer' && isOffered) panel.querySelector<HTMLElement>('[data-testid=solution-offer]')?.focus()
    else if (want === 'ask' && !isOffered) panel.querySelector<HTMLElement>('[data-testid=solution-button], [data-testid=hint-button]')?.focus()
    else if (want === 'level' && n > shownBefore) panel.querySelector<HTMLElement>('[data-testid=hint-level]:last-of-type')?.focus()
    else return
    want = null
  })

  function ask() {
    if (blocked) return
    shownBefore = help.length
    if (solutionNext) {
      want = 'offer'
      onoffer()
    } else {
      want = 'level'
      onhint()
    }
  }

  /** "Show solution" as its own button: the offer comes back with its confirmation. */
  function solve() {
    if (blocked) return
    want = 'offer'
    onsolution?.()
  }

  function confirm() {
    if (blocked) return
    shownBefore = help.length
    want = 'level'
    onconfirm()
  }

  function decline() {
    if (busy) return
    want = 'ask'
    ondecline()
  }
</script>

<section class="help" bind:this={panel} aria-label={t('lesson.hint.shown')} data-testid="help-panel">
  {#if help.length > 0}
    <ol class="levels">
      {#each help as h, i (i)}
        {@const c = lines(h.content)}
        <li class="level" tabindex="-1" data-testid="hint-level" data-level={h.level}>
          <strong class="label">{label(h.level)}</strong>
          {#if c.text}<p class="text">{c.text}</p>{/if}
          {#if c.answer}<p class="text"><span class="key">{t('lesson.hint.answer')}</span> <strong class="value">{c.answer}</strong></p>{/if}
          {#if c.steps.length > 0 && !stepless}
            <ol class="steps" aria-label={t('lesson.hint.steps')}>
              {#each c.steps as step, k (k)}<li><RichText text={step} links="on" testid="solution-step" /></li>{/each}
            </ol>
          {/if}
          {@render extra?.(i)}
        </li>
      {/each}
    </ol>
  {/if}

  {#if offered}
    <div class="offer" role="group" tabindex="-1" aria-labelledby="{uid}-offer" data-testid="solution-offer">
      <p class="offer-line" id="{uid}-offer">{t('lesson.hint.offer')}</p>
      <div class="offer-actions">
        <Button size="sm" variant="secondary" aria-disabled={blocked ? 'true' : undefined} data-testid="solution-confirm" onclick={confirm}>{t('lesson.hint.showSolution')}</Button>
        <Button size="sm" variant="quiet" aria-disabled={busy ? 'true' : undefined} data-testid="solution-decline" onclick={decline}>{t('lesson.hint.keepTrying')}</Button>
      </div>
    </div>
  {:else if nextHint !== null && !(solutionNext && solution !== 'ladder')}
    <div class="ask">
      <Button
        variant="quiet"
        size="sm"
        icon="lightbulb"
        class="hint"
        aria-disabled={blocked ? 'true' : undefined}
        aria-describedby={price ? `${uid}-price` : undefined}
        data-testid="hint-button"
        data-next={nextHint}
        onclick={ask}>{caption}</Button
      >
      {#if price}<p class="price" id="{uid}-price" data-testid="hint-price">{price}</p>{/if}
    </div>
  {/if}
  {#if solution === 'open' && !offered && nextHint !== null}
    <div class="ask">
      <Button size="sm" variant="secondary" icon="book-open" aria-disabled={blocked ? 'true' : undefined} data-testid="solution-button" onclick={solve}>{t('lesson.hint.showSolution')}</Button>
    </div>
  {/if}
</section>

<style>
  .help {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .help:not(:has(*)) {
    display: none;
  }

  .levels {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .steps :global(.rich) {
    font-size: inherit;
    color: inherit;
  }

  /* A shown level is a quiet card under the prompt: the warning bar of the hint, a muted ground. */
  .level {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface-sunken);
    color: var(--fg-nav);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    animation: level-in var(--fade-base) var(--ease-out);
  }

  .level:focus-visible {
    outline: var(--focus-width) solid var(--focus-ring);
    outline-offset: 2px;
  }

  @keyframes level-in {
    from {
      opacity: 0;
      transform: translateY(2px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .level {
      animation: none;
    }
  }

  .label {
    display: block;
    color: var(--text-strong);
    font-size: var(--text-meta);
    font-weight: var(--weight-semibold);
  }

  .text {
    margin: 0;
    color: var(--fg-nav);
  }

  .key {
    color: var(--text-muted);
    font-weight: var(--weight-medium);
  }

  .value {
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  .steps {
    margin: var(--space-1) 0 0;
    padding-left: var(--space-5);
    color: var(--fg-nav);
  }

  .ask {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-3);
  }

  .price {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .ask :global(.hint[aria-disabled='true']) {
    opacity: 0.6;
    cursor: default;
  }

  .offer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
  }

  .offer:focus-visible {
    outline: var(--focus-width) solid var(--focus-ring);
    outline-offset: 4px;
    border-radius: var(--radius-sm);
  }

  .offer-line {
    margin: 0;
    color: var(--text);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .offer-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  @media (max-width: 649px) {
    .price {
      flex: 1 1 100%;
    }
  }
</style>
