<script lang="ts">
  // Maps outside the built-in topics: the lab and generated lessons. They open in the same sheet.
  import { t } from '../../lib/i18n'
  import { Button } from '../../lib/ui'
  import { mapStore } from './map.svelte'
  import { topicSheet } from './sheet.svelte'

  const uid = $props.id()
  const others = $derived(mapStore.choices.filter((c) => c.topic === null))
</script>

{#if others.length}
  <div class="others">
    <span id="{uid}-title">{t('plan.map.others')}</span>
    <ul aria-labelledby="{uid}-title">
      {#each others as c (c.pack_id)}
        <li><Button size="sm" variant="quiet" data-pack={c.pack_id} data-testid="other-map" onclick={() => topicSheet.open(c.pack_id)}>{c.label}</Button></li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .others {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  ul {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    min-width: 0;
    margin: 0;
    padding: 0;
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
