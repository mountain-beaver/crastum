<script lang="ts">
  // One map in a sheet: how its tasks build on each other, then the diagnosis of the chosen task.
  import { tick, untrack } from 'svelte'
  import { content } from '../../lib/bridge/content'
  import type { PlanId, TopicId } from '../../lib/demo'
  import { t, tn } from '../../lib/i18n'
  import { LESSON_IDS } from '../../lib/lessons/registry'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Sheet } from '../../lib/ui'
  import LayerGraph, { type LayerNode } from '../../lib/ui/LayerGraph.svelte'
  import { practice } from '../practice/practice.svelte'
  import { GLYPH, categoryName, mapStore } from './map.svelte'
  import { nextStep, topicMaps } from './overview.svelte'
  import { evidenceOf, openLesson, planStore, topicDone } from './plan.svelte'
  import { topicSheet } from './sheet.svelte'
  import TaskDiagnosis from './TaskDiagnosis.svelte'
  import { opensNextTopics, taskName, topicTitle } from './view'

  /** Kept while the sheet closes, so its content does not change during the exit animation. */
  let pack: string | null = $state(null)
  let open = $state(false)
  let heading: HTMLHeadingElement | undefined = $state()
  let retrying = $state(false)

  $effect(() => {
    const want = mapStore.pack
    untrack(() => {
      if (want) pack = want
      open = want !== null
    })
  })

  const choice = $derived(mapStore.choices.find((c) => c.pack_id === pack))
  const topic = $derived((choice?.topic ?? null) as TopicId | null)
  const lesson = $derived(choice?.lesson)
  const map = $derived(mapStore.map?.pack === pack ? mapStore.map : topic ? (topicMaps.maps[topic] ?? null) : null)
  const gone = $derived(topicSheet.listed && !choice && !map)
  const title = $derived(choice?.label ?? map?.title ?? t('plan.sheetTopic.title'))
  const next = $derived(nextStep())
  const node = $derived(map?.nodes.find((n) => n.id === topicSheet.task) ?? null)
  const evidence = $derived(topic || lesson ? evidenceOf((topic ?? lesson) as TopicId) : null)
  /** Minutes since the topic was solved; a delayed check opens a day after. */
  const solvedAgo = $derived(evidence?.solvedMinutesAgo)

  const nodes: LayerNode[] = $derived(
    (map?.nodes ?? []).map((n) => ({
      id: n.id,
      layer: n.layer,
      order: n.order,
      label: n.title,
      aria: next?.topic === topic && next?.task === n.id ? t('plan.task.nameNext', { name: taskName(n) }) : taskName(n),
      tone: `cat-${n.category}`,
      glyph: GLYPH[n.category],
      sub: categoryName(n.category),
      dim: n.weak,
      current: next?.topic === topic && next?.task === n.id,
      attrs: { 'data-category': n.category, 'data-weak': String(n.weak), 'data-corrected': String(n.corrected), 'data-layer': String(n.layer) },
    })),
  )

  const fact = $derived.by(() => {
    if (!evidence || !evidence.attempts) return ''
    const done = topicDone(evidence)
    const params = { done: evidence.stepsDone, total: evidence.stepsTotal, attempts: evidence.attempts }
    if (done && !evidence.assisted && evidence.attempts <= evidence.stepsTotal) return t('plan.fact.clean', params)
    return t(evidence.assisted ? 'plan.fact.assisted' : 'plan.fact.plain', params)
  })

  const opensNext = $derived.by(() => {
    const id: PlanId | null = topic ?? lesson ?? null
    const candidates: PlanId[] = [...planStore.order, ...content.topics().map((tp) => tp.id), ...LESSON_IDS]
    return opensNextTopics(id, candidates, (c) => content.topicRequires(c), topicTitle, 3)
  })

  async function choose(id: string) {
    topicSheet.task = id
    await tick()
    heading?.scrollIntoView({ block: 'center' })
  }

  /** A prerequisite's button leaves with the old diagnosis: focus goes to the new heading. */
  async function jump(id: string) {
    await choose(id)
    heading?.focus()
  }

  async function retry() {
    if (retrying) return
    retrying = true
    await mapStore.load()
    retrying = false
  }

  function practise(kind: 'review' | 'transfer', id: TopicId) {
    if (practice.request({ kind, topic: id })) router.go('practice', 'training')
  }

  /** Opened from outside the screen there is no opener to return to: the node of the map takes focus. */
  async function closed() {
    const last = pack
    topicSheet.close()
    await tick()
    // WebKit leaves the focus on the closed dialog for a moment, then drops it to the page.
    const at = document.activeElement
    if (at && at !== document.body && !at.closest('dialog:not([open])')) return
    const id = last?.replace(/^atlas\./, '')
    const to = document.querySelector<HTMLElement>(`[data-testid=map-node][data-id="${id}"]`) ?? document.querySelector<HTMLElement>('[data-page-heading]')
    to?.focus()
  }
