<script lang="ts">
  // Caption-row controls for redrawing a visual: a quiet icon button opening the reason menu,
  // a busy indicator with Stop while running, and a toggle between the earlier and new drawings.
  import { tick } from 'svelte'
  import type { RedrawReason } from '../../../lib/bridge/chat'
  import { t } from '../../../lib/i18n'
  import { Button, IconButton } from '../../../lib/ui'
  import Menu from '../../../lib/ui/Menu.svelte'
  import type { RedrawControls } from './redraw.svelte'

  interface Props {
    controls: RedrawControls
  }

  let { controls }: Props = $props()

  let open = $state(false)
  let focus: 'first' | 'last' = $state('first')
  let trigger: HTMLButtonElement | undefined = $state()
  let stop: HTMLButtonElement | undefined = $state()

  // The keyboard stays in the row: the menu button, then Stop, then the menu button again.
  $effect.pre(() => {
    if (controls.state !== 'busy' && stop && document.activeElement === stop) {
      void tick().then(() => trigger?.focus({ preventScroll: true }))
    }
  })

  $effect(() => {
    if (!controls.canRedraw || controls.state === 'busy') open = false
  })

  function close(returnFocus: boolean) {
    open = false
    if (returnFocus) trigger?.focus()
  }

  function pick(reason: RedrawReason) {
    open = false
    controls.onredraw(reason)
    void tick().then(() => stop?.focus({ preventScroll: true }))
  }

  function toggleMenu() {
    focus = 'first'
    open = !open
  }

  function onButtonKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      focus = e.key === 'ArrowUp' ? 'last' : 'first'
      open = true
    }
  }
</script>

<div class="redraw-controls">
  {#if controls.state === 'busy'}
    <span class="busy" role="status" data-testid="redraw-busy">{t('lesson.redraw.busy')}</span>
    <Button bind:element={stop} variant="quiet" size="sm" data-testid="redraw-stop" onclick={controls.onstop}>{t('lesson.composer.stop')}</Button>
  {:else}
    {#if controls.hasRedraw}
      <Button variant="quiet" size="sm" data-testid="redraw-toggle" onclick={controls.ontoggle}>
        {t(controls.showing === 'newer' ? 'lesson.redraw.earlier' : 'lesson.redraw.newer')}
      </Button>
    {/if}
    {#if controls.canRedraw}
      <span class="redraw-trigger" class:open>
        <IconButton
          bind:element={trigger}
          icon="refresh-cw"
          size="sm"
          label={t('lesson.redraw.open')}
          aria-haspopup="menu"
          aria-expanded={open}
          data-testid="redraw-open"
          onclick={toggleMenu}
          onkeydown={onButtonKey}
        />
      </span>
      {#if open && trigger}
        <Menu
          anchor={trigger}
          label={t('lesson.redraw.open')}
          asks
          {focus}
          items={[
            { id: 'redraw-wrong', label: t('lesson.redraw.wrong'), run: () => pick('wrong') },
            { id: 'redraw-mistake', label: t('lesson.redraw.mistake'), run: () => pick('mistake') },
            { id: 'redraw-hard', label: t('lesson.redraw.hard'), run: () => pick('hard_to_read') },
          ]}
          onclose={close}
        />
      {/if}
    {/if}
  {/if}
</div>

<style>
  .redraw-controls {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-1);
    flex: none;
  }

  .busy {
    color: var(--text-muted);
    font-size: var(--text-meta);
    white-space: nowrap;
  }

  .redraw-trigger {
    display: inline-flex;
    transition: opacity var(--dur-fast) var(--ease-out);
  }

  @media (hover: hover) {
    .redraw-trigger {
      opacity: 0;
    }

    .redraw-trigger.open {
      opacity: 1;
    }
  }

  @media (hover: none) {
    .redraw-trigger {
      opacity: 1;
    }
  }
</style>
