<script lang="ts">
  // A slope under the value it belongs to; a question mark where the next one will stand.
  interface Props {
    x: number
    y: number
    /** Left out: the place is waiting. */
    value?: string
  }

  let { x, y, value }: Props = $props()
</script>

<g class:waiting={value === undefined} transform="translate({x} {y})" aria-hidden="true">
  {#if value === undefined}<rect x="-16" y="-11" width="32" height="22" rx="6" />{/if}
  <text y="5">{value ?? '?'}</text>
</g>

<style>
  text {
    fill: var(--link-2);
    stroke: var(--surface-sunken);
    stroke-width: 4;
    stroke-linejoin: round;
    paint-order: stroke;
    text-anchor: middle;
    font-size: 16px;
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
    text-rendering: geometricPrecision;
  }

  rect {
    fill: none;
    stroke: var(--link-2);
    stroke-width: 1.5;
    stroke-dasharray: 3 3;
  }
</style>
