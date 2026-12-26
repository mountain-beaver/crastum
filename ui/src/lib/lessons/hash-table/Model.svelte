<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { num, short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import '../kit/kit.css'
  import Board from './Board.svelte'
  import { cellOf, SOUGHT } from './math'
  import { FEW_MAX, FEW_MIN, KEY_MAX, KEY_MIN, TABLE_ROOM, type HashModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: HashModel; words: Words } = $props()
  const count = (v: number) => short(v, 0)

  const big = $derived.by((): { label: string; value: string; tone: 1 | 3 } => {
    switch (model.scene) {
      case 'start':
        return model.guessed ? { label: words.looks, value: count(model.walked), tone: 3 } : { label: words.records, value: count(model.keys.length), tone: 1 }
      case 'place':
        return model.waiting === null
          ? { label: words.placed, value: count(model.keys.length), tone: 1 }
          : { label: words.next, value: count(model.waiting), tone: 1 }
      case 'grow':
        return { label: words.average, value: num(model.average, 1), tone: 3 }
      default:
        return { label: words.longest, value: count(model.longest), tone: 3 }
    }
  })

  /** The sum that sends the last key to its cell, or the rule itself. */
  const sum = $derived.by(() => {
    const key = model.last
    if (key === null) return words.rule(model.cells)
    return words.sum(key, model.cells, Math.floor(key / model.cells), cellOf(key, model.cells))
  })

  const message = $derived.by(() => {
    if (model.scene === 'start') return model.guessed && model.walked ? words.found(SOUGHT, model.walked) : ''
    if (model.scene === 'place') {
      if (model.waiting === null) return words.allPlaced
      return model.refused === null ? words.tapCell(model.waiting) : words.wrong(model.waiting, model.refused, model.cells)
    }
    if (model.sought !== null) return model.walked === model.cost ? words.found(model.sought, model.cost) : ''
    if (model.scene === 'collide') {
      if (model.blocked === 'there') return words.there(model.draft)
      if (model.blocked === 'chain') return words.chainFull
      if (model.blocked === 'table') return words.tableFull(TABLE_ROOM)
    }
    if (model.scene === 'grow') {
      if (model.moved) return words.moved(model.moved.size, model.keys.length)
      if (!model.more) return words.noMoreKeys
      if (!model.wider) return words.mostCells(model.cells)
    }
    return words.tapKey
  })
  const sub = $derived(model.scene === 'grow' ? words.counts(model.keys.length, model.cells) : '')

  const said = $derived.by(() => {
    if (model.scene === 'start') return words.saidStart(model.guessed)
    const table = model.chains.map((chain, i) => words.cell(i, chain.length ? chain.join(', ') : words.empty))
    return words.saidTable(table.join('; '))
  })
  const full = $derived(model.blocked === 'table')
</script>

<!-- The controls lie at the foot but come first in the order of Tab: they are what is moved. -->
{#if model.scene === 'collide'}
  <div class="model-controls">
    <Dial label={words.newKey} text={count(model.draft)} value={model.draft} min={KEY_MIN} max={KEY_MAX} step={1} tone={1} oninput={(v) => model.choose(v)} />
    <Button variant="primary" aria-disabled={!full && model.blocked !== null} onclick={() => (full ? model.restart() : model.put())}>{full ? words.again : words.put}</Button>
  </div>
{:else if model.scene === 'grow'}
  <div class="model-controls">
    <Button variant="primary" aria-disabled={!model.more} onclick={() => model.add()}>{words.add}</Button>
    <Button aria-disabled={!model.wider} onclick={() => model.double()}>{words.double}</Button>
    <Button variant="ghost" onclick={() => model.restart()}>{words.again}</Button>
  </div>
{:else if model.scene === 'rule'}
  <div class="model-controls">
    <Dial label={words.cellsDial} text={count(model.cells)} value={model.cells} min={FEW_MIN} max={FEW_MAX} step={1} tone={2} oninput={(v) => model.resize(v)} onchange={() => model.rest()} />
  </div>
{/if}

<div class="ht" class:bare={model.scene === 'start' || model.scene === 'place'} class:dialled={model.scene === 'collide' || model.scene === 'rule'}>
  <div class="head" class:tall={sub !== ''}>
    <p class="big tone-{big.tone}"><span>{big.label}</span><strong>{big.value}</strong></p>
    <div class="lines">
      <p class="sum" class:unseen={model.scene === 'start' && !model.guessed}>{sum}</p>
      {#if sub}<p>{sub}</p>{/if}
    </div>
  </div>
  <p class="message" class:bad={model.refused !== null} role="status">{message}</p>
  <Board {model} {words} />
</div>
<Spoken text={said} />

<style>
  .ht {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
    min-height: 0;
    padding: var(--space-6) var(--space-6) 96px;
  }

  .ht.bare {
    padding-bottom: var(--space-8);
  }

  .ht.dialled {
    padding-bottom: 112px;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-2) var(--space-8);
  }

  .big {
    display: flex;
    flex-direction: column;
    min-width: 9em;
  }

  .big span,
  .lines p,
  .message {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .big strong {
    color: var(--tone);
    font-size: 34px;
    font-weight: var(--weight-medium);
    line-height: 1.15;
    letter-spacing: var(--tracking-heading);
    font-variant-numeric: tabular-nums;
  }

  .lines {
    display: flex;
    flex-direction: column;
    padding-bottom: 4px;
    font-variant-numeric: tabular-nums;
  }

  .lines .sum {
    color: var(--link-2);
    font-size: 16px;
    font-weight: var(--weight-medium);
  }

  .lines .unseen {
    visibility: hidden;
  }

  .message {
    min-height: 2.8em;
    line-height: 1.4;
  }

  .message.bad {
    color: var(--danger);
  }

  .model-controls :global(.btn[aria-disabled='true']) {
    opacity: 0.45;
    cursor: default;
  }

  @media (max-width: 1099px) {
    .ht {
      gap: var(--space-2);
      padding: var(--space-2) var(--page-gutter) 60px;
    }

    .ht.bare {
      padding-bottom: var(--space-3);
    }

    .ht.dialled {
      padding-bottom: 76px;
    }

    .message {
      min-height: 1.4em;
    }

    .bare .message {
      min-height: 2.8em;
    }

    .head {
      flex-wrap: nowrap;
      align-items: center;
      gap: var(--space-2);
      min-height: 3em;
    }

    .head.tall {
      min-height: 4.6em;
    }

    .lines p {
      line-height: 1.4;
    }

    .big {
      flex: none;
      flex-direction: row;
      align-items: baseline;
      gap: var(--space-2);
      min-width: 0;
    }

    .big span {
      white-space: nowrap;
    }

    .model-controls {
      gap: var(--space-2);
    }

    .big strong {
      font-size: 24px;
    }

    .lines {
      min-width: 0;
    }

    .lines p:not(.sum) {
      white-space: nowrap;
    }

    .lines .sum {
      font-size: var(--text-small);
    }
  }
</style>
