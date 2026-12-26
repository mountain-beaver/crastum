<script lang="ts">
  // What is left of a subscription: one line per window, with the time it starts anew.
  import type { SubscriptionLimit } from '../../../lib/bridge/tutor'
  import { data } from '../../../lib/data/app.svelte'
  import { limitText } from '../../../lib/data/subscriptions.svelte'
  import { t } from '../../../lib/i18n'

  interface Props {
    limits: readonly SubscriptionLimit[]
    /** In the picker: no times beside what is left. */
    short?: boolean
  }
  let { limits, short = false }: Props = $props()
</script>

{#if limits.length}
  <ul class="limits" class:short aria-label={t('tutor.limit.label')} data-testid="limits">
    {#each limits as limit (limit.minutes)}
      {@const text = limitText(limit, data.now)}
      <li data-minutes={limit.minutes}>
        <span class="window">{text.window}</span>
        <span class="bar" class:low={text.left <= 10} aria-hidden="true"><span style:transform="scaleX({text.left / 100})"></span></span>
        <span class="state" class:out={text.out}>{text.state}{#if text.resets && !short}<span class="resets">{` · ${text.resets}`}</span>{/if}</span>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .limits {
    display: grid;
    grid-template-columns: max-content minmax(56px, 120px) minmax(0, 1fr);
    gap: var(--space-1) var(--space-3);
    margin: 0;
    padding: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    list-style: none;
  }

  .limits.short {
    grid-template-columns: max-content 48px minmax(0, 1fr);
    gap: 2px var(--space-2);
    font-size: var(--text-micro, 12px);
  }

  li {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
    align-items: center;
  }

  .bar {
    height: 4px;
    overflow: hidden;
    border-radius: 2px;
    background: var(--track, var(--line));
  }

  .bar span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--text-muted);
    transform-origin: left;
    transition: transform var(--dur-base) var(--ease-out);
  }

  .bar.low span {
    background: var(--warning);
  }

  .state {
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }

  .state.out {
    color: var(--warning);
  }

  .resets {
    color: var(--text-muted);
  }
</style>
