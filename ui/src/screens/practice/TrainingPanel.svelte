<script lang="ts">
  // Practice by topic: a paused attempt first (Resume / Discard), then checks, due reviews,
  // delayed transfer and single topics. Empty lists use the shared compact Empty row (D-55).
  import { onMount } from 'svelte'
  import { content } from '../../lib/bridge/content'
  import { dueText } from '../../lib/format'
  import { topicTitle } from '../../lib/data/topic-title'
  import { t } from '../../lib/i18n'
  import { Empty, Row } from '../../lib/ui'
  import Section from '../plan/Section.svelte'
  import PausedAttempt from './PausedAttempt.svelte'
  import { kindLabel, mixedTopics, practice } from './practice.svelte'
  import { review as reviews } from './review.svelte'

  interface Props {
    /** Opens the discard confirmation (owned by the screen). */
    ondiscard: () => void
    /** Goes to today's queue. */
    onqueue: () => void
  }

  let { ondiscard, onqueue }: Props = $props()

  const DAY = 24 * 60
  const topics = content.topics()
  const review = $derived(
    topics.filter((tp) => {
      const ev = content.topicEvidence(tp.id)
      return ev.attempts > 1 || ev.assisted
    }),
  )
  const transfer = $derived(topics.filter((tp) => content.topicEvidence(tp.id).solvedMinutesAgo !== undefined))

  // The spaced review row shows what the core's queue holds today.
  onMount(() => {
    void reviews.load()
  })
  const queue = $derived(reviews.queue)
  const dueNow = $derived(queue ? queue.items.length : 0)
  const reviewFact = $derived(
    !queue
      ? ''
      : dueNow > 0
        ? t('practice.reviews.rowDue', { n: dueNow, answered: queue.answered_today, limit: queue.limit })
        : queue.next_due_utc !== null
          ? t('practice.reviews.rowNone', { when: dueText(new Date(queue.next_due_utc), content.now()) })
          : t('practice.reviews.rowEmpty'),
  )
  const mixed = $derived(mixedTopics())

  function hoursLeft(minutesAgo: number) {
    return Math.ceil((DAY - minutesAgo) / 60)
  }
</script>

<PausedAttempt {ondiscard} />

<Section title={t('practice.checks')} list>
  <Row
    icon="timer"
    tone="accent"
    title={kindLabel('quick')}
    fact={t('practice.quick.fact')}
    onclick={() => practice.request({ kind: 'quick' })}
  />
  <Row
    icon="target"
    title={kindLabel('exam')}
    fact={t('practice.exam.fact')}
    onclick={() => practice.request({ kind: 'exam' })}
  />
  <Row
    icon="shapes"
    title={kindLabel('mixed')}
    fact={mixed.length >= 2 ? t('practice.mixed.fact') : t('practice.mixed.noTopics')}
    onclick={() => practice.request({ kind: 'mixed' })}
  />
  <Row
    icon="refresh-cw"
    title={t('practice.reviews.row')}
    fact={reviewFact}
    tag={dueNow > 0 ? { label: String(dueNow), tone: 'current' } : undefined}
    onclick={onqueue}
  />
</Section>

<Section title={t('practice.review.title')} list={review.length > 0}>
  {#if review.length}
    {#each review as tp (tp.id)}
      <Row
        icon="refresh-cw"
        title={topicTitle(tp.id)}
        fact={t('practice.review.fact')}
        onclick={() => practice.request({ kind: 'review', topic: tp.id })}
      />
    {/each}
  {:else}
    <Empty title={t('practice.review.emptyTitle')} line={t('practice.review.emptyLine')} />
  {/if}
</Section>

<Section title={t('practice.transfer.title')} list={transfer.length > 0}>
  {#if transfer.length}
    {#each transfer as tp (tp.id)}
      {@const ago = content.topicEvidence(tp.id).solvedMinutesAgo ?? 0}
      {@const ready = ago >= DAY}
      <Row
        icon="timer"
        title={topicTitle(tp.id)}
        fact={ready ? t('practice.transfer.readyFact') : t('practice.transfer.lockedFact', { hours: hoursLeft(ago) })}
        tag={{ label: ready ? t('practice.transfer.ready') : t('practice.transfer.locked'), tone: ready ? 'current' : 'neutral' }}
        onclick={ready ? () => practice.request({ kind: 'transfer', topic: tp.id }) : undefined}
      />
    {/each}
  {:else}
    <Empty title={t('practice.transfer.emptyTitle')} line={t('practice.transfer.emptyLine')} />
  {/if}
</Section>

<Section title={t('practice.topics')} list>
  {#each topics as tp (tp.id)}
    <Row
      icon="pencil-line"
      title={topicTitle(tp.id)}
      fact={t('practice.topics.fact', { subject: content.subject(tp.subject).name })}
      onclick={() => practice.request({ kind: 'review', topic: tp.id })}
    />
  {/each}
</Section>
