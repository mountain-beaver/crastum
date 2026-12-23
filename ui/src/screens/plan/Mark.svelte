<script lang="ts">
  // One task's square: the evidence category as colour and glyph, a ring on the next step.
  import type { MapCategory } from '../../lib/bridge/wire'
  import { Icon, tooltip } from '../../lib/ui'
  import { GLYPH } from './map.svelte'

  interface Props {
    category: MapCategory
    weak?: boolean
    next?: boolean
    task?: string
    /** Accessible name and tooltip; without it the square is decoration. */
    label?: string
  }

  let { category, weak = false, next = false, task, label }: Props = $props()
</script>

<span
  class="mark cat-{category}"
  class:weak
  class:next
  role={label ? 'img' : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : 'true'}
  data-category={category}
  data-task={task}
  data-next={next ? 'true' : undefined}
  {@attach label ? tooltip(label) : undefined}
>
  <Icon name={GLYPH[category]} />
</span>

<style>
  .mark {
    --tone: var(--map-unknown);
    display: inline-grid;
    flex: none;
    place-items: center;
    width: 20px;
    height: 20px;
    border: var(--border) solid var(--tone);
    border-radius: var(--radius-sm);
    color: var(--tone);
  }

  .mark :global(.icon) {
    width: 12px;
    height: 12px;
  }

  .cat-delayed_transfer {
    --tone: var(--map-transfer);
    background: var(--map-transfer-bg);
  }
  .cat-first_try {
    --tone: var(--map-first);
  }
  .cat-after_retries {
    --tone: var(--map-retries);
  }
  .cat-assisted {
    --tone: var(--map-assisted);
  }
  .cat-not_yet {
    --tone: var(--map-not-yet);
  }
  .cat-unknown {
    border-style: dashed;
  }

  .weak {
    border-style: dotted;
  }

  .next {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
