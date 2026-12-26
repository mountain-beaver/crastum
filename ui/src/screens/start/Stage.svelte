<script lang="ts">
  // The stage beside the list: the picture of the row under the pointer or focus. It holds two
  // layers at most (the one leaving and the one arriving), and only the shown one runs.
  import { Icon } from '../../lib/ui'
  import Preview from '../lab/Preview.svelte'
  import { pictureKey, type Picture } from './rows'

  let { picture }: { picture: Picture | undefined } = $props()

  let before = $state.raw<Picture>()
  let last: Picture | undefined
  $effect.pre(() => {
    const now = picture
    if (last && now && pictureKey(last) !== pictureKey(now)) before = last
    last = now
  })

  const shown = $derived(picture && pictureKey(picture))
  // In a fixed order: a layer that moves in the DOM would lose its transition.
  const layers = $derived(
    [before, picture]
      .filter((p, i, all): p is Picture => !!p && all.findIndex((q) => q && pictureKey(q) === pictureKey(p)) === i)
      .sort((a, b) => pictureKey(a).localeCompare(pictureKey(b))),
  )
</script>

<div class="stage" data-testid="start-stage" data-picture={shown} aria-hidden="true">
  {#each layers as p (pictureKey(p))}
    <div class="layer" class:on={pictureKey(p) === shown} data-place={p.place}>
      {#if 'model' in p}
        <Preview id={p.model} playing={pictureKey(p) === shown} />
      {:else}
        <div class="mark"><Icon name={p.mark} strokeWidth={0.6} /></div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .stage {
    position: relative;
    width: 100%;
    aspect-ratio: 240 / 150;
    container-type: size;
  }

  .layer {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--subject);
    opacity: 0;
    transform: scale(0.97);
    transition:
      opacity var(--fade-panel) var(--ease-move),
      transform var(--dur-panel) var(--ease-spring);
    animation: arrive var(--fade-panel) var(--ease-move);
  }

  .layer.on {
    opacity: 1;
    transform: none;
  }

  @keyframes arrive {
    from {
      opacity: 0;
    }
  }

  /* The drawing keeps its own shape: a taller box would show what it cuts off above and below. */
  .layer > :global(svg) {
    width: min(100cqw, 100cqh * 240 / 128);
    height: auto;
    aspect-ratio: 240 / 128;
    border: 0;
  }

  /* A lesson has no drawing: its subject icon, large, on a faint grid with two rings round it. */
  .mark {
    position: relative;
    display: grid;
    place-items: center;
    width: 100cqw;
    height: 100cqh;
  }

  .mark::before,
  .mark::after {
    content: '';
    position: absolute;
    top: 50%;
    left: 50%;
    height: 62%;
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--subject-soft);
    transform: translate(-50%, -50%);
  }

  .mark::after {
    height: 90%;
    background: none;
    box-shadow: inset 0 0 0 var(--border) var(--line-strong);
  }

  .mark > :global(.icon) {
    position: relative;
    z-index: 1;
    width: 40cqh;
    height: 40cqh;
  }
</style>
