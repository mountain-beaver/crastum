<script lang="ts">
  // Today as a thin line under the app header: one segment per item, coloured by outcome (the
  // counter's popover says the same in words). Too many to tell apart: one continuous line.
  import { t } from '../../lib/i18n'
  import { continuous, type Day } from './day'

  let { day }: { day: Day } = $props()
  let width = $state(0)
  const whole = $derived(continuous(day.total, width))
</script>

<div
  class="line"
  role="progressbar"
  aria-label={t('practice.day.progressLabel')}
  aria-valuemin="0"
  aria-valuemax={day.total}
  aria-valuenow={day.done}
  aria-valuetext={t('practice.day.progress', { done: day.done, total: day.total })}
  data-testid="day-progress"
  data-mode={whole ? 'line' : 'segments'}
  bind:clientWidth={width}
>
  {#if whole}
    <span class="track"><span class="fill" style:transform="scaleX({day.done / day.total})"></span></span>
  {:else}
    {#each day.segments as s, i (i)}
      <span class="seg {s}" data-state={s}></span>
    {/each}
  {/if}
</div>

<style>
  .line {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    flex: none;
    gap: 2px;
    height: 3px;
    background: var(--bg);
  }

  .seg,
  .track {
    flex: 1;
    min-width: 0;
    background: var(--progress-track);
  }

  .seg {
    transition: background-color var(--dur-panel) var(--ease-out);
  }

  .first,
  .picked,
  .transfer {
    background: var(--success);
  }

  .again {
    background: var(--warning);
  }

  .counted {
    background: var(--control-border);
  }

  .current {
    background: var(--accent);
  }

  .track {
    overflow: hidden;
  }

  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
    transform-origin: left center;
    transition: transform var(--dur-panel) var(--ease-spring);
  }
</style>
