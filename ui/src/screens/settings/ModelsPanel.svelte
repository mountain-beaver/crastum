<script lang="ts">
  // AI & Tutor (docs/mvp-v2/DESIGN_SYSTEM.md 4.3): who answers now, what was found on this
  // computer, the connected providers, adding one, and the advanced part. The web demo has the local tutor only and says
  // so in one line.
  import { onMount } from 'svelte'
  import type { ProviderView } from '../../lib/bridge/tutor'
  import { data } from '../../lib/data/app.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { t } from '../../lib/i18n'
  import { Button, toast } from '../../lib/ui'
  import Group from './Group.svelte'
  import AddSection from './models/AddSection.svelte'
  import AdvancedSection from './models/AdvancedSection.svelte'
  import AnswersNow from './models/AnswersNow.svelte'
  import ConnectedSection from './models/ConnectedSection.svelte'
  import { ConnectedActions } from './models/connected.svelte'
  import DetectedSection from './models/DetectedSection.svelte'
  import KeyringCard from './models/KeyringCard.svelte'
  import type { Preset } from './models/presets'
  import ProviderForm from './models/ProviderForm.svelte'
  import { draftFromPreset, draftOfProvider, type DraftHost, type ProviderDraft } from './models/provider-save.svelte'
  import SkillsRow from './models/SkillsRow.svelte'
  import './models/models.css'

  const web = $derived(data.host === 'web')
  const config = $derived(tutor.config)

  /** The settings were asked for; still none then means that reading them failed. */
  let read = $state(false)

  async function load() {
    read = false
    await tutor.start()
    await tutor.refreshConfig()
    read = true
  }

  onMount(() => void load())

  const host: DraftHost = {
    port: () => tutor.port,
    refresh: () => tutor.refreshConfig(),
    tested: (id, code) => tutor.noteTest(id, code),
    unseen: (f) => toast.show(t('settings.add.testFailed', { reason: reasonLine(f.code) }), { tone: 'alert' }),
  }
  const actions = new ConnectedActions({ ...host, setActive: (id) => tutor.setActive(id) })

  let sheet: { draft: ProviderDraft; title: string } | null = $state.raw(null)

  function add(preset: Preset) {
    const name = t(`settings.add.${preset.id}`)
    // Custom entries start unnamed; a known service starts with its own name.
    const label = preset.id === 'compatible' || preset.id === 'cli' ? '' : name
    sheet = { draft: draftFromPreset(host, preset, config?.kinds ?? [], label), title: name }
  }

  function edit(p: ProviderView) {
    actions.forget(p.id)
    sheet = { draft: draftOfProvider(host, p), title: p.label }
  }
</script>

<div class="models">
  {#if web}
    <p class="intro" data-testid="models-web-note" data-setting="answers">{t('settings.models.webNote')}</p>
    <Group title={t('settings.models.skills')}>
      <SkillsRow />
    </Group>
  {:else}
    {#if read && !config}
      <div class="m-section m-actions">
        <p class="m-bad" role="alert">{reasonLine('internal')}</p>
        <Button size="sm" onclick={() => void load()}>{t('action.retry')}</Button>
      </div>
    {/if}
    <AnswersNow {actions} />
    <DetectedSection />
    <ConnectedSection {actions} onedit={edit} />
    <KeyringCard />
    <AddSection disabled={!config} onadd={add} />
    <AdvancedSection />
    {#if sheet}
      {#key sheet}
        <ProviderForm draft={sheet.draft} title={sheet.title} />
      {/key}
    {/if}
  {/if}
</div>

<style>
  .intro {
    margin-bottom: var(--space-6);
    color: var(--text);
    font-size: var(--text-small);
  }
</style>
