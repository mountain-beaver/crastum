<script lang="ts">
  import 'katex/dist/katex.min.css'
  import { onDestroy } from 'svelte'
  import { t } from '../i18n'
  import { patchBlocks, rememberDrawn, renderRichText } from './rich-text'
  import { toast } from './toast.svelte'

  interface Props {
    /** Untrusted Markdown. */
    text: string
    /** More text is on its way: open blocks are closed for display. */
    streaming?: boolean
    testid?: string
  }

  let { text, streaming = false, testid = 'rich-text' }: Props = $props()

  let host: HTMLDivElement | undefined = $state()
  /** The top-level nodes on the page now. */
  let blocks: Node[] = []
  let frame = 0
  const copyTimers = new WeakMap<HTMLButtonElement, ReturnType<typeof setTimeout>>()

  /** A long reply with many formulas costs more than a frame: it is then drawn less often. */
  let nextAt = 0

  function render(value: string, isStreaming: boolean) {
    if (!host) return
    const started = performance.now()
    blocks = patchBlocks(host, blocks, renderRichText(value, { streaming: isStreaming }))
    const now = performance.now()
    nextAt = now + (now - started) * 3
  }

  function drawSoon() {
    frame = requestAnimationFrame((now) => {
      frame = 0
      if (now < nextAt) drawSoon()
      else render(text, true)
    })
  }

  /** Code and formulas wider than the reply scroll sideways: the keyboard must reach them too. */
  function reachScrollers() {
    for (const el of host?.querySelectorAll<HTMLElement>('.code pre, .math-display') ?? []) {
      if (el.scrollWidth > el.clientWidth) el.tabIndex = 0
    }
  }

  // While streaming at most one drawing per frame; the last one always happens.
  $effect(() => {
    const value = text
    if (streaming) {
      if (!frame) drawSoon()
      return
    }
    cancelAnimationFrame(frame)
    frame = 0
    render(value, false)
    reachScrollers()
  })

  onDestroy(() => {
    cancelAnimationFrame(frame)
  })

  function onCopyClick(event: MouseEvent) {
    const target = event.target
    if (!(target instanceof Element)) return
    const button = target.closest('button.copy')
    if (!(button instanceof HTMLButtonElement) || !host?.contains(button)) return
    const code = button.closest('.code')?.querySelector('pre code, pre')
    const value = code?.textContent ?? ''
    const clipboard = navigator.clipboard
    if (!clipboard) {
      toast.show(t('lesson.rich.copyFailed'), { tone: 'alert' })
      return
    }
    Promise.resolve()
      .then(() => clipboard.writeText(value))
      .then(
        () => {
          if (host) rememberDrawn(host, button)
          button.textContent = t('lesson.rich.copied')
          const pending = copyTimers.get(button)
          if (pending) clearTimeout(pending)
          copyTimers.set(
            button,
            setTimeout(() => {
              copyTimers.delete(button)
              if (button.isConnected) button.textContent = t('lesson.rich.copyCode')
            }, 2000),
          )
        },
        () => {
          toast.show(t('lesson.rich.copyFailed'), { tone: 'alert' })
        },
      )
  }

  $effect(() => {
    const el = host
    if (!el) return
    el.addEventListener('click', onCopyClick)
    return () => el.removeEventListener('click', onCopyClick)
  })
</script>

<div class="rich" bind:this={host} data-testid={testid} aria-busy={streaming}></div>

