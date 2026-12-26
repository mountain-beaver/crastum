<script lang="ts">
  // Result of one run (core AssessmentResult): each question next to the learner's answer, the
  // answer key where it was wrong and the pack's explanation. Shown only after the run finished.
  import { stripMarks } from '../../lib/ui/meaning'
  import RichText from '../../lib/ui/RichText.svelte'
  import { content } from '../../lib/bridge/content'
  import { relativeTime } from '../../lib/format'
  import { topicTitle } from '../../lib/data/topic-title'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Icon } from '../../lib/ui'
  import { openLesson, planStore } from '../plan/plan.svelte'
  import { expectedText, givenText, type SceneContext } from '../../lib/data/answer'
  import { itemTopic, kindLabel, MIXED, passedTopics, practice } from './practice.svelte'

  const result = $derived(practice.recap)
  const when = $derived(result ? relativeTime(new Date(result.at), content.now()) : '')
  // A placement check with nothing passed would not change the order: no preview to offer.
  const canPlace = $derived(
    result?.kind === 'placement' && passedTopics(result).some((tp) => planStore.order.includes(tp)),
  )
  const title = $derived(result ? (result.topic === MIXED ? kindLabel('mixed') : topicTitle(result.topic, result.topic)) : '')
  /** The topic of one item: the run's, or in a mixed check the item's own pack. */
  const topicOf = (item: { source?: { pack: string } | null }) => (result ? itemTopic(result.topic, item) : null)
  // Scene answers are named as the topic's explorer names them (θ = 90°, m = 2 · b = 1).
  function sceneOf(item: { source?: { pack: string } | null }): SceneContext {
    const tp = content.topic(topicOf(item))
    return tp ? { topic: tp.id, param: content.lesson(tp.id).scene.param } : {}
  }

  let summary: HTMLElement | undefined = $state()

  // The summary takes focus when the result opens, so the whole score is read (E8).
  $effect(() => {
    if (result) summary?.focus({ preventScroll: true })
  })

  function previewPlacement() {
    if (!result) return
    planStore.openPlacement(passedTopics(result))
    router.go('plan', 'route')
  }
</script>

{#if result}
  <section class="summary" tabindex="-1" bind:this={summary} aria-labelledby="recap-heading">
    <h2 id="recap-heading">{t('practice.recap.heading', { score: result.result.score, total: result.result.total })}</h2>
    <p class="meta">{t('practice.results.fact', { goal: title, when })}</p>
  </section>

  <ol class="items" role="list">
    {#each result.result.items as item, i (item.id)}
      {@const ok = item.correct}
      {@const own = topicOf(item)}
      {@const scene = sceneOf(item)}
      <li class="item" data-testid="recap-item" data-correct={ok}>
        <span class="glyph" class:ok class:bad={!ok}>
          <Icon name={ok ? 'check' : 'x'} />
          <span class="sr-only">{ok ? t('common.answer.correct') : t('common.answer.wrong')}</span>
        </span>
        <div class="body">
          <p class="where">
            {t('practice.recap.question', { n: i + 1 })} · {topicTitle(own, title)}
          </p>
          <p class="prompt">{stripMarks(item.prompt)}</p>
          <dl class="answers">
            <div>
              <dt>{t('practice.recap.yours')}</dt>
              <dd>{givenText(item.given, item.expected, scene)}</dd>
            </div>
            {#if !ok}
              <div>
                <dt>{t('practice.recap.correct')}</dt>
                <dd>{expectedText(item.expected, scene)}</dd>
              </div>
            {/if}
          </dl>
          <div class="why"><RichText text={item.explanation} links="on" /></div>
          {#if !ok && own}
            <Button variant="quiet" size="sm" iconEnd="arrow-right" onclick={() => openLesson(own)}>
              {t('practice.recap.lesson')}
            </Button>
          {/if}
        </div>
      </li>
    {/each}
  </ol>

  <div class="foot">
    {#if canPlace}
      <Button variant="primary" onclick={previewPlacement}>{t('practice.recap.preview')}</Button>
    {/if}
    <Button onclick={() => router.go('plan', 'route')}>{t('practice.recap.curriculum')}</Button>
  </div>
{/if}

<style>
  .summary,
  .items {
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-1);
  }

  .summary {
    margin-bottom: var(--space-4);
    padding: var(--space-5) var(--space-6);
  }

  .summary:focus-visible {
    outline-offset: 6px;
  }

  h2 {
    color: var(--text-strong);
    font-size: var(--text-task);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-h2);
  }

  .meta {
    margin-top: 2px;
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .items {
    padding: 0 var(--space-6);
  }

  .item {
    display: flex;
    gap: var(--space-3);
    padding: var(--space-4) 0;
    overflow-wrap: anywhere;
  }

  .item + .item {
    border-top: var(--border) solid var(--line);
  }

  .glyph {
    display: grid;
    place-items: center;
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-pill);
  }

  .glyph.ok {
    background: var(--tag-success-bg);
    color: var(--success);
  }

  .glyph.bad {
    background: var(--tag-warning-bg);
    color: var(--warning);
  }

  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }

  .where {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .prompt {
    color: var(--text);
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
  }

  .answers {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-6);
    margin: var(--space-1) 0;
  }

  dt {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  dd {
    margin: 0;
    color: var(--text-strong);
    font-size: var(--text-body);
    font-variant-numeric: tabular-nums;
  }

  .why,
  .why :global(.rich) {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .body :global(.btn) {
    align-self: flex-start;
    margin-left: calc(-1 * var(--space-2));
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-6);
  }

  @media (max-width: 649px) {
    .summary {
      padding: var(--space-4);
    }

    .items {
      padding: 0 var(--space-4);
    }
  }
</style>
