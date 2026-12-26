<script lang="ts">
  // What the open stage of the loop holds: pieces, their numbers, what attention takes, what is
  // added, and the shares of the next piece.
  import { num, short } from '../kit/format'
  import { pair } from '../vectors/pair'
  import { LIKELY, PLACES, ranked, VOCAB, WORDS } from './math'
  import type { TransformerModel } from './model.svelte'
  import Steps from './Steps.svelte'
  import type { Words } from './words'

  let { model, words, onchoose }: { model: TransformerModel; words: Words; onchoose: (piece: number) => void } = $props()

  const run = $derived(model.run)
  /** The pieces of the last run: the full stop is never read back. */
  const read = $derived(model.ended ? model.text.slice(0, -1) : model.text)
  const last = $derived(words.pieces[read[read.length - 1]])
  const order = $derived(ranked(run.next))
  /** Four rows of shares, then the rest in one. */
  const top = $derived(order.slice(0, 4))
  const rest = $derived(order.slice(4).reduce((sum, w) => sum + run.next[w], 0))
</script>

<div class="panel" class:drawn={model.stage > 0 && model.stage < 4}>
  {#if model.stage > 0 && model.stage < 4}
    <!-- The plane shows every piece and the line under it adds up the last one. A screen reader gets
         the full table instead of the picture. -->
    <div class="plane"><Steps stage={model.stage} {read} {run} {words} /></div>
  {/if}
  <div class="numbers">
    {#if model.stage === 0}
      <p class="head">{words.vocabulary}</p>
      <ul class="vocabulary">
        {#each { length: VOCAB } as _, w (w)}
          <li class:used={read.includes(w)}><small>{num(w + 1, 0)}</small>{words.pieces[w]}</li>
        {/each}
      </ul>
    {:else if model.stage === 1}
      <div class="sr-only">
        <table>
          <thead>
            <tr><th scope="col">{words.piece}</th><th scope="col">{words.word}</th><th scope="col">{words.place}</th><th scope="col">{words.start}</th></tr>
          </thead>
          <tbody>
            {#each read as piece, i (i)}
              <tr>
                <th scope="row">{words.pieces[piece]}</th>
                <td>{pair(WORDS[piece])}</td>
                <td>{pair(PLACES[i])}</td>
                <td>{pair(run.starts[i])}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <p class="sum short" aria-hidden="true">{last}: {pair(WORDS[read[read.length - 1]])} + <span class="placed">{pair(PLACES[read.length - 1])}</span> = <b>{pair(run.starts[run.starts.length - 1])}</b></p>
    {:else if model.stage === 2}
      <div class="sr-only">
        <table>
          <thead>
            <tr><th scope="col">{words.piece}</th><th scope="col">{words.start}</th><th scope="col">{words.takes}</th></tr>
          </thead>
          <tbody>
            {#each read as piece, i (i)}
              <tr>
                <th scope="row">{words.pieces[piece]}</th>
                <td>{pair(run.starts[i])}</td>
                <td>{num(run.shares[i] / 100, 2)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <p class="sum"><span>{words.addsTo(last)}</span> <strong class="added">{pair(run.attention)}</strong></p>
    {:else if model.stage === 3}
      <p class="sum short" aria-hidden="true">{pair(run.starts[run.starts.length - 1])} + <span class="added">{pair(run.attention)}</span> + <span class="added">{pair(run.added)}</span> = <b>{pair(run.end)}</b></p>
      <div class="sr-only">
        <dl>
          <div><dt>«{last}», {words.atStart}</dt><dd>{pair(run.starts[run.starts.length - 1])}</dd></div>
          <div><dt>{words.attention}</dt><dd>+ {pair(run.attention)}</dd></div>
          <div><dt>{words.net}</dt><dd>+ {pair(run.added)}</dd></div>
          <div><dt>{words.total}</dt><dd>{pair(run.end)}</dd></div>
        </dl>
      </div>
    {:else}
      <p class="head">{model.ended ? words.share : words.choose}</p>
      <ul class="shares">
        {#each top as w (w)}
          {@const open = !model.ended && run.next[w] >= LIKELY}
          <li>
            <svelte:element this={open ? 'button' : 'div'} class="row" type={open ? 'button' : undefined} role={open ? undefined : 'presentation'} onclick={open ? () => onchoose(w) : undefined}>
              <span class="name">{words.pieces[w]}</span>
              <span class="score">{short(run.scores[w], 1)}</span>
              <span class="bar"><i style:width="{run.next[w]}%"></i></span>
              <b>{num(run.next[w] / 100, 2)}</b>
            </svelte:element>
          </li>
        {/each}
        <li>
          <div class="row">
            <span class="name quiet">{words.rest(num(VOCAB - top.length, 0))}</span>
            <span class="score"></span>
            <span class="bar"><i style:width="{rest}%"></i></span>
            <b>{num(rest / 100, 2)}</b>
          </div>
        </li>
      </ul>
    {/if}
  </div>
</div>

<style>
  .panel {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: var(--space-4);
    min-height: 0;
  }

  .numbers {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: inherit;
    width: 100%;
    max-height: 100%;
    overflow: auto;
  }

  .plane {
    display: flex;
    min-width: 0;
    min-height: 0;
  }

  .drawn .plane {
    flex: 1;
    width: 100%;
  }

  .drawn .numbers {
    flex: none;
    overflow: visible;
  }

  .short {
    white-space: nowrap;
  }

  .head {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .vocabulary {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-2);
    width: 100%;
    max-width: 520px;
  }

  .vocabulary li {
    padding: var(--space-4) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    font-size: 17px;
    text-align: center;
  }

  .vocabulary .used {
    border-color: var(--line-strong);
    background: var(--surface-raised);
    color: var(--text-strong);
  }

  small {
    margin-right: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .placed {
    color: var(--link-2);
  }

  b {
    color: var(--text-strong);
    font-weight: var(--weight-medium);
  }

  .bar {
    height: 10px;
    border-radius: var(--radius-xs);
    background: var(--progress-track);
  }

  i {
    display: block;
    height: 100%;
    border-radius: var(--radius-xs);
    background: var(--link-1);
  }

  .sum {
    font-size: 18px;
  }

  .added {
    color: var(--link-3);
  }

  .shares {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    width: 100%;
    max-width: 560px;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(80px, 1fr) 3em minmax(40px, 2fr) 3em;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    min-height: 44px;
    padding: 0 var(--space-4);
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-strong);
    font-size: 17px;
    text-align: start;
  }

  button.row {
    border-color: var(--line-strong);
    background: var(--surface-raised);
    cursor: pointer;
  }

  .score {
    color: var(--text-muted);
    font-size: var(--text-small);
    text-align: end;
  }

  .quiet {
    color: var(--text-muted);
  }

  button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
  }

  @media (max-width: 1099px) {
    .panel {
      justify-content: safe center;
      gap: var(--space-1);
    }

    .head {
      font-size: var(--text-meta);
    }

    .sum {
      font-size: 14px;
    }

    .vocabulary {
      gap: var(--space-1);
    }

    .vocabulary li {
      padding: var(--space-2);
      font-size: 14px;
    }

    .shares {
      gap: var(--space-1);
    }

    .row {
      min-height: 30px;
      padding: 0 var(--space-2);
      font-size: 14px;
    }
  }

  @media (min-width: 1100px) and (min-height: 700px) {
    .head {
      font-size: 16px;
    }

    .vocabulary li {
      padding: var(--space-8) var(--space-3);
      font-size: 22px;
    }

    .shares {
      gap: var(--space-4);
    }

    .row {
      min-height: 60px;
      font-size: 20px;
    }

    .bar {
      height: 14px;
    }
  }

  @media (hover: hover) {
    button.row:hover {
      background: var(--pressed);
    }
  }
</style>
