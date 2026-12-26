<script lang="ts">
  // The one list of makers. A row with more than one way, or with something connected, opens in
  // place; one at a time.
  import { flip } from 'svelte/animate'
  import { quintOut } from 'svelte/easing'
  import type { ProviderView } from '../../../lib/bridge/tutor'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { Icon } from '../../../lib/ui'
  import { glide } from '../../../lib/ui/glide'
  import type { ConnectedActions } from './connected.svelte'
  import MakerMark from './MakerMark.svelte'
  import MakerPanel from './MakerPanel.svelte'
  import { PRESETS_OF, type Row, type RowKey } from './makers'
  import { fold, moveMs, unfold } from './motion'
  import { PRESETS, type Preset } from './presets'
  import { rowFact, rowName, stateWord } from './words'

  interface Props {
    rows: Row[]
    open: RowKey | null
    actions: ConnectedActions
    onadd: (preset: Preset) => void
    onedit: (p: ProviderView) => void
    onremove: (p: ProviderView) => void
  }

  let { rows, open = $bindable(), actions, onadd, onedit, onremove }: Props = $props()
  const uid = $props.id()

  /** The preset a row opens at once: it has one way and nothing connected. */
  function direct(row: Row): Preset | null {
    if (!row.maker || row.card || row.providers.length || PRESETS_OF[row.maker].length !== 1) return null
    return PRESETS.find((p) => p.id === PRESETS_OF[row.maker!][0])!
  }

  function press(row: Row) {
    const preset = direct(row)
    if (preset) onadd(preset)
    else open = open === row.key ? null : row.key
  }

  const good = new Set(['connected', 'found', 'ready'])
  const attention = new Set(['signIn', 'noKey', 'broken'])
</script>

<div class="glide-list list" data-setting="providers" {@attach glide}>
  {#each rows as row (row.key)}
    {@const preset = direct(row)}
    <div class="item" animate:flip={{ duration: moveMs(), easing: quintOut }}>
      <button
        type="button"
        class="maker"
        data-glide
        data-testid={preset ? 'add-preset' : 'maker-row'}
        data-preset={preset?.id}
        data-maker={row.key}
        data-state={row.state}
        aria-expanded={preset ? undefined : open === row.key}
        aria-haspopup={preset ? 'dialog' : undefined}
        aria-controls={open === row.key ? `${uid}-${row.key}` : undefined}
        disabled={!tutor.config}
        onclick={() => press(row)}
      >
        <MakerMark maker={row.providers[0]?.kind === 'custom_cli' ? 'other' : row.maker} label={rowName(row)} />
        <span class="who">
          <span class="name">{rowName(row)}</span>
          <span class="fact">{rowFact(row)}</span>
        </span>
        <span class="state" class:good={row.state && good.has(row.state)} class:wait={row.state && attention.has(row.state)}>
          {row.state ? stateWord(row.state) : ''}
        </span>
        <span class="chevron" class:down={open === row.key} aria-hidden="true"><Icon name="chevron-right" /></span>
      </button>
      {#if open === row.key}
        <div class="reveal" id="{uid}-{row.key}" in:unfold out:fold>
          <div class="inner">
            <MakerPanel maker={row.maker} providers={row.providers} card={row.card} {actions} {onadd} {onedit} {onremove} />
          </div>
        </div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .list {
    --mark-size: 26px;
  }

  /* The shared highlight reaches 16 px past the words; the gutter of a phone is narrower. */
  @media (max-width: 649px) {
    .list > :global(.glide) {
      right: calc(-1 * var(--space-3));
      left: calc(-1 * var(--space-3));
    }
  }

  .maker {
    position: relative;
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) auto 16px;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 64px;
    padding: var(--space-2) 0;
    border: 0;
    border-radius: var(--radius-lg);
    background: transparent;
    color: var(--text-strong);
    text-align: left;
    cursor: pointer;
  }

  .maker:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .who {
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .name {
    font-size: var(--text-lead);
    font-weight: var(--weight-medium);
    line-height: 1.35;
  }

  .fact {
    color: var(--text-muted);
    font-size: 13px;
    line-height: 1.4;
  }

  .state {
    color: var(--text-muted);
    font-size: 13px;
    text-align: right;
  }

  .good {
    color: var(--success);
  }

  .wait {
    color: var(--warning);
  }

  .chevron {
    display: grid;
    color: var(--text-muted);
    opacity: 0;
    transform: translateX(-6px);
    transition:
      transform var(--dur-base) var(--ease-spring),
      opacity var(--fade-fast) var(--ease-out);
  }

  .maker:focus-visible .chevron {
    opacity: 1;
    transform: none;
  }

  .chevron.down,
  .maker:focus-visible .chevron.down {
    opacity: 1;
    transform: rotate(90deg);
  }

  .reveal {
    display: grid;
    grid-template-rows: 1fr;
  }

  /* The focus rings of the panel reach past its box. */
  .inner {
    min-height: 0;
    margin: 0 calc(-1 * var(--space-3));
    padding: 0 var(--space-3);
    overflow: hidden;
  }

  @media (hover: hover) {
    .maker:hover:not(:disabled) .chevron:not(.down) {
      opacity: 1;
      transform: none;
    }
  }
</style>
