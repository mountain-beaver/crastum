<script lang="ts">
  // The table itself: a column for every cell, its number on top and its keys under each other.
  // Up to eight cells stand in one row; sixteen make two, so that a key either stays in its column
  // or goes down to the second row when the table doubles.
  import type { HashModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: HashModel; words: Words } = $props()

  const hidden = $derived(model.scene === 'start' && !model.guessed)
  const byHand = $derived(model.scene === 'place')
  const searchable = $derived(model.scene !== 'start' && !byHand)
  const across = $derived(model.scene === 'rule' || model.cells <= 8 ? model.cells : 8)
  const rows = $derived(Math.ceil(model.cells / across))
  const soughtCell = $derived(model.sought === null ? null : model.chains.findIndex((c) => c.includes(model.sought!)))
  const lastCell = $derived(model.last === null ? null : model.chains.findIndex((c) => c.includes(model.last!)))
  const contents = (keys: readonly number[]) => (keys.length ? keys.join(', ') : words.empty)
  /** 'seen': already looked at on the way; 'found': the sought one, reached. */
  function mark(cell: number, place: number, key: number) {
    if (cell !== soughtCell || place >= model.walked) return ''
    return key === model.sought ? 'found' : 'seen'
  }
</script>

<div class="banks" style:--across={across} style:--rows={rows} class:narrow={across > 8}>
  {#each model.chains as chain, cell (cell)}
    <div class="bucket" class:here={!hidden && (cell === lastCell || cell === soughtCell)} class:refused={model.refused === cell}>
      {#if byHand}
        <button type="button" class="drop" aria-label={words.cell(cell, contents(chain))} aria-disabled={model.waiting === null} data-testid="cell" onclick={() => model.drop(cell)}>
          <span class="no">{cell}</span>
          {#each chain as key (key)}<span class="key">{key}</span>{/each}
        </button>
      {:else}
        <span class="no" class:unseen={hidden} aria-hidden="true">{cell}</span>
        {#if searchable}
          <ol aria-label={words.cell(cell, contents(chain))}>
            {#each chain as key, place (key)}
              <li>
                <button type="button" class="key {mark(cell, place, key)}" class:fresh={key === model.last && model.sought === null} class:moved={model.moved?.has(key)} aria-label={words.findKey(key)} data-testid="key" onclick={() => model.find(key)}>{key}</button>
              </li>
            {/each}
          </ol>
        {:else}
          {#each chain as key, place (key)}<span class="key {mark(cell, place, key)}">{key}</span>{/each}
        {/if}
      {/if}
    </div>
  {/each}
</div>

<style>
  .banks {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(var(--across), minmax(0, 104px));
    grid-template-rows: repeat(var(--rows), minmax(0, 460px));
    align-content: center;
    justify-content: center;
    gap: var(--space-3) var(--space-2);
    min-height: 0;
  }

  .bucket,
  .drop,
  ol {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    min-height: 0;
  }

  .bucket {
    padding: 4px;
    border: 1px solid var(--line-strong);
    border-top: 0;
    border-radius: 0 0 var(--radius-lg) var(--radius-lg);
  }

  .bucket.here {
    border-color: var(--link-2);
  }

  .bucket.refused {
    border-color: var(--danger);
  }

  .no {
    flex: none;
    color: var(--text-muted);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
    text-align: center;
  }

  .here .no {
    color: var(--link-2);
    font-weight: var(--weight-semibold);
  }

  .unseen {
    visibility: hidden;
  }

  .drop {
    flex: 1;
    align-items: stretch;
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .drop[aria-disabled='true'] {
    cursor: default;
  }

  ol {
    flex: 1;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex: 0 1 60px;
    flex-direction: column;
    min-height: 16px;
  }

  .key {
    display: flex;
    flex: 0 1 60px;
    align-items: center;
    justify-content: center;
    min-width: 0;
    min-height: 16px;
    padding: 0;
    border: 1px solid var(--link-1);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text-strong);
    font: inherit;
    font-size: 18px;
    font-weight: var(--weight-medium);
    line-height: 1;
    font-variant-numeric: tabular-nums;
  }

  li .key {
    flex: 1;
    cursor: pointer;
  }

  .key.fresh {
    background: var(--pressed);
  }

  .key.moved {
    border: 2px dashed var(--link-2);
  }

  .key.seen {
    border: 2px solid var(--link-3);
  }

  .key.found {
    border: 2px solid var(--link-3);
    background: var(--link-3);
    color: var(--surface-sunken);
  }

  button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
  }

  @media (max-width: 1099px) {
    .banks {
      gap: var(--space-2) var(--space-1);
    }

    .bucket {
      gap: 2px;
      padding: 2px;
    }

    ol,
    .drop {
      gap: 2px;
    }

    li,
    .key {
      flex-basis: 30px;
    }

    .key {
      font-size: 15px;
    }

    .narrow .key,
    .narrow .no {
      font-size: 13px;
    }

    .narrow {
      column-gap: 2px;
    }

    .narrow .bucket {
      padding: 1px;
    }
  }

  @media (min-width: 1100px) and (min-height: 700px) {
    .key {
      font-size: 22px;
    }

    .no {
      font-size: 16px;
    }
  }

  @media (hover: hover) {
    .drop:not([aria-disabled='true']):hover,
    li .key:not(.found):hover {
      background: var(--hover);
    }
  }
</style>
