<script module lang="ts">
  // One counter for the page: every card gets a prefix of its own, so marker names stay apart.
  let serial = 0
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import { t } from '../../../lib/i18n'
  import Icon from '../../../lib/icons/Icon.svelte'
  import { Button } from '../../../lib/ui'
  import { formatViewBox, lintSvg } from './lint'
  import type { RedrawControls } from './redraw.svelte'
  import RedrawMenu from './RedrawMenu.svelte'
  import { cleanSvg } from './svg'
  import type { SvgBlock } from './scene'

  interface Props {
    block: SvgBlock
    redraw?: RedrawControls
    streaming?: boolean
  }

  let { block, redraw, streaming = false }: Props = $props()

  const prefix = `diagram-${++serial}-`
  const MAX_HEIGHT = 440

  let holder: HTMLDivElement | undefined = $state()
  let mountedSvg: SVGSVGElement | null = $state(null)
  let lint = $state({ overlap: false, small: false })
  // The text itself: another state of the redraw must not build the drawing again.
  const source = $derived(block.svg)
  const title = $derived(block.title)
  let cleaned = $derived(cleanSvg(source, prefix))

  function sizeSvg(node: SVGSVGElement, w: number, h: number) {
    if (Number.isFinite(w) && Number.isFinite(h) && w > 0 && h > 0) {
      node.style.width = `min(100%, ${w}px, ${(MAX_HEIGHT * w) / h}px)`
    }
    node.style.height = 'auto'
    node.style.maxHeight = `${MAX_HEIGHT}px`
  }

  $effect(() => {
    const frame = holder
    const node = cleaned
    if (!frame) return
    frame.replaceChildren()
    mountedSvg = null
    if (!node) return
    node.setAttribute('role', 'img')
    node.setAttribute('aria-label', t('lesson.diagram.label', { title }))
    // Fill the card up to the natural viewBox width, and never grow taller than the card allows.
    const box = (node.getAttribute('viewBox') ?? '').split(/\s+/).map(Number)
    sizeSvg(node, box[2], box[3])
    frame.append(node)
    mountedSvg = node
  })

  // Measure after fonts and one frame once the reply is no longer streaming.
  $effect(() => {
    const node = mountedSvg
    lint = { overlap: false, small: false }
    if (!node || streaming) return
    const ac = new AbortController()
    void lintSvg(node, ac.signal).then(async (first) => {
      if (ac.signal.aborted) return
      let res = first
      if (first.viewBox) {
        node.setAttribute('viewBox', formatViewBox(first.viewBox))
        sizeSvg(node, first.viewBox.width, first.viewBox.height)
        // The drawing has another size now: how small its text is shows only here.
        res = await lintSvg(node, ac.signal)
        if (ac.signal.aborted) return
      }
      lint = { overlap: res.overlap, small: res.small }
    })
    return () => ac.abort()
  })

  /** The button goes away while the drawing is made: the keyboard moves on to Stop. */
  function again(e: MouseEvent) {
    const card = (e.currentTarget as HTMLElement).closest('figure')
    redraw?.onredraw('hard_to_read')
    void tick().then(() => card?.querySelector<HTMLElement>('[data-testid=redraw-stop]')?.focus({ preventScroll: true }))
  }

  const lintLine = $derived([lint.overlap ? t('lesson.visual.overlap') : '', lint.small ? t('lesson.visual.small') : ''].filter(Boolean).join(' '))
</script>

{#if cleaned}
  <figure class="card" data-testid="diagram-card">
    <div class="frame" bind:this={holder}></div>
    <figcaption class="under">
      <div class="cap">
        <span class="title">{block.title}</span>
        {#if redraw}<RedrawMenu controls={redraw} />{/if}
      </div>
      {#if lintLine && redraw?.canRedraw && redraw.state !== 'busy'}
        <div class="lint-row" data-testid="diagram-lint">
          <span class="lint-text">{lintLine}</span>
          <Button variant="quiet" size="sm" data-testid="diagram-lint-redraw" onclick={again}>{t('lesson.visual.again')}</Button>
        </div>
      {/if}
      {#if redraw?.state === 'failed'}
        <p class="redraw-failed" role="status" data-testid="redraw-failed">{t('lesson.redraw.failed')}</p>
      {/if}
    </figcaption>
  </figure>
{:else}
  <figure class="card" data-testid="diagram-card">
    <p class="failed-line">
      <Icon name="circle-alert" />
      <span>{t('lesson.diagram.failed')}</span>
    </p>
    <figcaption class="under">
      <div class="cap">
        <span class="title">{block.title}</span>
        {#if redraw}<RedrawMenu controls={redraw} />{/if}
      </div>
      {#if redraw?.state === 'failed'}
        <p class="redraw-failed" role="status" data-testid="redraw-failed">{t('lesson.redraw.failed')}</p>
      {/if}
    </figcaption>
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

  @media (hover: hover) {
    .card:hover :global(.redraw-trigger),
    .card:focus-within :global(.redraw-trigger) {
      opacity: 1;
    }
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

  .under {
    display: grid;
    gap: var(--space-2);
    min-width: 0;
  }

  .cap {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
  }

  .title {
    min-width: 0;
    flex: 1;
    overflow-wrap: anywhere;
  }

  .lint-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
  }

  .lint-text {
    min-width: 0;
  }

  .redraw-failed {
    margin: 0;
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
