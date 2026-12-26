<script lang="ts">
  // Three pegs. A tap on a peg lifts its top ring, a tap on another puts it there. In the opening
  // the tower is ten rings high and cannot be moved; after the guess the counts stand under it.
  import './board.css'
  import { fewest, tower } from './math'
  import type { RecursionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words, opening = false }: { model: RecursionModel; words: Words; opening?: boolean } = $props()

  const HIGH = 10
  const pegs = $derived(opening ? tower(HIGH) : model.pegs)
  const rings = $derived(opening ? HIGH : model.rings)
  /** Width of a ring as a part of its peg's room. */
  const width = (ring: number) => 30 + (68 * (ring - 1)) / Math.max(1, rings - 1)
  /** 0: the smaller tower goes aside, 1: the largest ring goes, 2: the smaller one comes back. */
  const part = $derived(model.pegs[2].includes(model.rings) ? 2 : model.pegs[0].length === 1 && model.pegs[2].length === 0 ? 1 : 0)
  const message = $derived(
    model.refused ? words.refused : model.solved ? (model.moves === model.least ? words.solved(model.moves) : words.longer(model.least)) : model.held === null ? words.lift : words.put,
  )
  const has = (i: number) => (pegs[i].length ? [...pegs[i]].reverse().join(', ') : words.empty)
</script>

<div class="rc-board">
  {#if !opening}
    <p class="rc-count"><span>{words.moves} <strong>{model.moves}</strong></span> <span>{words.fewest(model.least)}</span></p>
    <ol class="plan">
      <li class="tone-1" class:now={!model.solved && part === 0}>{words.aside(model.rings - 1)}</li>
      <li class="tone-3" class:now={!model.solved && part === 1}>{words.largest}</li>
      <li class="tone-1" class:now={!model.solved && part === 2}>{words.back(model.rings - 1)}</li>
    </ol>
  {/if}

  <div class="pegs" class:opening>
    {#each pegs as peg, i (i)}
      <button type="button" class="peg" class:lifted={!opening && model.held === i} disabled={opening} aria-label={words.pegHas(words.pegs[i], has(i))} onclick={() => model.peg(i)}>
        <span class="rod"></span>
        <span class="stack">
          {#each peg as ring (ring)}
            <span class="ring" class:largest={ring === rings} style:width="{width(ring)}%">{#if !opening}{ring}{/if}</span>
          {/each}
        </span>
        <span class="name">{words.pegs[i]}</span>
      </button>
    {/each}
  </div>

  {#if !opening}
    <p class="message" class:bad={model.refused} role="status">{message}</p>
  {:else if model.guessed}
    <dl class="ladder">
      <div><dt>{words.rings}</dt><dt>{words.moves}</dt></div>
      {#each { length: HIGH } as _, i (i)}
        <div><dd>{i + 1}</dd><dd class="count">{fewest(i + 1)}</dd></div>
      {/each}
    </dl>
  {/if}
</div>

<style>
  .plan {
    display: flex;
    gap: var(--space-2);
    padding: 0;
    list-style: none;
    font-size: var(--text-small);
  }

  .plan li {
    flex: 1;
    padding: 2px var(--space-2);
    border-bottom: 3px solid var(--line);
    color: var(--text-muted);
    text-align: center;
  }

  .plan li.now {
    border-color: var(--tone);
    color: var(--tone);
    font-weight: var(--weight-medium);
  }

  .pegs {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    --ring: 48px;

    gap: var(--space-2);
    min-height: 72px;
    max-height: 460px;
    margin-top: auto;
  }

  .pegs.opening {
    --ring: 36px;

    max-height: 440px;
  }

  .peg {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    min-height: 0;
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-small);
    cursor: pointer;
  }

  .peg:disabled {
    cursor: default;
  }

  .rod {
    position: absolute;
    top: 8%;
    bottom: 26px;
    left: calc(50% - 2px);
    width: 4px;
    border-radius: var(--radius-pill);
    background: var(--line-strong);
  }

  .stack {
    position: relative;
    display: flex;
    flex-direction: column-reverse;
    align-items: center;
    gap: 2px;
    min-height: 0;
    padding-bottom: 3px;
    border-bottom: 3px solid var(--line-strong);
  }

  .ring {
    display: flex;
    flex: 0 1 var(--ring);
    align-items: center;
    justify-content: center;
    min-height: 8px;
    height: var(--ring);
    border-radius: var(--radius-pill);
    background: var(--link-1);
    color: var(--surface-sunken);
    font-size: 17px;
    font-weight: var(--weight-semibold);
    transition: transform var(--dur-base) var(--ease-out);
  }

  .ring.largest {
    background: var(--link-3);
  }

  .lifted .ring:last-child {
    transform: translateY(-16px);
    outline: 2px solid var(--text-strong);
  }

  .name {
    height: 22px;
    padding-top: 2px;
  }

  .message {
    min-height: 3em;
    margin-bottom: auto;
    color: var(--text-muted);
    font-size: var(--text-small);
    text-align: center;
  }

  .message.bad {
    color: var(--danger);
  }

  .pegs.opening:last-child {
    margin-bottom: auto;
  }

  .ladder {
    margin-bottom: auto;
    display: flex;
    justify-content: center;
    font-size: 16px;
    font-variant-numeric: tabular-nums;
    text-align: center;
  }

  .ladder div {
    min-width: 0;
    flex: 0 1 52px;
  }

  .ladder div:first-child {
    flex: 0 0 auto;
    padding-right: var(--space-2);
    text-align: left;
  }

  dt,
  dd {
    margin: 0;
    color: var(--text-muted);
  }

  dd.count {
    color: var(--link-2);
    font-weight: var(--weight-medium);
  }

  @media (max-width: 1099px) {
    .pegs {
      max-height: 340px;
    }

    .pegs,
    .pegs.opening {
      --ring: 24px;
    }

    .pegs.opening {
      max-height: 280px;
    }

    .ring {
      font-size: 12px;
    }

    .message {
      min-height: 1.4em;
      line-height: 1.4;
    }

    .ladder div {
      font-size: 12px;
    }
  }

  @media (hover: hover) {
    .peg:not(:disabled):hover {
      background: var(--hover);
    }
  }
</style>
