<script lang="ts" module>
  import type { IconName } from '../icons/icons'

  /** One node of a layered graph, placed by the core (`layer`, `order`). */
  export interface LayerNode {
    id: string
    layer: number
    order: number
    /** Visible name. */
    label: string
    /** Accessible name: the label and its state in words. */
    aria: string
    /** State class: picks the outline, fill and glyph colour from tokens. */
    tone: string
    glyph: IconName
    /** One quiet line under the label (the state in words). */
    sub?: string
    /** Drawn weaker (dashed outline): fading evidence. */
    dim?: boolean
    /** The node to work on now: emphasised. */
    current?: boolean
    /** Extra attributes for tests and styling (data-*). */
    attrs?: Record<string, string>
  }

  export interface LayerLink {
    from: string
    to: string
    met: boolean
  }
</script>

<script lang="ts">
  // A graph laid out in the core's topological layers: one row per layer, top to bottom,
  // nodes in the core's order within a row, links drawn from a node to the nodes that build on
  // it. Nodes are buttons with one tab stop (roving tabindex): arrows move within a row and
  // between rows, Home and End jump to the ends, Enter or Space activates. Every node names its
  // state in words, so the picture is never the only way in.
  import Icon from '../icons/Icon.svelte'

  interface Props {
    nodes: LayerNode[]
    links: LayerLink[]
    /** Accessible name of the group. */
    label: string
    /** Keyboard hint, read with the group. */
    hint: string
    /** The node shown as chosen (aria-current). */
    selected?: string | null
    onactivate?: (id: string) => void
    onfocusnode?: (id: string) => void
    testid?: string
    nodeTestid?: string
  }

  let { nodes, links, label, hint, selected = null, onactivate, onfocusnode, testid = 'layer-graph', nodeTestid = 'graph-node' }: Props = $props()
  const uid = $props.id()

  /** Rows of nodes, by layer, each in the core's order. */
  const rows = $derived.by(() => {
    const by = new Map<number, LayerNode[]>()
    for (const n of nodes) by.set(n.layer, [...(by.get(n.layer) ?? []), n])
    return [...by.entries()].sort((a, b) => a[0] - b[0]).map(([, r]) => r.sort((a, b) => a.order - b.order || a.id.localeCompare(b.id)))
  })
  const widest = $derived(Math.max(1, ...rows.map((r) => r.length)))

  let focused: string | null = $state(null)
  const tabStop = $derived(nodes.some((n) => n.id === focused) ? focused : nodes.some((n) => n.id === selected) ? selected : (rows[0]?.[0]?.id ?? null))

  let box: HTMLDivElement | undefined = $state()
  const buttons: Record<string, HTMLButtonElement> = $state({})
  let paths: { d: string; met: boolean; key: string }[] = $state([])
  let size = $state({ w: 0, h: 0 })

  /** Link paths from the laid-out buttons: bottom centre of a node to top centre of the next. */
  function measure() {
    if (!box) return
    const b = box.getBoundingClientRect()
    size = { w: b.width, h: b.height }
    const out: typeof paths = []
    for (const l of links) {
      const a = buttons[l.from]?.getBoundingClientRect()
      const z = buttons[l.to]?.getBoundingClientRect()
      if (!a || !z) continue
      const x1 = a.left + a.width / 2 - b.left
      const y1 = a.bottom - b.top
      const x2 = z.left + z.width / 2 - b.left
      const y2 = z.top - b.top - 4
      const my = (y1 + y2) / 2
      out.push({ key: `${l.from}>${l.to}`, met: l.met, d: `M${x1},${y1} C${x1},${my} ${x2},${my} ${x2},${y2}` })
    }
    paths = out
  }

  $effect(() => {
    void nodes
    void links
    if (!box) return
    const ro = new ResizeObserver(() => measure())
    ro.observe(box)
    queueMicrotask(measure)
    return () => ro.disconnect()
  })

  function move(id: string) {
    focused = id
    buttons[id]?.focus()
    onfocusnode?.(id)
  }

  function onkeydown(e: KeyboardEvent, n: LayerNode) {
    // Browser and system shortcuts (Alt+Left is Back, Ctrl+Home the top of the page) are not ours.
    if (e.altKey || e.ctrlKey || e.metaKey) return
    const r = rows.findIndex((row) => row.some((x) => x.id === n.id))
    const row = rows[r]
    const i = row.findIndex((x) => x.id === n.id)
    /** The node of another row nearest in relative position. */
    const near = (other: LayerNode[] | undefined) => {
      if (!other?.length) return null
      const at = row.length > 1 ? i / (row.length - 1) : 0.5
      return other[Math.round(at * (other.length - 1))]
    }
    let to: LayerNode | null = null
    if (e.key === 'ArrowRight') to = row[i + 1] ?? rows[r + 1]?.[0] ?? null
    else if (e.key === 'ArrowLeft') to = row[i - 1] ?? rows[r - 1]?.at(-1) ?? null
    else if (e.key === 'ArrowDown') to = near(rows[r + 1])
    else if (e.key === 'ArrowUp') to = near(rows[r - 1])
    else if (e.key === 'Home') to = rows[0]?.[0] ?? null
    else if (e.key === 'End') to = rows.at(-1)?.at(-1) ?? null
    else return
    e.preventDefault()
    if (to) move(to.id)
  }
