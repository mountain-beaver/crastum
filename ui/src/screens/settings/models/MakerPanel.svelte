<script lang="ts">
  // What opens under a maker: its connected providers, then the ways to connect one more.
  import type { ProviderView } from '../../../lib/bridge/tutor'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { t } from '../../../lib/i18n'
  import type { ConnectedActions } from './connected.svelte'
  import type { Card } from './detected.svelte'
  import LocalWay from './LocalWay.svelte'
  import { PRESETS_OF, type MakerId } from './makers'
  import { PRESETS, type Preset } from './presets'
  import ProfileRow from './ProfileRow.svelte'

  interface Props {
    /** Null: a custom provider's own row, which only holds that provider. */
    maker: MakerId | null
    providers: ProviderView[]
    /** The program way, unless the phrase above already shows its step. */
    card: Card | null
    actions: ConnectedActions
    onadd: (preset: Preset) => void
    onedit: (p: ProviderView) => void
    onremove: (p: ProviderView) => void
  }

  let { maker, providers, card, actions, onadd, onedit, onremove }: Props = $props()

  const presets = $derived(maker ? PRESETS_OF[maker].map((id) => PRESETS.find((p) => p.id === id)!) : [])
  // A connected program that works is its provider's row; the program way is for the rest.
  const way = $derived(card && (!card.profile || (card.status !== 'ready' && card.status !== 'unknown')) ? card : null)
</script>

<div class="panel">
  {#if providers.length}
    <ul class="profiles">
      {#each providers as p (p.id)}
        <ProfileRow provider={p} {actions} onedit={() => onedit(p)} onremove={() => onremove(p)} />
      {/each}
    </ul>
  {/if}
  {#if way}<LocalWay card={way} />{/if}
  {#each presets as preset (preset.id)}
    <button type="button" class="add" data-testid="add-preset" data-preset={preset.id} disabled={!tutor.config} onclick={() => onadd(preset)}>
      <span class="who">
        <!-- Beside the Ollama that was looked for, a second "Ollama" would say nothing. -->
        <span class="m-name">{preset.id === 'ollama' && way ? t('settings.makers.byHand') : t(`settings.add.${preset.id}`)}</span>
        <span class="m-fact">{t(`settings.add.fact.${preset.id}`)}</span>
      </span>
      <span class="word">{t('settings.makers.state.add')}</span>
    </button>
  {/each}
</div>

<style>
  .panel {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-5);
    padding: var(--space-3) 0 var(--space-5) 50px;
  }

  .profiles {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-5);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .add {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    width: calc(100% + 2 * var(--space-3));
    min-height: 44px;
    margin: calc(-1 * var(--space-2)) calc(-1 * var(--space-3));
    padding: var(--space-2) var(--space-3);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: background-color var(--dur-fast) var(--ease-out);
  }

  .who {
    display: grid;
    min-width: 0;
  }

  .word {
    flex: none;
    margin-right: 30px;
    color: var(--text-strong);
    font-size: 13px;
  }

  .add:disabled {
    opacity: 0.45;
    cursor: default;
  }

  @media (hover: hover) {
    .add:hover:not(:disabled) {
      background: var(--hover);
    }
  }
</style>
