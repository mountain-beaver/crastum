<script lang="ts">
  // One value of a diagram: its name above, the number below.
  interface Props {
    x: number
    y: number
    name: string
    value: string
    width?: number
    /** A knob: the learner's to turn. */
    knob?: boolean
    /** Set apart: just changed. */
    lit?: boolean
  }

  let { x, y, name, value, width = 42, knob = false, lit = false }: Props = $props()
</script>

<g class:knob class:lit transform="translate({x} {y})" aria-hidden="true">
  <rect x={-width / 2} y="-20" {width} height="40" rx="8" />
  <text class="name" y="-5">{name}</text>
  <text class="value" class:long={value.length > 4} y="14">{value}</text>
</g>

<style>
  rect {
    fill: var(--surface-raised);
    stroke: var(--line-strong);
    stroke-width: 1;
  }

  text {
    fill: var(--text-strong);
    text-anchor: middle;
    font-variant-numeric: tabular-nums;
    text-rendering: geometricPrecision;
  }

  .name {
    fill: var(--text-muted);
    font-size: 13px;
  }

  .value {
    font-size: 16px;
    font-weight: var(--weight-medium);
  }

  /* A value moved by a thousandth. */
  .long {
    font-size: 14px;
  }

  .knob rect {
    stroke: var(--link-1);
  }

  .knob .name {
    fill: var(--link-1);
  }

  .lit rect {
    stroke-width: 2.5;
  }
</style>
