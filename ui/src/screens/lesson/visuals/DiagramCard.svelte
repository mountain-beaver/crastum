<script module lang="ts">
  // One counter for the page: every card gets a prefix of its own, so marker names stay apart.
  let serial = 0
</script>

<script lang="ts">
  import { t } from '../../../lib/i18n'
  import Icon from '../../../lib/icons/Icon.svelte'
  import { cleanSvg } from './svg'
  import type { SvgBlock } from './scene'

  interface Props {
    block: SvgBlock
  }

  let { block }: Props = $props()

  const prefix = `diagram-${++serial}-`
  const MAX_HEIGHT = 440

  let holder: HTMLDivElement | undefined = $state()
  let cleaned = $derived(cleanSvg(block.svg, prefix))

  $effect(() => {
    const frame = holder
    const node = cleaned
    if (!frame) return
    frame.replaceChildren()
    if (!node) return
    node.setAttribute('role', 'img')
    node.setAttribute('aria-label', t('lesson.diagram.label', { title: block.title }))
    // Fill the card up to the natural viewBox width, and never grow taller than the card allows.
    const box = (node.getAttribute('viewBox') ?? '').split(/\s+/).map(Number)
    const w = box[2]
    const h = box[3]
    if (Number.isFinite(w) && Number.isFinite(h) && w > 0 && h > 0) {
      node.style.width = `min(100%, ${w}px, ${(MAX_HEIGHT * w) / h}px)`
    }
    node.style.height = 'auto'
    node.style.maxHeight = `${MAX_HEIGHT}px`
    frame.append(node)
  })
</script>

{#if cleaned}
  <figure class="card" data-testid="diagram-card">
    <div class="frame" bind:this={holder}></div>
    <figcaption>{block.title}</figcaption>
  </figure>
{:else}
  <figure class="card" data-testid="diagram-card">
    <p class="failed-line">
      <Icon name="circle-alert" />
      <span>{t('lesson.diagram.failed')}</span>
    </p>
    <figcaption>{block.title}</figcaption>
  </figure>
{/if}

<style>
  .card {
    margin: 0;
    display: grid;
    gap: var(--space-2);
    padding: var(--space-4);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: var(--text);
  }

  .frame {
    display: flex;
    justify-content: center;
    align-items: center;
    min-width: 0;
    /* Models are asked to draw with currentColor, so a drawing follows the theme. */
    background: var(--surface);
    color: var(--text);
  }

  .frame :global(svg) {
    display: block;
    max-width: 100%;
    max-height: 440px;
    height: auto;
    /* Shapes and text without a colour would be black on the dark theme. */
    fill: currentColor;
  }

  .frame :global(svg text),
  .frame :global(svg tspan) {
    font-family: var(--font-sans);
  }

  figcaption {
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
  }

  .failed-line {
    margin: 0;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-nav);
    line-height: 1.4;
  }

  .failed-line :global(.icon) {
    flex: none;
  }
</style>
