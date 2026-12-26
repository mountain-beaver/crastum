<script lang="ts">
  // A matrix in the corner of the stage, each column in the colour of its arrow.
  import { short } from '../kit/format'
  import type { Matrix } from '../vectors/plane'

  let { m, label, end = false }: { m: Matrix; label: string; /** In the right corner, where the left one holds something. */ end?: boolean } = $props()
</script>

<div class="matrix" class:end aria-hidden="true">
  <span class="name">{label}</span>
  <div class="cells">
    <span class="one">{short(m.i[0], 1)}</span>
    <span class="two">{short(m.j[0], 1)}</span>
    <span class="one">{short(m.i[1], 1)}</span>
    <span class="two">{short(m.j[1], 1)}</span>
  </div>
</div>

<style>
  .matrix {
    position: absolute;
    top: var(--space-6);
    left: 64px;
    z-index: 1;
    pointer-events: none;
  }

  .end {
    right: var(--space-6);
    left: auto;
    text-align: right;
  }

  .name {
    display: block;
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .cells {
    position: relative;
    display: inline-grid;
    grid-template-columns: repeat(2, minmax(2.2em, auto));
    gap: 0 var(--space-3);
    margin-top: var(--space-1);
    padding: var(--space-1) var(--space-3);
    font-size: 24px;
    font-weight: var(--weight-medium);
    line-height: 1.3;
    font-variant-numeric: tabular-nums;
    text-align: center;
  }

  /* The two brackets. */
  .cells::before,
  .cells::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    width: 8px;
    border: 2px solid var(--text-muted);
  }

  .cells::before {
    left: 0;
    border-right: 0;
  }

  .cells::after {
    right: 0;
    border-left: 0;
  }

  .one {
    color: var(--link-1);
  }

  .two {
    color: var(--link-2);
  }

  @media (max-width: 1099px) {
    .matrix {
      top: var(--space-2);
      left: 48px;
    }

    .end {
      right: var(--page-gutter);
      left: auto;
    }

    .cells {
      font-size: 17px;
    }
  }
</style>
