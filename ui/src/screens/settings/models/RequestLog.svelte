<script lang="ts">
  import './models.css'
  import { onMount } from 'svelte'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { kindName, meterAllTimeLine, meterTotalLine, reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import { Button, Empty } from '../../../lib/ui'
  import { costKind, costText, Meter, tokensText } from './meter.svelte'

  const meter = new Meter()
  const read = () => meter.read(tutor.port)
  onMount(() => void tutor.start().then(read))
</script>

<section>
  <h2 class="group-title">{t('settings.meter.title')}</h2>
  <div class="group-box" data-setting="meter">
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
        <h3 class="sub">{t('settings.meter.recent')}</h3>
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
      <p class="prices" role="status">{t('settings.home.loading')}</p>
    {/if}
  </div>
</section>

<style>
  section { margin: 20px 0; }
  :global(.advanced) section { margin: 12px 16px 0; }
  :global(.advanced) .group-box { border: 0; }
  .sub {
    padding: var(--space-3) var(--space-4);
    font-size: var(--text-small);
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
