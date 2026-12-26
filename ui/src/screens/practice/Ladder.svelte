<script lang="ts">
  // After a wrong answer: what went wrong at once, the explanation when asked for, then the topic.
  // Review takes no hints, so none of this shows before the answer.
  import type { TopicId } from '../../lib/demo'
  import { t } from '../../lib/i18n'
  import { isLesson, type LessonId } from '../../lib/lessons/registry'
  import { Button, Icon } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import RichText from '../../lib/ui/RichText.svelte'
  import { openLesson } from '../plan/plan.svelte'

  interface Props {
    repair: string
    explanation: string
    topic: TopicId | LessonId | null
    /** The explanation is open (the screen may widen for it). */
    open: boolean
  }

  let { repair, explanation, topic, open = $bindable() }: Props = $props()
  const uid = $props.id()
</script>

<ol class="ladder" aria-label={t('practice.ladder.label')}>
  <li class="on">
    <div>
      <h3>{t('practice.ladder.wrong')}</h3>
      <p data-testid="review-repair">{stripMarks(repair)}</p>
    </div>
  </li>
  {#if explanation}
    <li class:on={open}>
      <div>
        <button type="button" class="more" aria-expanded={open} aria-controls="{uid}-why" data-testid="ladder-explain" onclick={() => (open = !open)}>
          {t('practice.ladder.explanation')}
          <span class="turn" class:open aria-hidden="true"><Icon name="chevron-down" /></span>
        </button>
        <div class="reveal" class:open id="{uid}-why" inert={!open} data-testid="ladder-explanation">
          <div><RichText text={explanation} links="on" /></div>
        </div>
      </div>
    </li>
  {/if}
  {#if topic}
    <li>
      <div>
        <Button size="sm" iconEnd="arrow-right" onclick={() => openLesson(topic)}>{t(isLesson(topic) ? 'practice.reviews.openLesson' : 'practice.ladder.topic')}</Button>
      </div>
    </li>
  {/if}
</ol>

<style>
  .ladder {
    counter-reset: step;
  }

  li {
    position: relative;
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr);
    gap: var(--space-3);
    padding: var(--space-2) 0;
    counter-increment: step;
  }

  li::before {
    content: counter(step);
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-pill);
    color: var(--text-muted);
    font-size: var(--text-tiny);
  }

  li.on::before {
    border-color: var(--warning);
    color: var(--warning);
  }

  li:not(:last-child)::after {
    content: '';
    position: absolute;
    top: 36px;
    bottom: -4px;
    left: 10.5px;
    width: var(--border);
    background: var(--line-strong);
  }

  h3 {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  p {
    overflow-wrap: anywhere;
    color: var(--text);
    font-size: var(--text-small);
  }

  .more {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: var(--hit);
    margin: -5px 0;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    cursor: pointer;
  }

  .more :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    color: var(--text-muted);
  }

  .turn {
    display: inline-grid;
    transition: transform var(--dur-panel) var(--ease-spring);
  }

  .turn.open {
    transform: rotate(180deg);
  }

  .reveal {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    visibility: hidden;
    transition:
      grid-template-rows var(--dur-panel-exit) var(--ease-move),
      opacity var(--fade-panel-exit) var(--ease-move),
      visibility 0s linear var(--fade-panel-exit);
  }

  .reveal.open {
    grid-template-rows: 1fr;
    opacity: 1;
    visibility: visible;
    transition:
      grid-template-rows var(--dur-panel) var(--ease-spring),
      opacity var(--fade-panel) var(--ease-out),
      visibility 0s;
  }

  .reveal > div {
    min-height: 0;
    overflow: hidden;
  }

  .reveal :global(.rich) {
    padding-top: var(--space-2);
    font-size: var(--text-small);
  }
</style>
