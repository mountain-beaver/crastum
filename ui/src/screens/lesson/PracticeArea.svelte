<script lang="ts">
  import { sceneTitle } from './format'
  // What the topic sets before the conversation goes on. A built-in topic: its question, a short
  // explanation, its model and the core's task. A topic of the learner: the drafted lesson, if any.
  import { t } from '../../lib/i18n'
  import { IconButton } from '../../lib/ui'
  import GeneratedLesson from './GeneratedLesson.svelte'
  import LearnerBubble from './LearnerBubble.svelte'
  import type { LessonPage } from './lesson-page.svelte'
  import LessonScene from './LessonScene.svelte'
  import Question from './Question.svelte'
  import { saveWorkingState } from './session'
  import type { LessonThread } from './state.svelte'

  interface Props {
    page: LessonPage
    thread: LessonThread
  }

  let { page, thread }: Props = $props()

  const topic = $derived(page.topic)
  let foldedFor = $state<string | null>(null)
  const folded = $derived(foldedFor === thread.id)
  const generated = $derived(page.generated)

  /** `**term**` in a built-in explanation marks the key term. */
  function parts(s: string): { text: string; strong: boolean }[] {
    return s.split(/\*\*(.+?)\*\*/).map((text, i) => ({ text, strong: i % 2 === 1 }))
  }
</script>

{#if topic}
  {#if !page.landscape.current}
    {#key thread.id}
      <div class="model">
        {#if page.narrow.current}
          <div class="model-tools">
            <button type="button" class="fold" aria-expanded={!folded} onclick={() => (foldedFor = folded ? null : thread.id)}>
              {folded ? sceneTitle(topic.id, topic.id === 'slope' ? thread.shift : 0) : t('lesson.scene.fold')}
            </button>
            <IconButton icon="history" label={t('lesson.attempts.open')} data-testid="open-attempts" onclick={() => (page.attemptsOpen = true)} />
          </div>
        {/if}
        {#if !page.narrow.current || !folded}<LessonScene {page} />{/if}
      </div>
    {/key}
  {/if}
  {#if page.landscape.current && page.narrow.current}
    <IconButton icon="history" label={t('lesson.attempts.open')} data-testid="open-attempts" onclick={() => (page.attemptsOpen = true)} />
  {/if}
  <LearnerBubble text={t(`lesson.ask.${topic.id}`)} testid="learner-message" />
  <div class="tutor" data-testid="tutor-intro">
    <p class="text">
      {#each parts(t(`lesson.intro.${topic.id}`)) as part, i (i)}{#if part.strong}<strong>{part.text}</strong>{:else}{part.text}{/if}{/each}
    </p>
    <!-- What to do with the model below: it stays in hand while a task is answered. -->
    <p class="cue" data-testid="scene-cue">{t(`lesson.cue.${topic.id}`)}</p>
  </div>
  <Question
    {topic}
    {thread}
    next={page.next}
    allDone={page.allDone}
    onshift={() => saveWorkingState(thread)}
    onask={page.canAskTask ? page.attachExcerpt : undefined}
  />
{:else if page.own && generated}
  <div class="generated" data-testid="generated-lesson">
    <!-- One instance per thread, pack and revision: nothing of another lesson carries over. -->
    {#key `${thread.id}:${generated.pack_id}:${generated.rev}`}
      <GeneratedLesson {thread} item={generated} />
    {/key}
  </div>
{/if}

<style>
  .model { min-width: 0; }
  .model :global(.narrow .topline) { flex-wrap: wrap; }
  .model :global(.narrow .switcher) { flex-wrap: wrap; }
  @media (max-width: 480px) {
    .model :global(.narrow .reading) { order: 1; width: 100%; text-align: center; }
    .model :global(.narrow .attach) { margin-left: auto; }
  }
  .model :global(.stage:not(.expanded)) { margin: 0; }
  .model-tools { display: flex; align-items: center; }
  .fold {
    display: block;
    margin-inline-start: auto;
    padding-inline: var(--space-2);
    min-height: var(--hit);
    border: 0;
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-small);
    cursor: pointer;
  }
  @media (hover: hover) {
    .fold:hover { color: var(--text); }
  }
  .tutor {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-bottom: calc(-1 * var(--space-2));
  }

  .text {
    color: var(--text);
    font-size: var(--text-reading);
    line-height: var(--leading-body);
  }

  .text strong {
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  /* The action cue right above the scene (prototype's "lead"). */
  .cue {
    color: var(--text-muted);
    font-size: var(--text-small);
    line-height: 1.55;
  }
</style>
