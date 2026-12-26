<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import HalveRows from './HalveRows.svelte'
  import { pairs } from './math'
  import { LONGEST, POWER_MAX, POWER_MIN, ROUNDS_MAX, ROUNDS_MIN, SHORTEST, type ComplexityModel } from './model.svelte'
  import PairsSquare from './PairsSquare.svelte'
  import Race from './Race.svelte'
  import Rounds from './Rounds.svelte'
  import SearchRow from './SearchRow.svelte'
  import Start from './Start.svelte'
  import Tally from './Tally.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ComplexityModel; words: Words } = $props()
  const count = (v: number) => short(v, 0)

  const tally = $derived.by(() => {
    switch (model.scene) {
      case 'row':
        return { wide: true, counts: [{ label: words.looks, value: count(model.looks), tone: 2 as const }], notes: [{ text: words.worst(model.n) }] }
      case 'pairs': {
        const half = Math.floor(model.n / 2)
        const notes = half >= SHORTEST ? [{ text: words.withNames(half, count(pairs(half))), tone: 3 as const }] : []
        return { wide: false, counts: [{ label: words.comparisons, value: count(model.pairs), tone: 2 as const }], notes }
      }
      case 'halve':
        {
        const notes = [{ text: words.names(model.n) }, ...(model.n >= 4 ? [{ text: words.halved(Math.ceil(model.n / 2)), tone: 3 as const }] : [])]
        return { wide: true, counts: [{ label: words.questions, value: count(model.halves.length - 1), tone: 2 as const }], notes }
      }
      case 'fade':
        return {
          wide: true,
          counts: [
            { label: words.chores, value: count(model.hundredfold), tone: 3 as const },
            { label: words.every, value: count(model.squared), tone: 2 as const },
          ],
          // The slider under the drawing already says how long the list is.
          notes: [],
        }
      case 'sort':
        return { wide: true, counts: [{ label: words.moves, value: count(model.moves), tone: 2 as const }], notes: [{ text: `${words.names(model.size)}, ${words.round(model.round, model.k)}` }] }
      default:
        return null
    }
  })

  const said = $derived.by(() => {
    switch (model.scene) {
      case START:
        return words.saidStart(model.guessed)
      case 'row':
        return words.saidRow({ n: model.n, at: model.at })
      case 'pairs':
        return words.saidPairs({ n: model.n, steps: model.pairs })
      case 'halve':
        return words.saidHalve({ n: model.n, steps: model.halves.length - 1 })
      case 'fade':
        return words.saidFade({ n: count(model.long), chores: count(model.hundredfold), every: count(model.squared) })
      case 'sort':
        return words.saidSort({ n: model.size, round: model.round, rounds: model.k, moves: model.moves })
    }
  })

  /** Twice or half as long; at an end of the range the button says so and stays in place. */
  const resize = (by: 1 | -1) => (model.scene === 'sort' ? model.double(by) : model.resize(by > 0 ? model.n * 2 : Math.ceil(model.n / 2)))
  const atEnd = (by: 1 | -1) =>
    model.scene === 'sort' ? model.k === (by > 0 ? ROUNDS_MAX : ROUNDS_MIN) : model.n === (by > 0 ? LONGEST : SHORTEST)
  /** Why one of the two buttons does nothing. */
  const limit = $derived.by(() => {
    if (atEnd(1)) return words.longest(model.scene === 'sort' ? 2 ** ROUNDS_MAX : LONGEST)
    return atEnd(-1) ? words.shortest(model.scene === 'sort' ? 2 ** ROUNDS_MIN : SHORTEST) : ''
  })
</script>

{#if tally}<Tally counts={tally.counts} notes={tally.notes} wide={tally.wide} />{/if}
{#if model.scene === 'row'}
  <SearchRow {model} {words} />
{:else if model.scene === 'pairs'}
  <PairsSquare {model} {words} />
{:else if model.scene === 'halve'}
  <HalveRows {model} {words} />
{:else if model.scene === 'fade'}
  <Race {model} {words} />
{:else if model.scene === 'sort'}
  <Rounds {model} {words} />
{:else}
  <Start {model} {words} />
{/if}
<Spoken text={said} />

<div class="model-controls" class:veiled={model.scene !== START}>
  {#if model.scene === 'fade'}
    <Dial label={words.listSize} text={count(model.long)} value={model.power} min={POWER_MIN} max={POWER_MAX} step={0.01} tone={1} oninput={(p) => model.stretch(p)} />
  {:else if model.scene !== START}
    {#if model.scene === 'sort'}
      <Button variant="primary" onclick={() => model.merge()}>{model.round < model.k ? words.nextRound : words.again}</Button>
    {/if}
    <span class="pair">
      <Button aria-label={words.half} title={words.half} aria-disabled={atEnd(-1)} onclick={() => resize(-1)}>n ÷ 2</Button>
      <Button aria-label={words.twice} title={words.twice} aria-disabled={atEnd(1)} onclick={() => resize(1)}>n × 2</Button>
    </span>
    {#if limit}<p class="limit">{limit}</p>{/if}
  {/if}
</div>

<style>
  .pair {
    display: inline-flex;
    gap: var(--space-2);
    font-variant-numeric: tabular-nums;
  }

  .pair :global(.btn[aria-disabled='true']) {
    opacity: 0.45;
    cursor: default;
  }

  .limit {
    color: var(--text-muted);
    font-size: var(--text-small);
  }
</style>
