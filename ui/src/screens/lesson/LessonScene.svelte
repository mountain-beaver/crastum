<script lang="ts">
  // The interactive model of a built-in topic: the one the lesson opens with, or the card a
  // reply brought (`block`, at the place `at`). One card per topic is live; the others are folded.
  import { byButton } from './button-words'
  import { submit } from './session'
  import CoreSampleLine from './CoreSampleLine.svelte'
  import { snap } from './format'
  import type { LessonPage } from './lesson-page.svelte'
  import { OPENING, sceneTarget, type SceneBlock } from './visuals/scene'
  import SceneCard from './visuals/SceneCard.svelte'

  interface Props {
    page: LessonPage
    block?: SceneBlock
    at?: string
  }

  let { page, block, at = OPENING }: Props = $props()

  const topic = $derived(page.topic)
  const thread = $derived(page.thread)
  const to = $derived(block ? sceneTarget(topic?.id ?? null, block) : null)
</script>

{#snippet coreSample()}
  {#if topic && thread}
    <CoreSampleLine sample={page.sample} angle={snap(thread.value, topic.range.step, topic.range.min, topic.range.max)} />
  {/if}
{/snippet}

{#if !block && topic && thread}
  {@const th = thread}
  <SceneCard
    {topic}
    thread={th}
    live={page.landscape.current || th.sceneAt === OPENING}
    at={th.value}
    compact={page.landscape.current}
    onreopen={() => (th.sceneAt = OPENING)}
    onattach={() => page.attach('graph')}
    onask={(text) => void page.talk.ask(byButton(text), null)}
    status={topic.id === 'sine' ? coreSample : undefined}
    onenter={page.sceneTask(th) ? () => void submit(th, topic) : undefined}
  />
{:else if block && topic && thread && to}
  {@const th = thread}
  {@const live = !page.landscape.current && th.sceneAt === at}
  <SceneCard
    {topic}
    thread={th}
    {live}
    arrive={page.arrived === at}
    at={to.value}
    onreopen={() => page.reopen(th, block, at)}
    onattach={() => page.attach('graph')}
    onask={(text) => void page.talk.ask(byButton(text), null)}
    onenter={page.sceneTask(th) ? () => void submit(th, topic) : undefined}
  />
{/if}
