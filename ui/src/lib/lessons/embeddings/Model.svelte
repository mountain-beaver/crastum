<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { num, short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import Counts from './Counts.svelte'
  import Learned from './Learned.svelte'
  import type { MapModel, Source } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: MapModel; words: Words } = $props()

  const SOURCES: readonly Source[] = ['horse', 'sheep']
  let controls = $state(0)
  const extra = $derived(model.scene === 'steps' || model.scene === 'texts' ? Math.max(0, controls - 82) : 0)

  const said = $derived.by(() => {
    switch (model.scene) {
      case 'company':
        return words.counts(words.glim, short(model.point[0], 1), short(model.point[1], 1))
      case 'angle':
        return model.toCat === null ? words.noDirection : `${words.alike(num(model.toCat, 2))}, ${words.apart(num(model.fromCat, 1))}.`
      case 'steps':
        return model.touched ? words.saidEnd(words.places[model.closest]) : ''
      case 'texts':
        return `${words.to(words.hamster, num(model.toHamster, 2))}, ${words.to(words.keyboard, num(model.toKeyboard, 2))}.`
      default:
        return model.guessed ? [words.cat, words.dog, words.bus, words.tram].join(', ') : words.unplaced
    }
  })
</script>

{#if model.scene === 'steps'}
  <Learned {model} {words} {extra} />
{:else}
  <Counts {model} {words} {extra} />
{/if}
<Spoken text={said} />

{#if model.scene === 'steps'}
  <div class="model-controls veiled" role="group" aria-label={words.from} bind:clientHeight={controls}>
    {#each SOURCES as source (source)}
      <Button variant={model.from === source ? 'primary' : 'secondary'} aria-pressed={model.from === source} icon={model.found.has(source) ? 'check' : undefined} onclick={() => model.startFrom(source)}>
        {words.fromWord[source]}
      </Button>
    {/each}
  </div>
{:else if model.scene === 'texts'}
  <div class="model-controls veiled" bind:clientHeight={controls}>
    <Dial label={words.computer} text={words.percent(num(model.computer * 100, 0))} value={model.computer} min={0} max={1} step={0.1} oninput={(v) => model.read(v)} onchange={() => model.settle()} />
  </div>
{/if}
