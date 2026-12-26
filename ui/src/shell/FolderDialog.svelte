<script lang="ts">
  // A new folder, or the change of one: name, subject and the day of the test.
  import { SUBJECTS, type Folder, type Subject } from '../lib/bridge/places'
  import { places } from '../lib/data/places.svelte'
  import { t } from '../lib/i18n'
  import { Button, Dialog, Icon } from '../lib/ui'
  import Field from '../lib/ui/Field.svelte'
  import { PLACE_ICON } from './place-icons'

  let { open = $bindable(), folder = null, subject: start, onclose, oncreate }: {
    open: boolean
    /** The folder to change; none makes a new one. */
    folder?: Folder | null
    /** The subject a new folder starts on. */
    subject?: Subject
    onclose?: () => void
    oncreate?: (subject: Subject, id: string) => void
  } = $props()

  let name = $state('')
  let subject = $state<Subject>('mathematics')
  let date = $state('')
  let busy = $state(false)

  // Each opening starts from the folder as it is now.
  $effect.pre(() => {
    if (!open) return
    name = folder?.name ?? ''
    subject = folder?.subject ?? start ?? 'mathematics'
    date = folder?.test_date ?? ''
  })

  async function save() {
    if (busy || !name.trim()) return
    busy = true
    const saved = await places.save({ ...(folder ? { id: folder.id } : {}), name: name.trim(), subject, test_date: date || null })
    busy = false
    if (!saved) return
    // The layer returns the focus and only then calls `onclose`: the owner may unmount us there.
    open = false
    if (!folder) oncreate?.(saved.subject, saved.id)
  }
</script>

<Dialog bind:open title={t(folder ? 'shell.place.edit' : 'shell.place.new')} onclose={() => onclose?.()}>
  <form onsubmit={(e) => { e.preventDefault(); void save() }}>
    <Field label={t('shell.place.name')} bind:value={name} maxlength={60} required data-initial-focus data-testid="folder-name" />
    <fieldset>
      <legend>{t('shell.route.subject')}</legend>
      {#each SUBJECTS as key}
        <label data-place={key}>
          <input type="radio" name="subject" value={key} bind:group={subject} />
          <span><Icon name={PLACE_ICON[key]} /><span class="name">{t(`shell.place.${key}`)}</span>{#if subject === key}<Icon name="check" class="chosen" />{/if}</span>
        </label>
      {/each}
    </fieldset>
    <Field label={t('shell.place.date')} type="date" bind:value={date} data-testid="folder-date" />
  </form>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t('action.cancel')}</Button>
    <Button variant="primary" disabled={!name.trim() || busy} data-testid="folder-save" onclick={save}>{t(folder ? 'shell.place.save' : 'shell.place.create')}</Button>
  {/snippet}
</Dialog>

<style>
  form { display: grid; gap: var(--space-4); }
  /* An even grid: the icons of a column stand under each other in every language. */
  fieldset { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; border: 0; padding: 0; min-width: 0; margin: 0; }
  legend { color: var(--text-muted); padding: 0 0 6px; }
  label { position: relative; cursor: pointer; }
  input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; cursor: pointer; }
  input + span {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 100%;
    min-height: max(var(--hit), 38px);
    padding: 4px 10px;
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    line-height: 1.25;
    transition: background-color var(--dur-fast) var(--ease-out), color var(--dur-fast) var(--ease-out);
  }
  input + span > :global(.icon) { flex: none; width: 17px; height: 17px; color: var(--subject); }
  input + span > :global(.chosen) { width: 14px; height: 14px; }
  .name { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  input:checked + span { background: var(--subject-soft); color: var(--text-strong); font-weight: var(--weight-medium); }
  input:focus-visible + span { outline: var(--focus-width) solid var(--focus-ring); outline-offset: var(--focus-offset); }
  /* Two columns would break the words of a narrow phone: each subject takes the width it needs. */
  @media (max-width: 480px) { fieldset { display: flex; flex-wrap: wrap; } }
  @media (hover: hover) { label:hover input:not(:checked) + span { background: var(--hover); color: var(--text-strong); } }
</style>