</script>

{#snippet footer()}
  <Button variant="quiet" icon="notebook-pen" onclick={() => openLesson(topic!, { notes: true })}>{t('plan.sheetTopic.notes')}</Button>
  <Button onclick={() => openLesson(topic!)}>{t('plan.route.openTopic')}</Button>
  <Button variant="primary" onclick={() => practise('review', topic!)}>{t('plan.route.practice')}</Button>
{/snippet}

{#snippet lessonFooter()}
  <Button variant="primary" onclick={() => openLesson(lesson!)}>{t('plan.sheetTopic.openLesson')}</Button>
{/snippet}

<Sheet bind:open {title} onclose={closed} testid="topic-sheet" footer={topic ? footer : lesson ? lessonFooter : undefined}>
  <div class="body" data-testid="topic-map" data-pack={map?.pack}>
    {#if mapStore.error || retrying}
      <div class="failed" data-testid="topic-map-error">
        <p class="error" role="alert">{mapStore.error ?? t('plan.sheetTopic.loading')}</p>
        <div><Button size="sm" onclick={() => void retry()}>{t('action.retry')}</Button></div>
      </div>
    {/if}
    {#if map}
      {#if fact}<p class="muted" data-testid="topic-fact">{fact}</p>{/if}
      {#if opensNext.length}<p class="muted" data-testid="topic-opens-next">{t('plan.sheetTopic.opensNext', { topics: opensNext.join(', ') })}</p>{/if}
      <LayerGraph
        {nodes}
        links={map.links}
        label={t('plan.sheetTopic.graph', { title })}
        hint={t('plan.sheetTopic.hint')}
        selected={topicSheet.task}
        testid="task-graph"
        nodeTestid="task-node"
        onactivate={choose}
      />
      <div class="under" aria-live="polite">
        {#if node}
          <TaskDiagnosis {map} {node} {topic} onchoose={jump} bind:heading />
        {:else}
          <p class="muted">{t('plan.sheetTopic.choose')}</p>
        {/if}
      </div>
      {#if topic && solvedAgo !== undefined}
        <div class="delayed" data-testid="delayed-check">
          {#if solvedAgo >= 24 * 60}
            <Button size="sm" icon="timer" onclick={() => practise('transfer', topic)}>{t('plan.sheetTopic.delayed')}</Button>
            <p class="muted">{t('plan.sheetTopic.delayedLine')}</p>
          {:else}
            <p class="muted">{tn('plan.sheetTopic.delayedWait', Math.ceil((24 * 60 - solvedAgo) / 60))}</p>
          {/if}
        </div>
      {/if}
    {:else if gone}
      <p class="muted">{t('plan.sheetTopic.gone')}</p>
    {:else if !mapStore.error}
      <p class="muted" role="status">{t('plan.sheetTopic.loading')}</p>
    {/if}
  </div>
</Sheet>

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .failed {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .error {
    color: var(--danger);
  }

  .muted {
    color: var(--text-muted);
  }

  .under {
    padding-top: var(--space-3);
    border-top: var(--border) solid var(--line);
  }

  .delayed {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    padding-top: var(--space-3);
    border-top: var(--border) solid var(--line);
  }
</style>
