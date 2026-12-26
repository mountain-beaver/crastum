<script lang="ts">
  import { Button } from '../../ui'
  import Spoken from '../kit/Spoken.svelte'
  import '../kit/kit.css'
  import { START } from '../types'
  import Calls from './Calls.svelte'
  import FibTree from './FibTree.svelte'
  import Folders from './Folders.svelte'
  import { RINGS_MAX, RINGS_MIN, type RecursionModel } from './model.svelte'
  import Tower from './Tower.svelte'
  import type { Words } from './words'

  let { model, words }: { model: RecursionModel; words: Words } = $props()
  const stepped = $derived(model.scene === 'stop' || model.scene === 'back')

  $effect(() => {
    if (stepped && model.ended) model.finish()
  })

  const said = $derived.by(() => {
    switch (model.scene) {
      case START:
        return words.saidStart
      case 'tower': {
        const [left, middle, right] = model.pegs.map((peg) => (peg.length ? [...peg].reverse().join(', ') : words.empty))
        return words.saidTower({ left, middle, right, moves: model.moves })
      }
      case 'folders': {
        // The outermost folder that has its number.
        const answered = model.rows.find((row) => row.total !== null)
        return answered ? words.saidFolder(words.folders[answered.folder.id], answered.total!) : ''
      }
      case 'memo':
        return `${words.saidTree({ n: model.n, calls: model.tree.length, memory: model.memory })} ${words.marked(model.marked, model.times)}.`
      default:
        return model.play.running ? '' : words.saidCalls({ depth: model.now.waiting.length, written: model.now.written.join(' ') || words.nothing })
    }
  })
</script>

{#if model.scene === 'folders'}
  <Folders {model} {words} />
{:else if stepped}
  <Calls {model} {words} />
{:else if model.scene === 'memo'}
  <FibTree {model} {words} />
{:else}
  <Tower {model} {words} opening={model.scene === START} />
{/if}
<Spoken text={said} />

{#if stepped}
  <div class="model-controls">
    <Button variant="primary" onclick={() => model.next()}>{model.ended ? words.again : words.stepOn}</Button>
    <Button onclick={() => model.runAll()}>{words.runAll}</Button>
  </div>
{:else if model.scene === 'tower'}
  <div class="model-controls">
    <Button onclick={() => model.restack()}>{words.restack}</Button>
    <p class="stepper">
      <button type="button" class="rc-small" aria-label={words.fewerRings} aria-disabled={model.rings === RINGS_MIN} title={model.rings === RINGS_MIN ? words.atLimit(RINGS_MIN) : undefined} onclick={() => model.addRings(-1)}>−</button>
      <span>{words.rings}: {model.rings}</span>
      <button type="button" class="rc-small" aria-label={words.moreRings} aria-disabled={model.rings === RINGS_MAX} title={model.rings === RINGS_MAX ? words.atLimit(RINGS_MAX) : undefined} onclick={() => model.addRings(1)}>+</button>
    </p>
  </div>
{:else if model.scene === 'folders'}
  <div class="model-controls">
    <Button onclick={() => model.close()}>{words.closeAll}</Button>
  </div>
{/if}

<style>
  .stepper {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-small);
    white-space: nowrap;
  }
</style>
