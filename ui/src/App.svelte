<script lang="ts">
  // The shell renders once the learner's data has been read through the content port (or the
  // port refused: the screens then show what they can and every write says why it failed).
  import { onMount, untrack } from 'svelte'
  import { auto } from './lib/data/auto-connect.svelte'
  import { data } from './lib/data/app.svelte'
  import { followExternal } from './lib/data/links'
  import { subscriptions } from './lib/data/subscriptions.svelte'
  import { sync } from './lib/data/sync.svelte'
  import { tutor } from './lib/data/tutor.svelte'
  import { updates } from './lib/data/updates.svelte'
  import { locale } from './lib/i18n'
  import { router } from './lib/router/router.svelte'
  import { theme } from './lib/theme/theme.svelte'
  import { showPulled } from './screens/lesson/pulled'
  import { keepStartGoal } from './screens/plan/plan.svelte'
  import { practice } from './screens/practice/practice.svelte'
  import { screens } from './shell/screens'
  import Shell from './shell/Shell.svelte'

  // The language of the stored preferences, before the first screen is drawn; a restore or another
  // window changes it the same way.
  $effect.pre(() => locale.set(data.prefs.locale))
  // The first screen waits for the words of its language, so no other one is seen before it, and
  // for its own file, so the shell does not come up with an empty place.
  let worded = $state(false)
  $effect.pre(() => {
    if (data.status === 'ready' && !locale.loading && screens.settled(router.area) && (!router.settings || screens.settled('settings'))) worded = true
  })
  // Runs after the shell is in the page, so there is no empty moment between the two.
  $effect(() => {
    if (worded) document.getElementById('boot')?.remove()
  })
  $effect(() => {
    document.documentElement.lang = locale.current
  })
  $effect(keepStartGoal)
  $effect(() => {
    void locale.current
    if (data.status === 'ready') untrack(() => void data.refreshPacks())
  })

  onMount(() => {
    void screens.load(router.area)
    if (router.settings) void screens.load('settings')
    void data.start().then(() => {
      router.settle()
      practice.sync()
      void tutor.start()
      if (data.host === 'native') {
        void tutor.start().then(async () => {
          auto.start()
          // The model menu knows the subscriptions before it is opened for the first time.
          await auto.look()
          await subscriptions.refresh()
        })
        updates.start()
        // Without the sync everything else works: its own panel says what is wrong.
        void sync.start((applied) => void showPulled(applied)).catch(() => undefined)
      }
      // First paint used this browser's copy of the theme: the store's preference wins when this
      // browser has none (a restore, the desktop app's first start), else the store follows it.
      const local = theme.saved()
      if (!local) {
        if (data.prefs.theme !== theme.preference) theme.set(data.prefs.theme)
      } else if (local !== data.prefs.theme && !data.failure) void data.setPrefs({ theme: local })
    })
  })
</script>

<svelte:window onclick={followExternal} onauxclick={followExternal} />

{#if worded}
  <Shell />
{/if}

<style>
  /* The frame in index.html. Its sizes are those of Sidebar.svelte, so nothing moves when the
     shell takes its place. A narrow window has no sidebar column to show. */
  :global(#boot) {
    position: fixed;
    inset: 0;
    background: var(--bg);
  }

  :global(#boot .boot-side) {
    display: none;
    box-sizing: border-box;
    width: var(--sidebar-w);
    height: 100%;
    padding: 0 8px;
    border-right: var(--border) solid var(--line);
    background: var(--bg-sidebar);
  }

  :global(#boot .boot-brand) {
    display: flex;
    align-items: center;
    gap: 8px;
    height: max(var(--header-h), var(--hit));
    padding-left: 8px;
    color: var(--text-strong);
    font-size: 15px;
    font-weight: 650;
    letter-spacing: -0.02em;
  }

  :global(#boot svg) {
    flex: none;
    fill: currentColor;
  }

  @media (min-width: 960px) {
    :global(#boot .boot-side) {
      display: block;
    }

    :global(:root[data-sidebar='collapsed'] #boot .boot-side) {
      display: none;
    }
  }
</style>
