<script lang="ts">
  // Maps outside the built-in topics: ready lessons with how far each is, the lab and generated
  // lessons. They open in the same sheet. Folded: there are dozens of them, and the map is the page.
  import type { PlanId } from '../../lib/demo'
  import { isLesson } from '../../lib/lessons/registry'
  import { t } from '../../lib/i18n'
  import { Button, Icon } from '../../lib/ui'
  import { mapStore } from './map.svelte'
  import { evidenceOf, planStore } from './plan.svelte'
  import { statusText, topicStatus } from './view'
  import { topicSheet } from './sheet.svelte'

  const uid = $props.id()
  // The lessons of the goal are on the map and the route already; the topics a goal of lessons leaves out are here.
  const others = $derived(
    mapStore.choices.filter((c) =>
      c.lesson ? !planStore.order.includes(c.lesson) : c.topic === null || (planStore.order.some(isLesson) && !planStore.order.includes(c.topic as PlanId)),
    ),
  )
  // What the core's receipts say about a lesson; a lesson has no prerequisites.
  const stateOf = (id: string) => statusText(topicStatus(evidenceOf(id as PlanId), [], () => true))
</script>

{#if others.length}
  <details class="others" data-testid="other-maps">
    <summary id="{uid}-title">{t('plan.map.others')} · {others.length}<span class="chevron"><Icon name="chevron-down" /></span></summary>
    <ul aria-labelledby="{uid}-title">
      {#each others as c (c.pack_id)}
        <li><Button size="sm" variant="quiet" data-pack={c.pack_id} data-testid="other-map" onclick={() => topicSheet.open(c.pack_id)}>{c.lesson ? `${c.label} · ${stateOf(c.lesson)}` : c.label}</Button></li>
      {/each}
    </ul>
  </details>
{/if}

<style>
  .others {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  summary {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: var(--control-h-sm);
    border-radius: var(--radius-md);
    list-style: none;
    cursor: pointer;
  }

  summary::-webkit-details-marker {
    display: none;
  }

  @media (hover: hover) {
    summary:hover {
      color: var(--text-strong);
    }
  }

  .chevron {
    display: inline-flex;
    transition: transform var(--dur-panel) var(--ease-spring);
  }

  [open] .chevron {
    transform: rotate(180deg);
  }

  ul {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    min-width: 0;
    margin: 0;
    padding: var(--space-1);
    list-style: none;
  }

  li {
    min-width: 0;
    max-width: 100%;
  }

  li :global(.btn) {
    max-width: 100%;
    white-space: normal;
    text-align: left;
  }
</style>
