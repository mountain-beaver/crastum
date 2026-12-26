<script lang="ts">
  import type { Goal } from '../../lib/bridge/places'
  import { untrack } from 'svelte'
  import { data } from '../../lib/data/app.svelte'
  import { returnedQuestion } from '../../lib/data/returned-question.svelte'
  import { toast } from '../../lib/ui/toast.svelte'
  import { places } from '../../lib/data/places.svelte'
  import { localDayStart } from '../../lib/format'
  import { due } from '../../shell/due.svelte'
  import { exampleGoal, exampleMarks } from '../plan/goals'
  import { content } from '../../lib/bridge/content'
  import type { StartMode } from '../../lib/data/initial-prompt'
  import type { TopicId } from '../../lib/demo'
  import { demoStorage } from '../../lib/demo/storage'
  import { t } from '../../lib/i18n'
  import { lessonByTitle } from '../../lib/lessons/listing'
  import { router } from '../../lib/router/router.svelte'
  import AskField from './AskField.svelte'
  import ConnectModel from './ConnectModel.svelte'
  import { lastThread, resumeOf, threadOf } from './model'
  import { planStep } from './next'
  import { ownRows } from './rows'
  import Shelf from './Shelf.svelte'

  const headingId = $props.id()

  let request = $state('')
  let mode: StartMode = $state(demoStorage.get('startMode') === 'guided' ? 'guided' : 'explain')
  let input: HTMLTextAreaElement | undefined = $state()

  const resume = $derived(resumeOf(lastThread()?.id ?? ''))

  const count = $derived(places.port ? places.due : due.count)
  const subjects = $derived(places.groups.filter(g => g.due).map(g => g.subject))
  const returning = $derived(resume?.thread.updatedUtc && data.now - resume.thread.updatedUtc >= 3 * 86400000)
  // The same step the plan screen shows, so both name it alike. It waits for the skills: without
  // them every topic would read as never practised.
  const read = $derived(places.status === 'ready')
  const example = $derived(exampleGoal(exampleMarks(), places.computed ? places.skills : null))
  let goals = $state.raw<Goal[]>([])
  const planned = $derived(read ? planStep(goals, demoStorage.get('currentGoal') ?? '', resume ? example : null, places.computed) : null)
  $effect(() => {
    const port = places.port
    let stale = false
    goals = []
    if (port?.goalList) {
      void data.call(() => port.goalList({ day_start_utc: localDayStart(new Date()) })).then(result => {
        if (!stale && result) goals = result
      })
    }
    return () => { stale = true }
  })

  function openPlanned() {
    if (!planned) return
    const { step, own } = planned
    if (step.thread_id) router.openThread(step.thread_id)
    else if (own) router.go('plan', 'route')
    else onopen(step.id as TopicId)
  }

  const rows = $derived(
    ownRows({ due: count, dueSubjects: subjects, planned, resume, openReview: () => router.go('practice', 'review'), openPlanned }),
  )

  // Opening the screen puts the caret in the field (keyboard and mouse). On touch screens the
  // keyboard would cover the page, so the page heading takes focus instead, as on every other
  // route (B4).
  let freshHandled = router.freshToken
  $effect(() => {
    // New topic while already here: start from an empty field.
    if (router.freshToken !== freshHandled) {
      freshHandled = router.freshToken
      request = ''
    }
    const token = router.focusToken
    const moved = token !== router.focusHandled
    router.focusHandled = token
    if (!window.matchMedia('(pointer: coarse)').matches) input?.focus({ preventScroll: true })
    else if (moved) document.getElementById(headingId)?.focus({ preventScroll: true })
  })

  function onopen(topic: TopicId) {
    const th = threadOf(topic)
    if (th) router.openThread(th.id)
  }

  function onmode(next: StartMode) {
    mode = next
    demoStorage.set('startMode', next)
  }

  // A question whose topic was refused comes back, before anything typed meanwhile.
  $effect(() => {
    if (!returnedQuestion.text) return
    untrack(() => (request = [returnedQuestion.take(), request].filter((s) => s.trim()).join('\n\n')))
  })

  let opening = false

  async function submit() {
    const text = request.trim()
    if (!text || opening) return
    const builtin = content.topics().find((tp) => tp.title.toLowerCase() === text.toLowerCase())
    if (builtin) return onopen(builtin.id)
    const lesson = lessonByTitle(text)
    if (lesson) return router.go('course', lesson)
    // The topic is on screen at the press and stored right after. A refusal brings the question back.
    opening = true
    const started = content.startTopicNow({ text, mode })
    if (!started) return
    router.openThread(started.id)
    const saved = await started.saved
    opening = false
    if (saved) return
    returnedQuestion.put(text)
    toast.show(t('lesson.start.notSaved'), { tone: 'alert' })
    await router.leaveThread(started.id)
  }
</script>

<div class="start" data-testid="start">
  <div class="col" data-flip>
    <h1 id={headingId} tabindex="-1" data-page-heading>{t('lesson.start.heading')}</h1>
    <AskField bind:value={request} bind:input {mode} {onmode} labelledby={headingId} onsubmit={() => void submit()} />
    <ConnectModel />
    {#if returning}<p>{t('lesson.start.return')}</p>{/if}
    <Shelf own={rows} {onopen} next={example.steps.find(s => s.state === 'next')?.id} />
  </div>
</div>

<style>
  .col {
    container: start / inline-size;
    width: min(980px, 100% - 2 * max(var(--page-gutter), var(--space-5)));
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    padding: 72px 0 var(--space-12);
  }
  h1 {
    max-width: 15em;
    font-size: var(--text-display);
    font-weight: var(--weight-semibold);
    line-height: 1.06;
    letter-spacing: var(--tracking-display);
    color: var(--text-strong);
    overflow-wrap: anywhere;
    text-wrap: balance;
  }
  p {
    margin-bottom: calc(-1 * var(--space-3));
    color: var(--text-muted);
    font-size: var(--text-small);
  }
  @media (max-width: 649px), (max-height: 480px) {
    .col { padding-top: var(--space-8); gap: var(--space-4); }
  }
  @media (max-height: 480px) {
    .col { padding-top: var(--space-4); }
  }
</style>
