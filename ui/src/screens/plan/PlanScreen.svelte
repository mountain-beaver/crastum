<script lang="ts">
  // Plan & Map: the goal and the next step on top, then the map of topics, the route by weeks or
  // the confidence view. A topic opens in a sheet. Editing the plan, its preview and the
  // placement preview are one more sheet (D-53).
  import { onDestroy, onMount, untrack } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import { data } from '../../lib/data/app.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import GoalPage from './GoalPage.svelte'
  import { Button, IconButton, PageHeading, Segmented } from '../../lib/ui'
  import CalibrationSection from './CalibrationSection.svelte'
  import EvidenceHelp from './EvidenceHelp.svelte'
  import { mapStore } from './map.svelte'
  import MapView from './MapView.svelte'
  import { topicMaps } from './overview.svelte'
  import { planStore, undoPlan } from './plan.svelte'
  import PlanSheet from './PlanSheet.svelte'
  import RouteView from './RouteView.svelte'
  import { topicSheet } from './sheet.svelte'
  import TopicSheet from './TopicSheet.svelte'
  import TopStrip from './TopStrip.svelte'

  const narrow = new MediaQuery('max-width: 649px')
  const view = $derived(router.tab === 'route' || router.tab === 'confidence' ? router.tab : 'map')
  // On a phone the map takes the whole height.
  const bare = $derived(narrow.current && view === 'map')
  const views = $derived([
    { value: 'map', label: t('plan.view.map') },
    { value: 'route', label: t('plan.view.route') },
    { value: 'confidence', label: t('plan.view.confidence') },
  ])
  const fresh = $derived(
    Object.keys(topicMaps.maps).length > 0 && Object.values(topicMaps.maps).every((m) => m.nodes.every((n) => n.evidence === 0)),
  )

  onMount(() => {
    void tutor
      .refreshGenerated()
      .then(() => mapStore.load())
      .then(() => (topicSheet.listed = true))
  })
  onDestroy(() => topicSheet.close())

  // Again when the learner's data changes (a restore, a sync).
  $effect(() => {
    void data.details
    void data.packs
    untrack(() => void topicMaps.load())
  })

  let advanced = $state(false)
  $effect(() => {
    if (planStore.sheet === 'placement' || view === 'confidence') advanced = true
  })
  let headHeight = $state(0)
</script>

{#if !advanced}
  <GoalPage weekly={() => advanced = true} />
{:else}
<div class="plan" class:fill={view === 'map'} style:--plan-head="{headHeight}px" data-flip>
  <div class="head" bind:offsetHeight={headHeight}>
    <PageHeading text={t('plan.title')} class="plan-title" />
    <div class="tools">
      <Button variant="ghost" icon="arrow-left" onclick={() => { advanced = false; router.setTab('route') }}>{t('plan.goal.back')}</Button>
      {#if planStore.previous}
        <IconButton icon="rotate-ccw" label={t('plan.undo')} onclick={undoPlan} />
      {/if}
      <Segmented label={t('plan.views')} value={view} options={views} onchange={(v) => router.setTab(v)} />
      <EvidenceHelp />
    </div>
  </div>

  {#if !bare}<TopStrip />{/if}
  {#if fresh && view !== 'confidence'}<p class="fresh" data-testid="plan-fresh">{t('plan.newLearner')}</p>{/if}

  <div class="view" data-testid="plan-view" data-view={view}>
    {#if view === 'map'}
      <MapView />
    {:else if view === 'route'}
      <RouteView />
    {:else}
      <CalibrationSection />
    {/if}
  </div>
</div>

{/if}
<TopicSheet />
<PlanSheet />

<style>
  .plan {
    display: flex;
    flex-direction: column;
    width: min(1120px, 100% - 2 * var(--page-gutter));
    margin: 0 auto;
    padding-bottom: var(--space-12);
  }

  .fill {
    height: 100%;
    min-height: 560px;
    padding-bottom: var(--space-4);
  }

  /* Whatever is focused or scrolled to lands below the sticky head, not under it. */
  .plan :global(:is(a, button, input, summary, [tabindex])) {
    scroll-margin-top: var(--plan-head, 0);
  }

  /* The view switch stays in reach while the route scrolls. */
  .head {
    position: sticky;
    top: 0;
    z-index: 2;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
    padding: var(--space-4) 0 var(--space-3);
    background: var(--bg);
  }

  .head :global(.plan-title) {
    font-size: var(--text-h2);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-h2);
  }

  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .tools :global(.segmented) {
    flex-wrap: wrap;
    max-width: 100%;
  }

  .fresh {
    margin-bottom: var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .view {
    min-width: 0;
  }

  .view[data-view='map'] {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  /* The route and the confidence view are read, not explored: one narrower column with the
     strip above them. The switch stays where it is on every view. */
  .plan:not(.fill) > :global(:not(.head)) {
    width: 100%;
    max-width: 800px;
    margin-inline: auto;
  }

  @media (max-width: 649px) {
    /* The shell header already names the screen; the heading stays for screen readers. */
    .head :global(.plan-title) {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }

    .head {
      justify-content: flex-start;
      padding: var(--space-2) 0;
    }

    .fill {
      width: 100%;
      min-height: 320px;
      padding-bottom: 0;
    }

    .fill .head {
      padding-inline: var(--page-gutter);
    }

    .fill .fresh {
      margin: 0 var(--page-gutter) var(--space-2);
    }
  }

  @media (max-height: 480px) {
    .head {
      padding: var(--space-2) 0;
    }

    .fill {
      min-height: 420px;
    }
  }

  @media (max-height: 480px) and (max-width: 649px) {
    .fill {
      min-height: 280px;
    }
  }
</style>
