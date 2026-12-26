<script lang="ts">
  // Folded away: a separate model per job, the early start of Claude Code, skills.
  import { reasonOf, type SlotName } from '../../../lib/bridge/tutor'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import { Icon, NativeSelect, Switch, toast } from '../../../lib/ui'
  import SettingRow from '../SettingRow.svelte'
  import RequestLog from './RequestLog.svelte'
  import SkillsRow from './SkillsRow.svelte'

  let expanded = $state(false)
  const config = $derived(tutor.config)

  const SLOTS: { id: SlotName; name: string; fact: string }[] = $derived([
    { id: 'strong', name: t('settings.slots.strong'), fact: t('settings.slots.strongFact') },
    { id: 'cheap', name: t('settings.slots.cheap'), fact: t('settings.slots.cheapFact') },
    { id: 'vision', name: t('settings.slots.vision'), fact: t('settings.slots.visionFact') },
  ])

  async function setSlot(slot: SlotName, select: HTMLSelectElement) {
    const port = tutor.port
    if (!port || !config) return
    try {
      const slots = await port.slotsSet({ [slot]: select.value || null })
      tutor.config = { ...config, slots, active: slots.cheap }
    } catch (err) {
      toast.show(reasonLine(reasonOf(err)), { tone: 'alert' })
      select.value = config.slots[slot] ?? ''
      await tutor.refreshConfig()
    }
  }

  /** The switch flips itself on a click; it shows the stored state again once that is known. */
  let early = $state(false)
  $effect(() => {
    early = config?.claude_ready ?? false
  })

  async function setEarly(enabled: boolean) {
    const port = tutor.port
    if (!port || !config) return
    try {
      const claude_ready = await port.claudeReadySet({ enabled })
      tutor.config = { ...config, claude_ready }
    } catch (err) {
      toast.show(reasonLine(reasonOf(err)), { tone: 'alert' })
      early = config.claude_ready ?? false
    }
  }
</script>

<details class="m-section advanced" data-testid="models-advanced" bind:open={expanded}>
  <summary>
    <span class="head">
      <span class="m-title">{t('settings.advancedModels.title')}</span>
      <span class="m-fact">{t('settings.advancedModels.line')}</span>
    </span>
    <span class="chevron" aria-hidden="true"><Icon name="chevron-down" /></span>
  </summary>
  <div class="reveal">
    <div class="inner">
      <h3 class="sub" data-setting="slots">{t('settings.slots.title')}</h3>
      {#each SLOTS as s (s.id)}
        <SettingRow title={s.name} fact={s.fact}>
          {#snippet control()}
            <NativeSelect
              class="m-input slot"
              label={t('settings.slots.label', { slot: s.name })}
              testid="slot-{s.id}"
              value={config?.slots[s.id] ?? ''}
              disabled={!config}
              onchange={(_, select) => void setSlot(s.id, select)}
              options={[{ value: '', label: t('settings.slots.localOnly') }, ...(config?.providers ?? []).map((p) => ({ value: p.id, label: p.label }))]}
            />
          {/snippet}
        </SettingRow>
      {/each}

      <SettingRow id="claude-ready" title={t('settings.claudeReady.toggle')} fact={t('settings.claudeReady.fact')}>
        {#snippet control()}
          <Switch
            bind:checked={early}
            label={t('settings.claudeReady.toggle')}
            hideLabel
            disabled={!config}
            testid="claude-ready-toggle"
            onchange={(on) => void setEarly(on)}
          />
        {/snippet}
      </SettingRow>

      <h3 class="sub">{t('settings.models.skills')}</h3>
      <SkillsRow />
      {#if expanded}<RequestLog />{/if}
    </div>
  </div>
</details>

<style>
  summary {
    border-radius: var(--radius-md);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: 14px var(--space-4);
    list-style: none;
    cursor: pointer;
  }

  summary::-webkit-details-marker {
    display: none;
  }

  .head {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .chevron {
    flex: none;
    color: var(--text-muted);
    transition: transform var(--dur-panel) var(--ease-spring);
  }

  [open] .chevron {
    transform: rotate(180deg);
  }

  .reveal {
    display: grid;
    grid-template-rows: 1fr;
  }

  [open] .reveal {
    animation: reveal var(--dur-panel) var(--ease-spring);
  }

  @keyframes reveal {
    from {
      grid-template-rows: 0fr;
      opacity: 0;
    }
  }

  summary:focus-visible {
    outline-offset: -2px;
  }

  .inner {
    min-height: 0;
    overflow: hidden;
    padding: 0 0 var(--space-4);
  }

  .sub {
    padding: var(--space-4) 0 var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .inner :global(.group-box) {
    border: 0;
    background: transparent;
  }

  .inner :global(.group-box > * + *) {
    border-top: 0;
  }

  .inner :global(.slot) {
    width: auto;
    max-width: 220px;
  }
</style>
