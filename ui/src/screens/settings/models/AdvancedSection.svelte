<script lang="ts">
  // Folded away: a separate model per job, the skills and the cost meter.
  import { onMount } from 'svelte'
  import { reasonOf, type SlotName } from '../../../lib/bridge/tutor'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { kindName, meterAllTimeLine, meterTotalLine, reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import { Button, Empty, Icon, toast } from '../../../lib/ui'
  import SettingRow from '../SettingRow.svelte'
  import { costKind, costText, Meter, tokensText } from './meter.svelte'
  import SkillsRow from './SkillsRow.svelte'

  const config = $derived(tutor.config)
  const meter = new Meter()
  const read = () => meter.read(tutor.port)

  const SLOTS: { id: SlotName; name: string; fact: string }[] = $derived([
    { id: 'strong', name: t('settings.slots.strong'), fact: t('settings.slots.strongFact') },
    { id: 'cheap', name: t('settings.slots.cheap'), fact: t('settings.slots.cheapFact') },
    { id: 'vision', name: t('settings.slots.vision'), fact: t('settings.slots.visionFact') },
  ])

  onMount(() => {
    void tutor.start().then(read)
  })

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
</script>

<details class="m-section group-box advanced" data-testid="models-advanced" ontoggle={(e) => e.currentTarget.open && void read()}>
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
            <select
              class="m-input slot"
              aria-label={t('settings.slots.label', { slot: s.name })}
              data-testid="slot-{s.id}"
              value={config?.slots[s.id] ?? ''}
              disabled={!config}
              onchange={(e) => void setSlot(s.id, e.currentTarget)}
            >
              <option value="">{t('settings.slots.localOnly')}</option>
              {#each config?.providers ?? [] as p (p.id)}<option value={p.id}>{p.label}</option>{/each}
            </select>
          {/snippet}
        </SettingRow>
      {/each}

      <h3 class="sub">{t('settings.models.skills')}</h3>
      <SkillsRow />

      <h3 class="sub" data-setting="meter">{t('settings.meter.title')}</h3>
      {#if meter.failed}
        <div class="m-actions failed">
          <p class="m-bad" role="alert">{reasonLine(meter.failed)}</p>
          <Button size="sm" onclick={() => void read()}>{t('action.retry')}</Button>
        </div>
      {/if}
      {#if meter.view}
        <div class="total" data-testid="meter-session-total">
          <p class="m-name">{t('settings.meter.session')}</p>
          <p class="sum">{meterTotalLine(meter.view.session)}</p>
          {#if meter.view.session.unknown_cost_requests > 0}
            <p class="m-fact" data-testid="meter-unknown">{t('settings.meter.unknown', { n: meter.view.session.unknown_cost_requests })}</p>
          {/if}
          <p class="m-fact">{meterAllTimeLine(meter.view.all_time)}</p>
        </div>
        {#if meter.view.recent.length}
          <h4 class="sub">{t('settings.meter.recent')}</h4>
          <ul>
            {#each meter.view.recent as r (r.request_id)}
              <li class="request" data-testid="meter-row" data-cost={costKind(r)}>
                <span class="what">{t('settings.meter.rowTitle', { skill: r.skill, provider: r.model ? `${kindName(r.provider)} ${r.model}` : kindName(r.provider) })}</span>
                <span class="m-fact">{tokensText(r)} · {costText(r)}</span>
                {#if (r.code ?? r.outcome) !== 'valid'}<span class="m-fact">{reasonLine(r.code ?? r.outcome)}</span>{/if}
              </li>
            {/each}
          </ul>
        {:else}
          <Empty title={t('settings.meter.none')} line={t('settings.meter.noneLine')} />
        {/if}
        <p class="m-fact prices">{t('settings.meter.prices', { date: meter.view.price_table_date })}</p>
      {:else if !meter.failed}
        <Empty title={t('settings.meter.none')} line={t('settings.meter.noneLine')} />
      {/if}
    </div>
  </div>
</details>

<style>

  summary {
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
    border-top: var(--border) solid var(--line);
  }

  .sub {
    padding: var(--space-4) var(--space-4) var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .slot {
    width: auto;
    max-width: 220px;
  }

  .failed,
  .total,
  .prices {
    padding: var(--space-2) var(--space-4);
  }

  .sum {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }

  .request {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--space-2) var(--space-4);
    border-top: var(--border) solid var(--line);
  }

  .what {
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }
</style>
