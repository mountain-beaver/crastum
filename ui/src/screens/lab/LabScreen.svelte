<script lang="ts">
  import { tick, untrack } from 'svelte'
  import Gallery from './Gallery.svelte'
  import { localizedTopic } from './topic-text'
  import { content } from '../../lib/bridge/content'
  import { t } from '../../lib/i18n'
  import { AREA_TABS } from '../../lib/router/routes'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Page } from '../../lib/ui'
  import ModelStrip from './ModelStrip.svelte'
  import SolidsPanel from './SolidsPanel.svelte'
  import type { ModelId } from './strip'
  import TopicPanel from './TopicPanel.svelte'

  const uid = $props.id()
  const model = $derived((router.tab ?? AREA_TABS.lab[0]) as ModelId)
  // The router currently maps a first sidebar visit to the first model. Keep explicit
  // model links and remembered tabs available while offering the catalogue on entry.
  let gallery = $state(untrack(() => router.tab === 'gallery' || (router.focusToken > 0 && router.tab === AREA_TABS.lab[0])))

  async function show(id?: ModelId) {
    if (id) router.setTab(id)
    gallery = !id
    await tick()
    const main = document.getElementById('main')
    if (main) main.scrollTop = 0
    main?.querySelector<HTMLElement>(id ? '[role="tab"][aria-selected="true"]' : `[data-preview="${model}"]`)?.focus()
  }
</script>

{#if gallery}
  <div class="catalogue">
    <Page title={t('lab.title')} subtitle={t('lab.intro')}>
      <Gallery onopen={show} />
    </Page>
  </div>
{:else}
  <div class="lab">
    <Page title={t('lab.title')}>
      {#snippet actions()}
        <Button variant="ghost" size="sm" icon="chevron-left" onclick={() => void show()}>{t('lab.gallery')}</Button>
      {/snippet}
      <ModelStrip selected={model} panel="{uid}-panel" onselect={(id) => router.setTab(id)} />
      <div role="tabpanel" id="{uid}-panel" aria-labelledby="lab-tab-{model}">
        {#key model}
          {@const topic = content.topics().find((x) => x.id === model)}
          <div class="settle">
            {#if topic}
              <TopicPanel topic={localizedTopic(topic)} />
            {:else}
              <SolidsPanel />
            {/if}
          </div>
        {/key}
      </div>
    </Page>
  </div>
{/if}

<style>
  .catalogue { --page-max: 1080px; }
  @media (min-width: 800px) {
    .catalogue :global(.titles) { display: flex; align-items: baseline; gap: var(--space-3); }
  }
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
