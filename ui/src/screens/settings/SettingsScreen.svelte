<script lang="ts">
  // Settings: one section inside the window (shell/SettingsWindow.svelte). A wide window lists the
  // sections in its rail (shell/SettingsRail.svelte); a narrow one has the list of sections as a page
  // of its own (tab `home`) and a way back to it.
  import { onMount, tick, untrack } from 'svelte'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Icon, PageHeading } from '../../lib/ui'
  import { layout } from '../../shell/layout.svelte'
  import AdvancedPanel from './AdvancedPanel.svelte'
  import DataPanel from './DataPanel.svelte'
  import { facts } from './facts.svelte'
  import { find } from './find.svelte'
  import HomeList from './HomeList.svelte'
  import InterfacePanel from './InterfacePanel.svelte'
  import ModelsPanel from './ModelsPanel.svelte'
  import { openSection, reveal } from './page'
  import './page.css'
  import PrivacyPanel from './PrivacyPanel.svelte'
  import { sectionOf } from './sections'

  const listMode = $derived(layout.compact)
  const home = $derived(listMode && router.settings === 'home')
  const section = $derived(sectionOf(router.settings))

  onMount(() => void facts.load())

  // A row chosen in the rail or in Ctrl+K, also when its section is already open.
  $effect(() => {
    const id = find.target
    if (!id) return
    untrack(() => {
      find.target = null
      void reveal(id)
    })
  })

  // Back on the list (the link or Escape): focus returns to the section it came from.
  let last = untrack(() => router.settings)
  $effect(() => {
    const tab = router.settings
    const from = last
    last = tab
    if (tab !== 'home' || !from || from === 'home') return
    void tick().then(() => document.querySelector<HTMLElement>(`#settings-main [data-testid="settings-home-${from}"]`)?.focus())
  })
</script>

<div class="settings" data-testid="settings-page">
  {#if home}
    <!-- The bar of the window shows the word. -->
    <PageHeading text={t('settings.title')} hidden />
    <HomeList />
  {:else}
    {#if listMode}
      <button class="up" type="button" data-testid="settings-up" onclick={() => void openSection('home')}>
        <Icon name="chevron-left" />{t('settings.tabs')}
      </button>
    {/if}
    <header class:sr-only={!listMode}>
      <PageHeading text={t(section.title)} class="settings-title" />
      <p class="sr-only">{t(section.subtitle)}</p>
    </header>
    {#key section.id}
      <div class="body" data-testid="settings-section" data-section={section.id}>
        {#if section.id === 'models'}
          <ModelsPanel />
        {:else if section.id === 'data'}
          <DataPanel />
        {:else if section.id === 'interface'}
          <InterfacePanel />
        {:else if section.id === 'privacy'}
          <PrivacyPanel />
        {:else}
          <AdvancedPanel />
        {/if}
      </div>
    {/key}
  {/if}
</div>

<style>
  .settings {
    width: min(var(--start-max), 100% - 2 * var(--page-gutter));
    margin: 0 auto;
    padding: var(--space-5) 0 64px;
  }

  header {
    margin-bottom: var(--space-6);
  }

  header :global(.settings-title) {
    font-size: 20px;
    font-weight: var(--weight-medium);
    letter-spacing: -0.02em;
    line-height: var(--leading-tight);
    overflow-wrap: anywhere;
  }

  .up {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: var(--hit);
    margin: 0 0 var(--space-1) calc(-1 * var(--space-1));
    padding: 0 var(--space-2) 0 var(--space-1);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    cursor: pointer;
  }

  .body {
    animation: body-in var(--fade-base) var(--ease-out);
  }

  @keyframes body-in {
    from {
      opacity: 0;
    }
  }

  @media (hover: hover) {
    .up:hover {
      background: var(--hover);
    }
  }

  @media (max-height: 480px) {
    .settings {
      padding-top: var(--space-3);
    }

    header {
      margin-bottom: var(--space-3);
    }
  }
</style>
