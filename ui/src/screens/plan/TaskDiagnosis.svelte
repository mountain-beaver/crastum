<script lang="ts">
  // What the evidence says about one task: its category in words, the past answers with their
  // dates and what went wrong, and the tasks it builds on.
  import { content } from '../../lib/bridge/content'
  import type { KnowledgeMap, MapNode } from '../../lib/bridge/wire'
  import { data } from '../../lib/data/app.svelte'
  import { momentText } from '../../lib/format'
  import { t, tn } from '../../lib/i18n'
  import { Icon } from '../../lib/ui'
  import { categoryName } from './map.svelte'
  import Mark from './Mark.svelte'
  import { buildsOn, pastAnswers, type PastAnswer } from './overview.svelte'
  import { answerText } from './view'

  interface Props {
    map: KnowledgeMap
    node: MapNode
    /** The built-in topic; null for the lab and generated lessons, which keep no past answers here. */
    topic: string | null
    onchoose: (id: string) => void
    heading?: HTMLHeadingElement
  }

  let { map, node, topic, onchoose, heading = $bindable() }: Props = $props()

  const now = $derived(content.now())
  const past = $derived(topic ? pastAnswers(topic, node.id) : [])
  const builds = $derived(buildsOn(map, node.id))
  const input = $derived(data.pack(topic)?.tasks.find((x) => x.id === node.id)?.input)
  const scene = $derived(topic ? { topic, param: content.lesson(topic as never).scene.param } : {})

  const verdict = (a: PastAnswer) => (a.correct === null ? t('plan.task.answered') : a.correct ? t('plan.task.right') : t('plan.task.wrong'))
  /** The value is shown only when it is known: the store keeps the verdict, not the answer. */
  const line = (a: PastAnswer) => (a.given && input ? t('plan.task.value', { verdict: verdict(a), value: answerText(a.given, input, scene) }) : verdict(a))
  /** With no answers listed below (the lab, a practice run), the map's count and date stand in. */
  const summary = $derived(
    [
      past.length
        ? ''
        : node.evidence > 0 && node.last_utc !== null
          ? tn('plan.task.count', node.evidence, { when: momentText(new Date(node.last_utc), now) })
          : t('plan.task.none'),
      node.goal ? t('plan.task.goal') : '',
    ]
      .filter(Boolean)
      .join(' · '),
  )
</script>

<div class="diagnosis" data-testid="task-diagnosis" data-task={node.id}>
  <h3 bind:this={heading} tabindex="-1">{node.title}</h3>
  <p class="evidence">
    <Mark category={node.category} weak={node.weak} />
    <span>
      {categoryName(node.category)}{node.weak ? `, ${t('plan.task.fading')}` : ''}: {node.corrected ? t('plan.task.corrected') : t(`plan.map.catLine.${node.category}`)}
    </span>
  </p>
  {#if summary}<p class="meta">{summary}</p>{/if}

  {#if past.length}
    <h4>{t('plan.task.past')}</h4>
    <ul>
      {#each past as a (a.id)}
        <li data-testid="past-answer" data-correct={String(a.correct)}>
          <span class="icon" class:bad={a.correct === false} class:good={a.correct === true} aria-hidden="true">
            <Icon name={a.correct === false ? 'circle-x' : a.correct ? 'circle-check' : 'circle-dashed'} />
          </span>
          <span class="answer">{line(a)}{a.hints > 0 ? ` · ${tn('plan.task.hints', a.hints)}` : ''}</span>
          <time datetime={new Date(a.at).toISOString()}>{momentText(new Date(a.at), now)}</time>
          {#if a.repair}<span class="repair">{t('plan.task.repair', { text: a.repair })}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if builds.length}
    <p class="builds">
      <span>{t('plan.task.buildsOn')}</span>
      {#each builds as b (b.id)}
        <button type="button" data-testid="builds-on" data-task={b.id} onclick={() => onchoose(b.id)}>{b.title}</button>
      {/each}
    </p>
  {/if}
</div>

<style>
  .diagnosis {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  h3 {
    color: var(--text-strong);
    font-size: var(--text-lead);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    overflow-wrap: anywhere;
  }

  h4 {
    margin-top: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .evidence {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
  }

  .meta {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-1) var(--space-2);
    padding: var(--space-2) 0;
    border-top: var(--border) solid var(--line);
  }

  .icon {
    display: grid;
    color: var(--text-muted);
  }

  .good {
    color: var(--success);
  }

  .bad {
    color: var(--danger);
  }

  .answer {
    overflow-wrap: anywhere;
  }

  time {
    color: var(--text-muted);
    font-size: var(--text-meta);
    text-align: right;
  }

  .repair {
    grid-column: 2 / -1;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }

  .builds {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: var(--space-2);
    color: var(--text-muted);
  }

  .builds button {
    min-height: var(--hit);
    padding: 0;
    border: 0;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--accent-text);
    font: inherit;
    text-align: left;
    text-decoration: underline;
    text-underline-offset: 3px;
    cursor: pointer;
  }
</style>
