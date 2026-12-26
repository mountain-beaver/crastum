<script lang="ts">
  // The sentence as a column. The chosen word reaches to the others: the thicker the arc and the
  // longer the bar, the more it takes from that word.
  import '../kit/kit.css'
  import { Segmented } from '../../ui'
  import { num } from '../kit/format'
  import { START } from '../types'
  import { PIECES, type Ending, type Head } from './math'
  import type { AttentionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words, sentence }: { model: AttentionModel; words: Words; sentence: readonly string[] } = $props()

  let width = $state(0)
  let height = $state(0)
  let controls = $state(0)
  let buttons: HTMLButtonElement[] = $state([])

  const veiled = $derived(model.scene === START && !model.guessed)
  const hidden = (i: number) => veiled && i > 4

  const l = $derived.by(() => {
    const top = 12
    const foot = veiled ? 12 : controls
    const room = Math.max(1, height - foot - top)
    const row = Math.max(24, Math.min(80, room / PIECES))
    const gutter = Math.max(44, Math.min(170, width * 0.2))
    const word = Math.max(128, Math.min(290, width * 0.4))
    const bar = Math.max(30, Math.min(420, width - gutter - word - 76))
    const left = Math.max(4, (width - gutter - word - bar - 60) / 2)
    return { row, gutter, word, bar, x: left + gutter, y: top + Math.max(0, (room - row * PIECES) / 2) }
  })
  const middle = (i: number) => l.y + l.row * (i + 0.5)

  const arcs = $derived(
    veiled
      ? []
      : model.taken.flatMap((share, to) => {
          if (to === model.word) return []
          const reach = l.gutter * (0.3 + (0.66 * Math.abs(to - model.word)) / (PIECES - 1))
          const [from, end] = [middle(model.word), middle(to)]
          return [{ to, share, d: `M${l.x} ${from}C${l.x - reach * 1.3} ${from} ${l.x - reach * 1.3} ${end} ${l.x - 3} ${end}` }]
        }),
  )

  function key(e: KeyboardEvent, i: number) {
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0
    if (!step) return
    e.preventDefault()
    const next = Math.max(0, Math.min(PIECES - 1, i + step))
    model.pick(next)
    buttons[next]?.focus()
  }
</script>

<div class="column" bind:clientWidth={width} bind:clientHeight={height} role="group" aria-label={words.rows}>
  <svg {width} {height} aria-hidden="true">
    {#each arcs as a (a.to)}
      <path class="arc" d={a.d} stroke-width={1 + a.share / 7} opacity={0.2 + Math.min(0.8, a.share / 60)} />
    {/each}
  </svg>
  {#each sentence as text, i (i)}
    <button
      bind:this={buttons[i]}
      type="button"
      class="word"
      class:asking={i === model.word}
      class:hidden={hidden(i)}
      style:top="{l.y + l.row * i + 2}px"
      style:left="{l.x}px"
      style:width="{l.word}px"
      style:height="{l.row - 4}px"
      aria-pressed={i === model.word}
      aria-label={hidden(i) ? words.hidden : text}
      aria-disabled={veiled ? 'true' : undefined}
      onclick={() => !veiled && model.pick(i)}
      onkeydown={(e) => !veiled && key(e, i)}
    >
      <span>{hidden(i) ? '· · ·' : text}</span>
      {#if i === model.word && !veiled}<small>{words.asks}</small>{/if}
    </button>
    {#if !veiled}
      <div class="share" aria-hidden="true" style:top="{middle(i)}px" style:left="{l.x + l.word + 10}px">
        <i style:width="{Math.max(2, (l.bar * model.taken[i]) / 100)}px"></i>
        <b>{num(model.taken[i] / 100, 2)}</b>
      </div>
    {/if}
  {/each}

  {#if !veiled}
    <div class="model-controls" bind:clientHeight={controls}>
      {#if model.scene === 'heads'}
        <span class="name">{words.headGroup}</span>
        <Segmented
          label={words.headGroup}
          options={(['0', '1', '2'] as const).map((value) => ({ value, label: String(Number(value) + 1) }))}
          value={String(model.head)}
          onchange={(v) => model.turnHead(Number(v) as Head)}
        />
      {:else}
        <span class="name">{words.lastWord}</span>
        <Segmented
          label={words.lastWord}
          options={[
            { value: 'big', label: words.sentence[words.sentence.length - 1] },
            { value: 'small', label: words.small },
          ]}
          value={model.ending}
          onchange={(v) => model.end(v as Ending)}
        />
      {/if}
    </div>
  {/if}
</div>

<style>
  .column {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  svg {
    position: absolute;
    inset: 0;
    display: block;
    pointer-events: none;
  }

  .arc {
    fill: none;
    stroke: var(--link-3);
    stroke-linecap: round;
  }

  .word {
    position: absolute;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text-strong);
    font-size: 20px;
    line-height: 1.1;
    text-align: start;
    white-space: nowrap;
    cursor: pointer;
  }

  .word[aria-disabled] {
    cursor: default;
  }

  .asking {
    border: 2px solid var(--link-1);
    color: var(--link-1);
    font-weight: var(--weight-semibold);
  }

  .hidden {
    border-style: dashed;
    border-color: var(--line-strong);
    background: transparent;
    color: var(--text-muted);
  }

  .word:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
  }

  small {
    color: var(--text-muted);
    font-size: 15px;
    font-weight: var(--weight-regular);
  }

  .share {
    position: absolute;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    transform: translateY(-50%);
    pointer-events: none;
  }

  i {
    display: block;
    height: 14px;
    border-radius: var(--radius-xs);
    background: var(--link-3);
  }

  b {
    color: var(--text-strong);
    font-size: 17px;
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
  }

  .model-controls {
    justify-content: center;
    gap: var(--space-3);
  }

  .name {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  @media (max-width: 1099px) {
    .word {
      padding: 0 var(--space-2);
      font-size: 15px;
    }

    i {
      height: 12px;
    }

    b {
      font-size: var(--text-small);
    }

    small {
      display: none;
    }
  }

  @media (hover: hover) {
    .word:not([aria-disabled]):hover {
      background: var(--pressed);
    }
  }
</style>
