<script lang="ts">
  // The end of a lesson: where the picture is wrong, where it is used, the one sentence to keep,
  // what comes back tomorrow, and what follows.
  import { commonOther, otherOf } from '../../lib/data/task-text'
  import { t, tn } from '../../lib/i18n'
  import { isLesson } from '../../lib/lessons/registry'
  import type { LessonText } from '../../lib/lessons/types'
  import { Icon } from '../../lib/ui'
  import { openLesson } from '../plan/plan.svelte'
  import { nextAfter, stepTitle, untried } from '../plan/step'
  import type { CourseTasks } from './tasks.svelte'

  let { id, text, tasks, next, onopen }: { id: string; text: LessonText; tasks: CourseTasks; next?: string; onopen: (task: string) => void } = $props()

  const open = $derived(tasks.list.filter((x) => !x.finished))
  const missed = $derived(tasks.missed)
  const how = $derived.by(() => {
    const list = missed.length ? missed : tasks.list
    return t(commonOther(list.map((x) => otherOf(x.view))) === 'example' ? 'common.return.example' : 'common.return.numbers')
  })
  const titles = $derived(missed.map((x) => x.view?.title ?? '').join(', '))

  // The button leads along the learner's goal; without one, to the lesson the text names, unless it is done.
  const goal = $derived(nextAfter(id))
  const step = $derived(goal.kind === 'step' ? goal.id : goal.kind === 'none' && isLesson(next) && untried(next) ? next : null)
</script>

<footer data-testid="course-ending">
  <p class="keep"><span>{t('course.keep')}</span>{text.keep}</p>

  <dl>
    <div>
      <dt>{t('course.limits')}</dt>
      <dd>{text.limits}</dd>
    </div>
    <div>
      <dt>{t('course.uses')}</dt>
      <dd>{text.uses}</dd>
    </div>
    <div data-testid="course-return">
      <dt>{t('course.return')}</dt>
      {#if missed.length}<dd>{t('course.return.missed', { how, titles })}</dd>{/if}
      {#if open.length}
        <dd>{tn('course.return.left', open.length)}</dd>
        <dd><button type="button" class="link" onclick={() => onopen(open[0].id)}>{t('course.return.open')}</button></dd>
      {:else if !missed.length}
        <dd>{t('course.return.clean', { how })}</dd>
      {/if}
    </div>
  </dl>

  {#if step}
    <button type="button" class="next" data-testid="course-next" onclick={() => openLesson(step)}>
      <span><small>{t('course.next')}</small><strong>{stepTitle(step)}</strong>{step === next ? text.next.why : ''}</span>
      <Icon name="arrow-right" />
    </button>
  {:else if goal.kind === 'done'}
    <p class="next later" data-testid="course-next">{t('course.next.done')}</p>
  {:else if goal.kind === 'none' && !isLesson(next)}
    <div class="next later" data-testid="course-next">
      <span>{#if !text.next.last}<small>{t('course.next.later')}</small>{/if}<strong>{text.next.title}</strong>{text.next.why}</span>
    </div>
  {/if}
</footer>

<style>
  footer {
    padding-bottom: clamp(56px, 12vh, 120px);
  }

  .keep {
    color: var(--text-strong);
    font-size: 24px;
    font-weight: var(--weight-medium);
    line-height: 1.35;
    letter-spacing: var(--tracking-h2);
    text-wrap: pretty;
  }

  .keep span {
    display: block;
    margin-bottom: var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-small);
    font-weight: var(--weight-regular);
    letter-spacing: 0;
  }

  dl {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    margin-block: var(--space-10);
  }

  dt {
    margin-bottom: var(--space-1);
    color: var(--text-strong);
    font-size: 16px;
    font-weight: var(--weight-medium);
  }

  dd {
    font-size: 16px;
    line-height: 1.6;
    text-wrap: pretty;
  }

  .link {
    min-height: var(--hit);
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-strong);
    font-size: inherit;
    text-decoration: underline;
    text-decoration-color: var(--text-muted);
    text-underline-offset: 4px;
    cursor: pointer;
  }

  .next {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-5);
    width: calc(100% + 2 * var(--space-6));
    margin-inline: calc(-1 * var(--space-6));
    padding: var(--space-6);
    border: 0;
    border-radius: 20px;
    background: var(--surface);
    color: var(--text);
    font-size: 15px;
    line-height: 1.5;
    text-align: start;
    transition: background-color var(--dur-fast) var(--ease-out);
  }

  button.next {
    cursor: pointer;
  }

  .later {
    background: none;
    padding-block: 0;
  }

  .next small,
  .next strong {
    display: block;
  }

  .next small {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .next strong {
    margin-block: var(--space-1);
    color: var(--text-strong);
    font-size: 20px;
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-h2);
  }

  @media (hover: hover) {
    button.next:hover {
      background: var(--surface-raised);
    }
  }

  @media (max-width: 1099px) {
    .keep {
      font-size: 20px;
    }

    .next {
      width: calc(100% + 2 * var(--space-2));
      margin-inline: calc(-1 * var(--space-2));
      padding-inline: var(--space-4);
      border-radius: var(--radius-2xl);
    }
  }
</style>
