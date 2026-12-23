<script lang="ts">
  // The services that can be added: one click opens the form, filled in.
  import { t } from '../../../lib/i18n'
  import { Icon } from '../../../lib/ui'
  import { PRESETS, type Preset } from './presets'

  interface Props {
    disabled: boolean
    onadd: (preset: Preset) => void
  }

  let { disabled, onadd }: Props = $props()
  const uid = $props.id()
</script>

<section class="m-section" aria-labelledby="{uid}-h" data-setting="add-provider">
  <div class="m-head">
    <h2 class="m-title" id="{uid}-h">{t('settings.add.title')}</h2>
  </div>
  <ul class="m-list group-box">
    {#each PRESETS as preset (preset.id)}
      <li>
        <button type="button" class="preset" data-testid="add-preset" data-preset={preset.id} {disabled} onclick={() => onadd(preset)}>
          <span class="m-tile" aria-hidden="true"><Icon name={preset.icon} /></span>
          <span class="m-name">{t(`settings.add.${preset.id}`)}</span>
          <span class="m-fact">{t(`settings.add.fact.${preset.id}`)}</span>
          <span class="go" aria-hidden="true"><Icon name="plus" /></span>
        </button>
      </li>
    {/each}
  </ul>
</section>

<style>
  li {
    display: flex;
    min-width: 0;
  }

  .preset {
    display: grid;
    flex: 1;
    grid-template-columns: auto minmax(0, 1fr) auto;
    grid-template-areas: 'tile name go' 'tile fact go';
    align-items: center;
    column-gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border: 0;
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: background-color var(--dur-fast) var(--ease-out);
  }

  .preset :global(.m-tile) {
    grid-area: tile;
  }

  .preset .m-name {
    grid-area: name;
  }

  .preset .m-fact {
    grid-area: fact;
  }

  .go {
    display: grid;
    grid-area: go;
    color: var(--text-muted);
  }

  .preset:focus-visible {
    outline-offset: -2px;
  }

  .preset:disabled {
    opacity: 0.45;
    cursor: default;
  }

  li:first-child .preset {
    border-radius: calc(var(--radius-xl) - 1px) calc(var(--radius-xl) - 1px) 0 0;
  }

  li:last-child .preset {
    border-radius: 0 0 calc(var(--radius-xl) - 1px) calc(var(--radius-xl) - 1px);
  }

  @media (hover: hover) {
    .preset:hover:not(:disabled) {
      background: var(--hover);
    }
  }
</style>
