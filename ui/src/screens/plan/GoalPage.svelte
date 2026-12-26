<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import { content } from '../../lib/bridge/content'
  import type { Goal, GoalStep, PlacesPort } from '../../lib/bridge/places'
  import { data, packIdOf } from '../../lib/data/app.svelte'
  import { places } from '../../lib/data/places.svelte'
  import { demoStorage } from '../../lib/demo/storage'
  import type { PlanId } from '../../lib/demo'
  import { localDayStart } from '../../lib/format'
  import { formatDate, t, tn } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Dialog, Icon, IconButton, PageHeading, Segmented, Sheet, toast } from '../../lib/ui'
  import { PLACE_ICON } from '../../shell/place-icons'
  import GoalEditor from './GoalEditor.svelte'
  import GoalMap from './GoalMap.svelte'
  import GoalRoute from './GoalRoute.svelte'
  import { displayGoal, exampleGoal, exampleMarks, links, question } from './goals'
  import { forecast } from './overview.svelte'
  import { openLesson, planStore, planUi, undoPlan } from './plan.svelte'
  import { openSlip } from './step'
  import { topicSheet } from './sheet.svelte'

  let { weekly }: { weekly: () => void } = $props()
  const mobile = new MediaQuery('max-width: 760px')
  const map = $derived(router.tab === 'map')
  const tabs = $derived([
    { value: 'route', label: t('plan.goal.plan'), icon: 'list-checks' as const },
    { value: 'map', label: t('plan.view.map'), icon: 'workflow' as const },
  ])
  let goals = $state.raw<Goal[]>([])
  let marks = $state.raw(exampleMarks())
  let chosen = $state(demoStorage.get('currentGoal') ?? '')
  let editor = $state(false)
  let deleting = $state(false)
  let details = $state(false)
  let selected = $state('')
  let failed = $state(false)
  let busy = $state(false)
  let firstAction = $state<HTMLButtonElement>()
  let editButton = $state<HTMLButtonElement>()
  let menu = $state<HTMLDetailsElement>()
  let version = 0
  const example = $derived(exampleGoal(marks, places.computed ? places.skills : null))
  const goal = $derived.by(() => {
    const saved = goals.find(g => g.id === chosen)
    if (!saved) return example
    return places.computed ? saved : displayGoal(saved)
  })
  const folder = $derived(places.folders.find(f => f.id === goal.folder_id))
  const settled = $derived(goal.steps.filter(s => s.state === 'settled').length)
  const step = $derived(goal.steps.find(s => s.id === selected))
  const weeks = $derived(forecast(planStore.order, planStore.budget).weeks)

  $effect(() => {
    const port = places.port
    void places.skills
    void data.threads
    untrack(() => void load(port))
  })
  $effect(() => {
    const el = editButton
    planUi.editButton = el
    return () => { if (planUi.editButton === el) planUi.editButton = undefined }
  })

  async function load(port: PlacesPort | null) {
    const seq = ++version
    if (!port) { goals = []; failed = true; return }
    const result = await data.call(() => port.goalList({ day_start_utc: localDayStart(new Date()) }), { quiet: true })
    if (seq !== version) return
    failed = !result
    if (result) goals = result
  }

  // Without the skills the built-in plan would read as never practised, so they are read again too.
  function retry() {
    void places.refresh()
    void load(places.port)
  }

  function closeMenu() {
    if (menu) menu.open = false
  }

  function choose(id: string) {
    closeMenu()
    selected = ''
    details = false
    chosen = id
    demoStorage.set('currentGoal', id)
  }

  function saved(g: Goal) {
    version++
    goals = [...goals.filter(item => item.id !== g.id), g]
    choose(g.id)
    router.setTab('route')
  }

  async function remove() {
    const port = places.port
    const id = goal.id
    if (!port || !id || busy) return
    busy = true
    const ok = await data.call(async () => { await port.goalDelete({ id }); return true })
    busy = false
    if (!ok) return
    version++
    deleting = false
    goals = goals.filter(g => g.id !== id)
    choose(goals[0]?.id ?? '')
  }

  async function select(id: string) {
    const within = details
    selected = id
    details = true
    if (within) {
      await tick()
      firstAction?.focus()
    }
  }

  async function update(g: Goal, s: GoalStep, change: { known: boolean } | { thread_id: string }) {
    const port = places.port
    if (!port) return false
    const result = await data.call(() => port.goalStep({ goal_id: g.id, step_id: s.id, ...change }))
    if (!result) return false
    version++
    goals = goals.map(item => item.id === g.id ? result : item)
    return true
  }

  async function mark(s: GoalStep) {
    if (busy) return
    if (!goal.id) {
      const updated = s.known ? marks.filter(id => id !== s.id) : [...marks, s.id]
      if (demoStorage.setJson('planKnown', updated)) marks = updated
      else toast.show(t('plan.goal.saveError'))
      return
    }
    busy = true
    await update(goal, s, { known: !s.known })
    busy = false
  }

  // Retain a created topic across a refused link so retry cannot duplicate it.
  const pending = new Map<string, string>()
  async function start(s: GoalStep) {
    if (busy) return
    const g = goal
    if (!g.id) {
      details = false
      if (s.state === 'next' && g.reason === 'gap') openSlip(s.id as PlanId)
      else openLesson(s.id as PlanId)
      return
    }
    if (s.thread_id) { details = false; router.openThread(s.thread_id); return }
    busy = true
    try {
      const key = JSON.stringify([g.id, s.id])
      const id = pending.get(key) ?? (await content.startTopic({ text: question(s), mode: 'guided' }))?.id
      if (!id) return
      pending.set(key, id)
      if (!await places.move(id, g.subject, g.folder_id)) return
      if (!await update(g, s, { thread_id: id })) return
      pending.delete(key)
      details = false
      if (router.area === 'plan' && goal.id === g.id) router.openThread(id)
    } finally {
      busy = false
    }
  }

  async function diagnose(s: GoalStep) {
    details = false
    await tick()
    topicSheet.open(packIdOf(s.id as PlanId))
  }
