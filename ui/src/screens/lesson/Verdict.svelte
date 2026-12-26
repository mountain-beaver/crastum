<script lang="ts">
  // The verdict of a task, purely presentational (props only; no session or thread state, so
  // another screen can use it). After a wrong answer: the wrong mark, "Not correct." and, where
  // help is allowed, the reason on the same line (the caller decides; `wrongReason`).
  // After a finished task: the line of the core's outcome (UX-FLOWS 9). The region is polite and
  // stays mounted, so a verdict that appears is read (E8).
  import type { SessionView } from '../../lib/bridge/wire'
  import { returnTail, type Other } from '../../lib/data/task-text'
  import { t } from '../../lib/i18n'
  import { Icon } from '../../lib/ui'

  interface Props {
    /** How the task ended (`view.outcome`); null while it is open. */
    outcome: SessionView['outcome']
    /** The last submission was correct (true), wrong (false), or there is none yet (null). */
    lastCorrect: boolean | null
    /** Submissions so far (`view.attempts`): tells a first try from a later one. */
    attempts: number
    /** The answer is typed or set in a scene (not picked from a few options). */
    typed: boolean
    /** The same answer was sent again and not graded: say so under the verdict. */
    unchanged?: boolean
    /** Why the answer is wrong, after "Not correct."; null in a run without help. */
    reason?: string | null
    /** A formative task is not scheduled for review: its first-try line makes no promise. */
    formative?: boolean
    /** What is different when the task comes back (D-113); null when it comes back as it is. */
    other?: Other
  }

  let { outcome, lastCorrect, attempts, typed, unchanged = false, reason = null, formative = false, other = null }: Props = $props()

  const shown = $derived<'viewed' | 'correct' | 'wrong' | 'none'>(
    outcome === 'solution_viewed' ? 'viewed' : lastCorrect === true ? 'correct' : lastCorrect === false ? 'wrong' : 'none',
  )

  /** The result line: a first-try pick is weak evidence ("Correct."), a typed answer is not. */
  const result = $derived.by(() => {
    switch (outcome) {
      case 'solution_viewed':
        return t('lesson.result.solution')
      case 'solved_with_help':
        return t('lesson.result.help')
      case 'solved_by_elimination':
        return t('lesson.result.eliminated')
      case 'independently_solved':
        if (attempts > 1) return t('lesson.result.again')
        return typed && !formative ? t('lesson.result.first', { tail: returnTail(other) }) : t('lesson.result.firstWeak')
      default:
        return t('lesson.result.firstWeak')
    }
  })

  /** The first sentence is bold, the rest plain, as the verdict lines have always read. */
  const parts = $derived.by(() => {
    const m = /^(.+?[.?!])(?:\s+(.*))?$/.exec(result)
    return { lead: m?.[1] ?? result, rest: m?.[2] ?? '' }
  })
</script>

<div class="verdict" role="status" aria-live="polite" data-testid="verdict" data-state={shown} data-outcome={outcome ?? undefined}>
  {#if shown === 'wrong'}
    {#key attempts}
      <p class="line wrong" data-testid="feedback-wrong">
        <Icon name="x" />
        <span><strong>{t('lesson.feedback.wrong')}</strong>{#if reason}{' '}<span data-testid="repair">{reason}</span>{/if}</span>
      </p>
    {/key}
    {#if unchanged}
      <p class="line note" data-testid="verdict-unchanged">
        <Icon name="info" />
        <span>{t('lesson.task.unchanged')}</span>
      </p>
    {/if}
  {:else if shown === 'correct' || shown === 'viewed'}
    {#key `${shown}:${outcome}:${attempts}`}
      <p class="line {shown}" data-testid={shown === 'viewed' ? 'feedback-solution' : 'feedback-correct'}>
        <Icon name={shown === 'viewed' ? 'book-open' : 'check'} />
        <span><strong>{parts.lead}</strong>{#if parts.rest}{' '}{parts.rest}{/if}</span>
      </p>
    {/key}
  {/if}
</div>

<style>
  .verdict {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .line {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    color: var(--text);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    animation: line-in var(--fade-base) var(--ease-out);
  }

  @keyframes line-in {
    from {
      opacity: 0;
      transform: translateY(2px);
    }
  }

  /* Reduced motion: a short fade only (D-50). */
  @keyframes line-fade {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .line {
      animation-name: line-fade;
    }
  }

  .line :global(.icon) {
    flex: none;
    width: var(--icon);
    height: var(--icon);
    margin-top: 3px;
  }

  /* A long word of a translation wraps inside the line on a narrow phone. */
  .line > span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .line strong {
    font-weight: var(--weight-semibold);
  }

  .correct :global(.icon),
  .correct strong {
    color: var(--success);
  }

  .wrong :global(.icon),
  .wrong strong {
    color: var(--danger);
  }

  /* A viewed solution is neither a success nor a failure: the accent, not green or red. */
  .viewed :global(.icon),
  .viewed strong {
    color: var(--accent-text);
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .note :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    margin-top: 4px;
  }
</style>
