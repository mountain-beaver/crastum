<script lang="ts">
  import { t } from '../i18n'
  import { isApple } from './platform'

  interface Props {
    /** Keys, with `mod` for Ctrl (Cmd on Apple) and `alt` for Alt (Option on Apple). */
    keys: string[]
    /** Quiet text hint (sidebar) instead of key caps (shortcut lists). */
    plain?: boolean
  }

  let { keys, plain = false }: Props = $props()

  function name(k: string): string {
    switch (k) {
      case 'mod':
        return isApple ? t('common.key.cmd') : t('common.key.ctrl')
      case 'alt':
        return isApple ? t('common.key.option') : t('common.key.alt')
      case 'shift':
        return t('common.key.shift')
      case 'enter':
        return t('common.key.enter')
      case 'escape':
        return t('common.key.escape')
      default:
        return k.toUpperCase()
    }
  }
</script>

<!-- Hidden on touch screens (M12): there is no keyboard to press. -->
<kbd class="kbd" class:plain>{#each keys as k, i (i)}<kbd>{name(k)}</kbd>{/each}</kbd>

<style>
  .kbd {
    display: inline-flex;
    gap: 2px;
    font: inherit;
  }

  kbd kbd {
    display: inline-grid;
    place-items: center;
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface-raised);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: var(--text-tiny);
    line-height: 1;
  }

  .plain {
    gap: 4px;
  }

  .plain kbd {
    min-width: 0;
    height: auto;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text-muted);
    font-family: var(--font-sans);
  }

  @media (pointer: coarse), (max-width: 649px) {
    .kbd {
      display: none;
    }
  }
</style>
