<script lang="ts">
  // Models: a strip of eight (the seven topic models and the 3D solids) and the chosen one on a
  // recessed stage under it.
  import { content } from '../../lib/bridge/content'
  import { t } from '../../lib/i18n'
  import { AREA_TABS } from '../../lib/router/routes'
  import { router } from '../../lib/router/router.svelte'
  import { Page } from '../../lib/ui'
  import ModelStrip from './ModelStrip.svelte'
  import SolidsPanel from './SolidsPanel.svelte'
  import type { ModelId } from './strip'
  import TopicPanel from './TopicPanel.svelte'

  const uid = $props.id()
  const model = $derived((router.tab ?? AREA_TABS.lab[0]) as ModelId)
</script>

<div class="lab">
  <Page title={t('lab.title')}>
    <ModelStrip selected={model} panel="{uid}-panel" onselect={(id) => router.setTab(id)} />
    <div role="tabpanel" id="{uid}-panel" aria-labelledby="lab-tab-{model}">
      {#key model}
        {@const topic = content.topics().find((x) => x.id === model)}
        <div class="settle">
          {#if topic}
            <TopicPanel {topic} />
          {:else}
            <SolidsPanel />
          {/if}
        </div>
      {/key}
    </div>
  </Page>
</div>

<style>
  /* The stage is the point of this screen: the column is wider than on other pages. */
  .lab {
    --page-max: 1120px;
  }

  .lab :global(.page > .head) {
    margin-bottom: var(--space-4);
  }

  /* No fill after the end: a kept transform would trap the wheel's full-screen view. */
  .settle {
    animation: settle var(--dur-base) var(--ease-out) backwards;
  }

  @keyframes settle {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .settle {
      animation: appear var(--fade-base) var(--ease-out) backwards;
    }
  }

  @media (max-width: 649px) {
    .lab :global(.page) {
      padding-top: var(--space-4);
    }

    .lab :global(.page > .head) {
      margin-bottom: var(--space-3);
    }
  }

  @media (max-height: 480px) {
    .lab :global(.page) {
      padding-top: var(--space-2);
    }

    .lab :global(.page > .head) {
      margin-bottom: var(--space-2);
    }
  }
</style>
