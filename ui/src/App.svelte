<script lang="ts">
  // The shell renders once the learner's data has been read through the content port (or the
  // port refused: the screens then show what they can and every write says why it failed).
  import { onMount } from 'svelte'
  import { data } from './lib/data/app.svelte'
  import { followExternal } from './lib/data/links'
  import { sync } from './lib/data/sync.svelte'
  import { tutor } from './lib/data/tutor.svelte'
  import { updates } from './lib/data/updates.svelte'
  import { locale } from './lib/i18n'
  import { router } from './lib/router/router.svelte'
  import { theme } from './lib/theme/theme.svelte'
  import { showPulled } from './screens/lesson/pulled'
  import { practice } from './screens/practice/practice.svelte'
  import Shell from './shell/Shell.svelte'

  // The language of the stored preferences, before the first screen is drawn; a restore or another
  // window changes it the same way.
  $effect.pre(() => locale.set(data.prefs.locale))
  $effect(() => {
    document.documentElement.lang = locale.current
  })

  onMount(() => {
    void data.start().then(() => {
      router.settle()
      practice.sync()
      void tutor.start()
      if (data.host === 'native') {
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

{#if data.status === 'ready'}
  <Shell />
{/if}