<style>
  /* A formula can shift its parts anywhere: nothing of a reply is drawn or clicked outside it.
     The padding keeps the focus rings inside. */
  .rich {
    contain: paint;
    margin: -4px;
    padding: 4px;
    min-width: 0;
    color: var(--text);
    font-size: var(--text-reading);
    line-height: var(--leading-reading);
    overflow-wrap: anywhere;
  }

  .rich > :global(* + *) {
    margin-top: 0.75em;
  }

  .rich :global(li > p + p),
  .rich :global(blockquote > p + p) {
    margin-top: 0.5em;
  }

  .rich :global(h2) {
    font-size: 1.2em;
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-h2);
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  .rich :global(h3) {
    font-size: 1.08em;
    line-height: var(--leading-tight);
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  .rich :global(h4) {
    font-size: 1em;
    line-height: var(--leading-tight);
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  .rich :global(strong) {
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  .rich :global(a) {
    color: var(--accent-text);
    text-decoration: underline;
    text-underline-offset: 0.15em;
  }

  .rich :global(blockquote) {
    padding-left: var(--space-3);
    border-left: 2px solid var(--line-strong);
    color: var(--text-muted);
  }

  .rich :global(hr) {
    border: 0;
    border-top: var(--border) solid var(--line);
  }

  .rich :global(ul) {
    list-style: disc;
    padding-left: 1.4em;
  }

  .rich :global(ol) {
    list-style: decimal;
    padding-left: 1.5em;
  }

  .rich :global(ul ul) {
    list-style: circle;
  }

  .rich :global(li > ul),
  .rich :global(li > ol) {
    margin-top: 0.3em;
  }

  .rich :global(li + li) {
    margin-top: 0.25em;
  }

  .rich :global(li)::marker {
    color: var(--text-muted);
  }

  .rich :global(code) {
    padding: 0.12em 0.35em;
    border-radius: var(--radius-xs);
    background: var(--surface-sunken);
    font-family: var(--font-mono);
    font-size: 0.9em;
  }

  .rich :global(pre code) {
    padding: 0;
    border-radius: 0;
    background: transparent;
    font-size: inherit;
  }

  .rich :global(.code) {
    overflow: hidden;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface-sunken);
  }

  .rich :global(.code-head) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: 6px 8px 6px 12px;
    border-bottom: var(--border) solid var(--line);
  }

  .rich :global(.code-lang) {
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rich :global(.code pre) {
    margin: 0;
    padding: 12px;
    overflow-x: auto;
    background: transparent;
    font-family: var(--font-mono);
    font-size: 0.9em;
    line-height: 1.55;
    tab-size: 2;
  }

  .rich :global(.copy) {
    flex: none;
    min-height: var(--control-h-sm);
    padding: 0 10px;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-meta);
    line-height: 1.2;
    cursor: pointer;
    transition: transform var(--dur-fast) var(--ease-out);
  }

  .rich :global(.copy):active {
    transform: scale(0.98);
  }

  @media (hover: hover) {
    .rich :global(.copy):hover {
      border-color: var(--control-border-strong);
      background: var(--hover);
      color: var(--text);
    }

    .rich :global(a):hover {
      text-decoration-thickness: 2px;
    }
  }

  @media (pointer: coarse) {
    .rich :global(.copy) {
      min-height: var(--hit);
    }
  }

  .rich :global(.table-scroll) {
    max-width: 100%;
    overflow-x: auto;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
  }

  .rich :global(table) {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }

  .rich :global(th),
  .rich :global(td) {
    padding: 6px 12px;
    border-bottom: var(--border) solid var(--line);
    text-align: start;
    vertical-align: top;
  }

  .rich :global(th[align='center']),
  .rich :global(td[align='center']) {
    text-align: center;
  }

  .rich :global(th[align='right']),
  .rich :global(td[align='right']) {
    text-align: end;
  }

  .rich :global(th[align='left']),
  .rich :global(td[align='left']) {
    text-align: start;
  }

  .rich :global(th) {
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  .rich :global(tbody tr:last-child td) {
    border-bottom: 0;
  }

  .rich :global(.katex) {
    /* KaTeX asks for 1.21em, meant for a serif text; next to Onest that shouts. */
    font-size: 1.08em;
    letter-spacing: normal;
    overflow-wrap: normal;
    word-break: normal;
  }

  .rich :global(.math-display) {
    display: block;
    min-width: 0;
    max-width: 100%;
    overflow-x: auto;
    overflow-y: hidden;
  }

  .rich :global(.math-display .katex-display) {
    margin: 0;
    padding: 0.15em 0;
  }
</style>
