<script lang="ts">
  // Keyboard shortcuts dialog (V5): opened with `?` outside fields or from Ctrl+K, using the
  // same shortcut list as Settings -> Appearance & Language.
  import { t } from '../lib/i18n'
  import { Dialog, Kbd } from '../lib/ui'
  import { SHORTCUTS } from './shortcuts'

  interface Props {
    open: boolean
  }

  let { open = $bindable() }: Props = $props()
</script>

<Dialog closable bind:open title={t('settings.shortcuts')}>
  <dl class="shortcuts" data-testid="shortcuts-dialog">
    {#each SHORTCUTS as s (s.label)}
      <div class="item">
        <dt>{t(s.label)}</dt>
        <dd><Kbd keys={[...s.keys]} /></dd>
      </div>
    {/each}
  </dl>
</Dialog>

<style>
  .shortcuts {
    margin: 0;
  }

  .item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: 36px;
    padding: var(--space-2) 0;
  }

  .item + .item {
    border-top: var(--border) solid var(--line);
  }

  dt {
    min-width: 0;
    color: var(--text);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }

  dd {
    flex: none;
    margin: 0;
  }
</style>