</script>

<div class="graph" role="group" aria-label={label} aria-describedby="{uid}-hint" data-testid={testid} bind:this={box} style:--cols={widest}>
  <p class="sr-only" id="{uid}-hint">{hint}</p>
  <svg class="links" width={size.w} height={size.h} aria-hidden="true">
    <defs>
      <marker id="{uid}-arrow" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
        <path d="M0,0 L8,4 L0,8 z" class="head" />
      </marker>
    </defs>
    {#each paths as p (p.key)}
      <path d={p.d} class="link" class:met={p.met} marker-end="url(#{uid}-arrow)" data-testid="graph-link" data-met={p.met} />
    {/each}
  </svg>
  {#each rows as row, r (r)}
    <div class="row" style:--cols={Math.min(widest, Math.max(2, row.length))}>
      {#each row as n (n.id)}
        <button
          type="button"
          class="node {n.tone}"
          class:dim={n.dim}
          class:current={n.current}
          class:chosen={n.id === selected}
          bind:this={buttons[n.id]}
          tabindex={n.id === tabStop ? 0 : -1}
          aria-label={n.aria}
          aria-current={n.id === selected ? 'true' : undefined}
          data-testid={nodeTestid}
          data-id={n.id}
          {...n.attrs}
          onclick={() => {
            focused = n.id
            onactivate?.(n.id)
          }}
          onfocus={() => {
            focused = n.id
            onfocusnode?.(n.id)
          }}
          onkeydown={(e) => onkeydown(e, n)}
        >
          <span class="glyph" aria-hidden="true"><Icon name={n.glyph} /></span>
          <span class="text" aria-hidden="true">
            <span class="label">{n.label}</span>
            {#if n.sub}<span class="sub">{n.sub}</span>{/if}
          </span>
        </button>
      {/each}
    </div>
  {/each}
</div>

<style>
  .graph {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--space-7);
    padding: var(--space-4) 0;
  }

  .links {
    position: absolute;
    inset: 0;
    overflow: visible;
    pointer-events: none;
  }

  .link {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
    stroke-dasharray: 4 4;
  }

  .link.met {
    stroke: var(--text-muted);
    stroke-dasharray: none;
  }

  .head {
    fill: var(--text-muted);
  }

  .row {
    position: relative;
    display: flex;
    justify-content: center;
    gap: var(--space-3);
  }

  .node {
    --tone: var(--map-unknown);
    display: flex;
    /* A narrow node puts its glyph above the words. */
    flex-wrap: wrap;
    align-content: flex-start;
    align-items: flex-start;
    gap: var(--space-1) var(--space-2);
    width: calc((100% - (var(--cols) - 1) * var(--space-3)) / var(--cols));
    max-width: 200px;
    min-height: 52px;
    padding: var(--space-2) var(--space-3);
    border: var(--border) solid var(--tone);
    border-radius: var(--radius-md);
    background: var(--surface);
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      box-shadow var(--dur-fast) var(--ease-out);
  }

  @media (hover: hover) {
    .node:hover {
      background: var(--hover);
    }
  }

  .node.dim {
    border-style: dashed;
  }

  .node.chosen {
    background: var(--selected);
    box-shadow: 0 0 0 1px var(--tone);
  }

  /* The next step. */
  .node.current {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .node.current:focus-visible {
    outline-color: var(--focus-ring);
    outline-offset: 4px;
  }

  .glyph {
    display: grid;
    flex: none;
    place-items: center;
    margin-top: 1px;
    color: var(--tone);
  }

  .text {
    display: flex;
    flex: 1 1 76px;
    flex-direction: column;
    min-width: 0;
  }

  .label {
    color: var(--text-strong);
    font-size: var(--text-small);
    line-height: var(--leading-tight);
    hyphens: auto;
    overflow-wrap: anywhere;
  }

  .sub {
    color: var(--text-muted);
    font-size: var(--text-tiny);
    overflow-wrap: anywhere;
  }

  /* Knowledge map categories (D-63): outline and glyph colour; a delayed transfer is filled. */
  .node.cat-delayed_transfer {
    --tone: var(--map-transfer);
    background: var(--map-transfer-bg);
  }
  .node.cat-first_try {
    --tone: var(--map-first);
  }
  .node.cat-after_retries {
    --tone: var(--map-retries);
  }
  .node.cat-assisted {
    --tone: var(--map-assisted);
  }
  .node.cat-not_yet {
    --tone: var(--map-not-yet);
  }
  .node.cat-unknown {
    --tone: var(--map-unknown);
    border-style: dashed;
  }

  @media (max-width: 649px) {
    .graph {
      gap: var(--space-6);
    }

    .row {
      gap: var(--space-2);
    }

    .node {
      width: calc((100% - (var(--cols) - 1) * var(--space-2)) / var(--cols));
      padding: var(--space-2);
    }
  }
</style>
