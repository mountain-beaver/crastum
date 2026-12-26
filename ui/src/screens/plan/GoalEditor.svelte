<script lang="ts">
  import { onDestroy, tick } from 'svelte'
  import { SUBJECTS, type Goal, type GoalDraft, type PlacesPort, type Subject } from '../../lib/bridge/places'
  import { newRequestId } from '../../lib/bridge/tutor'
  import { places } from '../../lib/data/places.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { locale, t } from '../../lib/i18n'
  import { Button, IconButton, Sheet } from '../../lib/ui'
  import { movable, removeStep } from './goals'
  import NativeSelect from '../../lib/ui/NativeSelect.svelte'

  let { port, onsave, onclose }: { port: PlacesPort; onsave: (goal: Goal) => void; onclose: () => void } = $props()
  let open = $state(true)
  let name = $state('')
  let subject = $state<Subject | null>(null)
  let folder = $state<string | null>(null)
  let draft = $state<GoalDraft | null>(null)
  let request = $state('')
  let saving = $state(false)
  let error = $state(false)
  const stepFields: HTMLInputElement[] = []
  const selected = $derived(places.folders.find(f => f.id === folder))
  const model = $derived(tutor.host === 'native' && tutor.statusOf() === 'ready')
  const valid = $derived(name.trim() && draft?.steps.length && draft.steps.every(s =>
    s.title.trim() && Number.isInteger(s.minutes) && s.minutes >= 5 && s.minutes <= 240))

  function cancel() {
    const request_id = request
    request = ''
    if (request_id) void port.goalDraftCancel({ request_id }).catch(() => {})
  }
  onDestroy(cancel)
  $effect(() => { if (!open) cancel() })

  async function generate() {
    if (!name.trim() || request) return
    const request_id = newRequestId('g')
    request = request_id
    error = false
    try {
      const reply = await port.goalDraft({
        request_id, goal: name.trim(), subject: selected?.subject ?? subject, folder_id: folder, ui_locale: locale.current,
      })
      if (request !== request_id) return
      if (reply.status === 'ready') {
        draft = reply.draft
        name = draft.name
        subject = selected?.subject ?? subject ?? draft.subject
        await tick()
        stepFields[0]?.focus()
      } else error = true
    } catch {
      if (request === request_id) error = true
    } finally {
      if (request === request_id) request = ''
    }
  }

  async function add() {
    error = false
    draft ??= { name, subject: subject ?? 'other', about: '', steps: [] }
    draft.steps.push({ id: newRequestId('s'), title: '', minutes: 20, about: '', requires: [] })
    await tick()
    stepFields[draft.steps.length - 1]?.focus()
  }

  function move(i: number, delta: number) {
    if (!draft || !movable(draft.steps, i, delta)) return
    const steps = draft.steps
    steps.splice(i + delta, 0, ...steps.splice(i, 1))
  }

  async function save() {
    if (!draft || !valid || saving) return
    saving = true
    error = false
    try {
      const clean = $state.snapshot(draft)
      clean.name = name.trim()
      clean.subject = selected?.subject ?? subject ?? clean.subject
      clean.steps.forEach(s => { s.title = s.title.trim(); s.about = s.about.trim() })
      const saved = await port.goalSave({ draft: clean, folder_id: folder })
      onsave(saved)
      open = false
    } catch {
      error = true
    } finally {
      saving = false
    }
  }
</script>