</script>

<svelte:window onpointerdown={e => { if (!menu?.contains(e.target as Node)) closeMenu() }}
  onkeydown={e => { if (e.key === 'Escape' && menu?.open) { closeMenu(); menu.querySelector('summary')?.focus() } }} />

<div class="page" class:map class:canvas={map && !mobile.current} data-place={goal.subject} data-testid="plan-view" data-view={map ? 'map' : 'route'} data-flip>
  <div class="top">
    <details bind:this={menu} onfocusout={e => { if (e.relatedTarget && !menu?.contains(e.relatedTarget as Node)) closeMenu() }}>
      <summary><Icon name={PLACE_ICON[goal.subject]} /><span>{t(`shell.place.${goal.subject}`)}</span><span class="sr-only">{t('plan.goal.choose')}</span><Icon name="chevron-down" /></summary>
      <div class="menu">
        {#each [example, ...goals] as item (item.id)}
          <button data-place={item.subject} aria-pressed={goal.id === item.id} onclick={() => choose(item.id)}>
            <Icon name={PLACE_ICON[item.subject]} /><span>{item.name}</span>{#if goal.id === item.id}<Icon name="check" />{/if}
          </button>
        {/each}
        <Button variant="ghost" icon="plus" disabled={!places.port} onclick={() => { closeMenu(); editor = true }}>{t('plan.goal.new')}</Button>
        {#if goal.id}
          <Button variant="ghost" icon="trash-2" onclick={() => { closeMenu(); deleting = true }}>{t('plan.goal.delete')}</Button>
        {:else}
          <Button variant="ghost" icon="calendar-days" onclick={weekly}>{t('plan.goal.weekly')}</Button>
        {/if}
      </div>
    </details>
    <Segmented label={t('plan.views')} value={map ? 'map' : 'route'} options={tabs} onchange={v => router.setTab(v)} />
  </div>

  {#if failed || places.status === 'failed'}
    <p role="alert">{t('plan.goal.load')} <Button onclick={retry}>{t('action.retry')}</Button></p>
  {/if}
  <header data-testid="plan-strip">
    <div>
      <div class="title" data-testid="plan-goal">
        <PageHeading text={goal.name} />
        {#if !goal.id && !map}
          <IconButton bind:element={editButton} icon="pencil-line" label={t('plan.edit')} onclick={() => planStore.sheet = 'edit'} />
          {#if planStore.previous}<IconButton icon="rotate-ccw" label={t('plan.undo')} onclick={undoPlan} />{/if}
        {/if}
      </div>
      {#if !goal.id && !map}
        <p data-testid="plan-pace">
          <span>{tn('plan.strip.pace', planStore.settings.days, { minutes: planStore.settings.minutes })}</span>
          {#if weeks} · <span data-testid="plan-horizon">{tn('plan.strip.weeks', weeks)}</span>{/if}
        </p>
      {:else if !map && goal.about && goal.about !== goal.name}<p>{goal.about}</p>{/if}
      {#if folder}
        <p>{folder.name}{#if folder.test_date} · {t('plan.goal.test', { date: formatDate(new Date(folder.test_date + 'T12:00:00'), { day: 'numeric', month: 'long', year: 'numeric' }) })}{/if}</p>
      {/if}
    </div>
    <div class="progress">
      <p>{t('plan.goal.settled')} <b>{t('plan.goal.progress', { count: settled, total: goal.steps.length })}</b></p>
      {#if !map}
        <div class="bars">
          {#each goal.steps as s (s.id)}<i class={s.state} title="{s.title} · {t(`plan.goal.${s.state}`)}"></i>{/each}
        </div>
      {/if}
    </div>
  </header>

  {#key goal.id}
    {#if map}
      <GoalMap {goal} mobile={mobile.current} {select} selected={details ? selected : ''} />
    {:else}
      <GoalRoute {goal} {busy} {start} {select} create={() => editor = true} />
      {#if !goal.id}<div class="weekly"><Button variant="ghost" icon="calendar-days" onclick={weekly}>{t('plan.goal.weekly')}</Button></div>{/if}
    {/if}
  {/key}
</div>

{#if editor && places.port}<GoalEditor port={places.port} onsave={saved} onclose={() => editor = false} />{/if}
<Dialog bind:open={deleting} title={t('plan.goal.delete')} description={t('plan.goal.confirm', { name: goal.name })}>
  {#snippet footer()}
    <Button data-initial-focus onclick={() => deleting = false}>{t('action.cancel')}</Button>
    <Button disabled={busy} onclick={remove}>{t('plan.goal.delete')}</Button>
  {/snippet}
</Dialog>
<Sheet bind:open={details} title={step?.title ?? ''} testid="goal-step">
  {#if step}
    {@const s = step}
    {@const related = links(goal, s)}
    <div class="detail" data-place={goal.subject}>
      <p>{s.about}</p>
      <p aria-live="polite">{t(`plan.goal.${s.state}`)} · {t('plan.goal.minutes', { n: s.minutes })}</p>
      <div class="actions">
        <Button bind:element={firstAction} variant="primary" disabled={busy} onclick={() => start(s)}>{t(s.thread_id ? 'plan.strip.continue' : 'plan.route.openTopic')}</Button>
        <Button disabled={busy} onclick={() => mark(s)}>{t(s.known ? 'plan.goal.undo' : 'plan.goal.know')}</Button>
        {#if !goal.id}<Button icon="workflow" onclick={() => diagnose(s)}>{t('plan.map.openMap')}</Button>{/if}
      </div>
      {#each [related.before, related.after] as group, i}
        {#if group.length}
          <h3>{t(i ? 'plan.goal.after' : 'plan.goal.before')}</h3>
          {#each group as other (other.id)}
            <button class="link" onclick={() => select(other.id)}>{other.title}<small>{t(`plan.goal.${other.state}`)}</small></button>
          {/each}
        {/if}
      {/each}
    </div>
  {/if}
</Sheet>

<style>
  .page :global(.icon), .detail :global(.icon) { color: inherit; }
  .page { width: min(1000px, 100% - 2 * var(--page-gutter)); margin-inline: auto; padding-bottom: 48px; overflow-wrap: anywhere; }
  .canvas { width: 100%; display: flex; flex-direction: column; height: 100%; min-height: 480px; padding: 0; }
  .top, header, .actions, .title, summary, .menu button, .link { display: flex; align-items: center; gap: 8px; }
  .top { min-height: 54px; justify-content: space-between; }

  .canvas .top, .canvas header { padding-inline: 24px; }
  details { position: relative; min-width: 0; }
  summary { list-style: none; min-height: 44px; cursor: pointer; font-size: 15px; font-weight: 500; }
  summary::-webkit-details-marker { display: none; }
  summary span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  summary :global(.icon:first-child), .menu button :global(.icon:first-child) { color: var(--subject); }
  .menu {
    position: absolute; z-index: 4; width: min(320px, 100vw - 40px); max-height: 65vh; overflow-y: auto;
    background: var(--surface-raised); padding: 8px; border-radius: 12px; box-shadow: var(--shadow-2); display: grid;
  }
  .menu button, .link { color: var(--text-strong); min-height: 44px; border: 0; background: transparent; padding: 10px 12px; font: inherit; text-align: start; border-radius: 8px; cursor: pointer; }
  .menu button span { flex: 1; min-width: 0; }
  .menu :global(.btn) { justify-content: flex-start; }
  header { align-items: flex-end; justify-content: space-between; gap: 24px; margin: 16px 0 26px; }
  header :global(h1) { font-size: 34px; line-height: 42px; letter-spacing: -.03em; font-weight: 600; color: var(--text-strong); }
  p, small { color: var(--text-muted); }
  header p { margin-top: 4px; }
  .progress { flex: none; width: 184px; padding-bottom: 6px; font-size: 14px; }
  b { font-weight: 600; color: var(--text-strong); }
  .bars { display: flex; gap: 4px; margin-top: 12px; }
  i { flex: 1; height: 5px; background: var(--line-strong); border-radius: 3px; }
  .settled { background: var(--subject); }
  .learning { background: var(--subject-half); }
  .review { background: var(--warning); }
  .map header { flex-direction: column; align-items: start; gap: 0; margin: 18px 0 0; }
  .map header :global(h1) { font-size: 24px; line-height: 30px; }
  .map .progress { width: auto; }
  .weekly { margin-top: 24px; }
  .detail { overflow-wrap: anywhere; }
  .detail p { margin-bottom: 12px; }
  .actions { flex-wrap: wrap; }
  .link { width: 100%; justify-content: space-between; margin-block: 4px; background: var(--surface-raised); }
  h3 { margin: 28px 0 10px; font-size: 15px; }
  @media (hover: hover) {
    .menu button:hover, .link:hover { background: var(--hover); }
  }
  @media (max-width: 760px) {
    header, .map header { flex-direction: column; align-items: stretch; gap: 12px; margin: 14px 0 18px; }
    header :global(h1) { font-size: 27px; line-height: 34px; }
    .progress { width: 100%; }
    .top :global(.segmented) { flex: none; }
    .top :global(.segmented button) { padding-inline: 9px; }
    .title { gap: 2px; }
    .top :global(.segmented button) { min-width: 44px; min-height: 44px; }
  }
  @media (max-width: 420px) {
    .top :global(.segmented .icon) { display: none; }
  }
</style>
