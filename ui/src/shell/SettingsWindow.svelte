<script lang="ts">
  // Settings: a window over the app (D-129). The page behind stays as it was. Its cross, Escape and
  // a press beside it close it. In a window without a system bar the window's own buttons stay
  // above the veil, and their cross closes Settings first: only the next press closes the app.
  import { onMount, tick, untrack } from 'svelte'
  import { t } from '../lib/i18n'
  import { router } from '../lib/router/router.svelte'
  import { IconButton, Toaster } from '../lib/ui'
  import { restoreFocus, trapTab } from '../lib/ui/focus'
  import { ownFrame, windowHandle } from '../lib/ui/window-frame'
  import { sectionOf } from '../screens/settings/sections'
  import { layout } from './layout.svelte'
  import { screens } from './screens'
  import ScreenWait from './ScreenWait.svelte'
  import SettingsRail from './SettingsRail.svelte'
  import WindowControls from './WindowControls.svelte'

  let dialog: HTMLDialogElement | undefined = $state()
  let scroller: HTMLElement | undefined = $state()

  const Screen = $derived(screens.of('settings'))
  const home = $derived(layout.compact && router.settings === 'home')
  const section = $derived(sectionOf(router.settings))
  const close = () => router.closeSettings()

  const token = untrack(() => router.focusToken)
  onMount(() => {
    void screens.load('settings')
    const opener = document.activeElement
    dialog?.focus({ preventScroll: true })
    return () => {
      // Another page took over: its own title and heading come instead.
      if (router.focusToken !== token) return
      document.title = behind
      // Once the page behind is no longer inert.
      void tick().then(() => restoreFocus(opener))
    }
  })

  // The page behind goes on (a reply ends, the language changes) and names itself: that title is
  // kept for the way back.
  let behind = document.title
  let own = behind
  $effect(() => {
    const name = t('app.pageTitle', { page: t('shell.route.settings') })
    const keep = () => {
      if (document.title === own) return
      behind = document.title
      document.title = own
    }
    keep()
    document.title = own = name
    const watch = new MutationObserver(keep)
    watch.observe(document.head, { subtree: true, childList: true, characterData: true })
    return () => watch.disconnect()
  })

  // Another section starts at its top.
  $effect(() => {
    void router.settings
    untrack(() => {
      if (scroller) scroller.scrollTop = 0
    })
  })

  // A press that began inside (a text selection) and ends on the veil is no wish to leave.
  let pressed = false
</script>

<div class="frame" class:own={ownFrame} data-testid="settings-window">
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="veil"
    data-testid="settings-veil"
    aria-hidden="true"
    onpointerdown={(e) => (pressed = e.button === 0)}
    onclick={() => {
      if (pressed) close()
      pressed = false
    }}
    {@attach windowHandle}
  ></div>
  {#if ownFrame}
    <div class="controls"><WindowControls onclose={close} /></div>
  {/if}
  <!-- Not showModal(): tooltips, menus and toasts of the page keep working above it. The shell makes
       everything behind it inert. -->
  <dialog
    open
    bind:this={dialog}
    class="card"
    tabindex="-1"
    aria-modal="true"
    aria-label={t('settings.title')}
    data-app-modal
    onkeydown={(e) => dialog && trapTab(dialog, e)}
  >
    {#if !layout.compact}<SettingsRail />{/if}
    <div class="side">
      <header class="bar" data-testid="settings-header">
        <p class="crumb truncate" aria-hidden="true">
          {#if home}<strong>{t('settings.title')}</strong>{:else}{#if layout.compact}{t('settings.title')}{' / '}{/if}<strong>{t(section.title)}</strong>{/if}
        </p>
        <IconButton
          icon="x"
          label={t('common.sheet.close')}
          shortcut={t('common.key.escape')}
          keyshortcuts="Escape"
          data-testid="settings-close"
          onclick={close}
        />
      </header>
      <div id="settings-main" class="scroller" bind:this={scroller}>
        {#if Screen}<Screen />{:else}<ScreenWait area="settings" />{/if}
      </div>
      <Toaster />
    </div>
  </dialog>
</div>

<style>
  .frame {
    --strip: 0px;
    position: absolute;
    inset: 0;
    z-index: var(--z-settings);
    display: grid;
    place-items: center;
    padding: var(--strip) 0 0;
  }

  .frame.own {
    --strip: var(--header-h);
  }

  .veil {
    position: absolute;
    inset: 0;
    background: var(--veil);
    animation: fade var(--fade-panel) var(--ease-out);
  }

  /* Exactly over the buttons of the header below (Header.svelte .bar). */
  .controls {
    position: absolute;
    top: 0;
    right: 12px;
    display: flex;
    align-items: center;
    height: var(--header-h);
    border-radius: 0 0 var(--radius-md) var(--radius-md);
  }

  @media (max-width: 649px) {
    .controls {
      right: 8px;
    }
  }

  .card {
    position: relative;
    display: flex;
    width: 100%;
    max-width: none;
    height: 100%;
    max-height: none;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow: hidden;
    border: 0;
    background: var(--bg);
    color: inherit;
    outline: none;
    /* No forwards fill: a kept transform would hold the fixed menus inside the card. */
    animation: rise var(--dur-base) var(--ease-out);
  }

  .side {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .bar {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    height: var(--header-h);
    padding: 0 8px 0 var(--page-gutter);
    border-bottom: var(--border) solid var(--line);
  }

  .crumb {
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-nav);
  }

  strong {
    color: var(--text-strong);
    font-weight: var(--weight-medium);
  }

  .scroller {
    flex: 1;
    min-height: 0;
    overflow-x: clip;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  /* From a tablet up it is a card with the app around it. */
  @media (min-width: 650px) and (min-height: 560px) {
    .frame {
      --edge: 24px;
      padding: max(var(--edge), var(--strip) + 8px) var(--edge) var(--edge);
    }

    .card {
      max-width: 1040px;
      max-height: 800px;
      border: var(--border) solid var(--line);
      border-radius: var(--radius-2xl);
      box-shadow: var(--shadow-2);
    }
  }

  @media (min-width: 960px) {
    .card {
      --page-gutter: 26px;
    }
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .card {
      animation: fade var(--fade-base) var(--ease-out);
    }
  }
</style>