<Sheet bind:open title={t('plan.goal.new')} {onclose} testid="goal-editor">
  <form onsubmit={e => { e.preventDefault(); if (draft) void save(); else if (model) void generate(); else if (name.trim()) void add() }}>
    <button hidden type="submit" disabled={!!request || saving}>{t(draft ? 'plan.goal.save' : model ? 'plan.goal.draft' : 'plan.goal.manual')}</button>
    <fieldset disabled={!!request || saving}>
      <label>{t('plan.goal.empty')}<input data-initial-focus required maxlength="80" bind:value={name} /></label>
      <div class="pair">
        <label>{t('plan.goal.subject')}
          <NativeSelect disabled={!!selected || !!request || saving} value={selected?.subject ?? subject ?? ''} onchange={v => subject = (v || null) as Subject | null}
            options={[{ value: '', label: t(model ? 'plan.goal.auto' : 'shell.place.other') },
              ...SUBJECTS.filter(id => model || id !== 'other').map(id => ({ value: id, label: t(`shell.place.${id}`) }))]} />
        </label>
        <label>{t('plan.goal.folder')}
          <NativeSelect value={folder ?? ''} onchange={v => folder = v || null}
            options={[{ value: '', label: t('shell.place.loose') }, ...places.folders.map(f => ({ value: f.id, label: f.name }))]} />
        </label>
      </div>
      {#if draft}
        <label>{t('plan.goal.about')}<input maxlength="200" bind:value={draft.about} /></label>
        {#each draft.steps as s, i (s.id)}
          {@const n = i + 1}
          <div class="step">
            <div class="pair">
              <label>{t('plan.goal.step', { n })}<input required maxlength="60" bind:this={stepFields[i]} bind:value={s.title} /></label>
              <label>{t('plan.goal.time')}<input type="number" min="5" max="240" required bind:value={s.minutes} /></label>
            </div>
            <input aria-label={t('plan.goal.about')} placeholder={t('plan.goal.about')} maxlength="200" bind:value={s.about} />
            {#if i}
              <details>
                <summary>{t('plan.goal.before')} · {s.requires.length}</summary>
                {#each draft.steps.slice(0, i) as prev, j (prev.id)}
                  <label class="req"><input type="checkbox" value={prev.id} bind:group={s.requires} />{prev.title || t('plan.goal.step', { n: j + 1 })}</label>
                {/each}
              </details>
            {/if}
            <div class="actions">
              <IconButton type="button" icon="chevron-up" label={t('plan.goal.up', { n })} disabled={!movable(draft.steps, i, -1)} onclick={() => move(i, -1)} />
              <IconButton type="button" icon="chevron-down" label={t('plan.goal.down', { n })} disabled={!movable(draft.steps, i, 1)} onclick={() => move(i, 1)} />
              <IconButton type="button" icon="trash-2" label={t('plan.goal.remove', { n })} onclick={() => { if (draft) draft.steps = removeStep(draft.steps, i) }} />
            </div>
          </div>
        {/each}
        <Button type="button" icon="plus" disabled={draft.steps.length >= 12} onclick={add}>{t('plan.goal.add')}</Button>
      {:else if !model}
        <p>{t('plan.goal.offline')}</p>
      {/if}
    </fieldset>
    {#if request}<p role="status">{t('plan.goal.busy')}</p>{/if}
    {#if error}<p role="alert">{t(draft ? 'plan.goal.saveError' : 'plan.goal.error')}</p>{/if}
  </form>
  {#snippet footer()}
    {#if request}
      <Button onclick={cancel}>{t('action.cancel')}</Button>
    {:else if draft}
      <Button variant="primary" disabled={!valid || saving} onclick={save}>{t('plan.goal.save')}</Button>
    {:else}
      <Button disabled={!name.trim()} onclick={add}>{t('plan.goal.manual')}</Button>
      {#if model}<Button variant="primary" disabled={!name.trim()} onclick={generate}>{t(error ? 'action.retry' : 'plan.goal.draft')}</Button>{/if}
    {/if}
  {/snippet}
</Sheet>

<style>
  fieldset, label, .step { display: grid; gap: 8px; min-width: 0; padding: 0; margin: 0; border: 0; }
  fieldset { gap: 18px; }
  label, p, summary { color: var(--text-muted); font-size: var(--text-small); overflow-wrap: anywhere; }
  .pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
  .step { background: var(--surface-sunken); padding: 12px; border-radius: var(--radius-lg); }
  .step .pair { grid-template-columns: minmax(0, 1fr) 84px; }
  input, label :global(select) {
    width: 100%; min-width: 0; min-height: 44px; padding: 8px; border: var(--border) solid var(--line-strong);
    color: var(--text-strong); background: var(--surface-raised); border-radius: var(--radius-md); font: inherit;
  }
  .req, .actions { display: flex; align-items: center; }
  .actions { justify-content: flex-end; gap: 4px; }
  @media (max-width: 420px) { fieldset > .pair { grid-template-columns: minmax(0, 1fr); } }
  .req input { width: 18px; flex: none; }
  summary { cursor: pointer; padding-block: 10px; }
  p { margin-top: 12px; }
</style>
