<script lang="ts">
  import type { ModelId } from './strip'
  import { ornamentFrame } from '../../lib/ui/frames'
  import { prefersReducedMotion } from '../../lib/ui/motion'
  import { phaseAt, REST } from './rest'

  let { id, playing }: { id: ModelId; playing: boolean } = $props()
  let phase = $state(1)
  let awake = $state(true)
  let seen = $state(true)
  $effect(() => {
    if (!playing) awake = true
  })
  $effect(() => {
    if (!playing || !awake || !seen || prefersReducedMotion()) return
    const start = performance.now()
    let frame = ornamentFrame(draw)
    function draw(now: number) {
      phase = phaseAt(now - start)
      if (now - start < REST) frame = ornamentFrame(draw)
      else awake = false
    }
    return () => cancelAnimationFrame(frame)
  })

  /** Scrolled out of sight, nothing runs. */
  function watch(node: SVGSVGElement) {
    const observer = new IntersectionObserver((entries) => (seen = entries.at(-1)!.isIntersecting))
    observer.observe(node)
    return () => observer.disconnect()
  }

  const wave = (x: number) => 64 - 38 * Math.sin(x)
  const y = $derived(wave(phase))
  const x = $derived(51 + 38 * Math.cos(phase))
  const shift = $derived(28 * Math.sin(phase))
  const slope = $derived(0.9 + 0.45 * Math.sin(phase))
  const level = $derived(54 + shift)
  const points = $derived(Array.from({ length: 151 }, (_, i) => `${90 + i},${wave(phase - i / 15)}`).join(' '))
  const circuit = 'M34 38V24H202V104H34V64'
</script>

<!-- At rest it waits for the pointer: whoever moves it is looking at the window again. -->
<svelte:window onpointermove={() => (awake = true)} />

<svg viewBox="0 0 240 128" aria-hidden="true" {@attach watch}>
  {#if id === 'sine' || id === 'harmonic'}
    {#if id === 'sine'}
      <circle class="axis" cx="51" cy="64" r="38" />
      <path class="axis" d="M13 64h76M51 26v76" />
      <path class="gold" d="M51 64L{x} {y}V64" />
      <circle class="dot gold" cx={x} cy={y} r="3" />
    {:else}
      <path class="axis" d="M30 7h42" />
      <polyline class="axis" points={Array.from({ length: 17 }, (_, i) => `${i === 0 || i === 16 ? 51 : i%2 ? 43 : 59},${7 + i*(y-15)/16}`).join(' ')} />
      <rect class="dot" x="43" y={y-8} width="16" height="16" rx="2" />
    {/if}
    <path class="axis" stroke-dasharray="3 4" d="M{id === 'sine' ? x : 59} {y}H90" />
    <polyline points={points} />
    <circle class="dot" cx="90" cy={y} r="3" />
  {:else if id === 'parabola' || id === 'slope'}
    {#each Array(12) as _, i}
      <path class="grid" d="M{i*20} 0v128M0 {i*20+4}h240" />
    {/each}
    <path class="axis" d="M120 0v128M0 64h240" />
    {#if id === 'parabola'}
      <path class="axis" stroke-dasharray="3 4" d="M66 -8Q120 212 174 -8" />
      <path d="M{66+shift} -8q54 220 108 0" />
      <path class="gold" d="M120 102h{shift}" />
      <circle class="dot gold" cx={120+shift} cy="102" r="3" />
    {:else}
      <path d="M0 {64+120*slope}L240 {64-120*slope}" />
      <path class="gold" d="M120 64h34v{-34*slope}" />
      <circle class="dot" cx="154" cy={64-34*slope} r="3" />
    {/if}
  {:else if id === 'solids'}
    <ellipse cx="120" cy="105" rx="41" ry="11" />
    {#each Array(11) as _, i}
      <path opacity="0.5" d="M120 14L{120+41*Math.sin(i*Math.PI/5.5)} {105+11*Math.cos(i*Math.PI/5.5)}" />
    {/each}
    <ellipse class="gold dot" cx="120" cy={14+level} rx={level*41/91} ry={level*11/91} fill-opacity=".4" />
  {:else if id === 'ohm'}
    <path class="axis" d={circuit} />
    <path stroke-width="5" stroke-dasharray="1 38" stroke-dashoffset={-phase*25} d={circuit} />
    <path class="red" d="M18 45h32M25 57h18M34 38v7m0 12v7" />
    <path class="gold" d="M92 24l4 -8 8 16 8 -16 8 16 8 -16 8 16 8 -16 4 8" />
  {:else if id === 'binary-search'}
    {#each Array(16) as _, i}
      <rect class="dot" opacity={i === Math.floor(phase*4)%16 ? 1 : 0.48} x={12+i*13.6} y={105-i*5} width="10" height={10+i*5} rx="2" />
    {/each}
  {:else}
    {#each Array(128) as _, i}
      <rect class="dot" opacity={i < 2**(Math.floor(phase*2+3)%8) ? 1 : 0.12} x={26+i%16*12} y={17+Math.floor(i/16)*12} width="9" height="9" rx="2" />
    {/each}
  {/if}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linejoin: round;
    stroke-linecap: round;
    border-bottom: var(--border) solid var(--line);
  }
  .axis { color: var(--text-muted); stroke-width: 1; }
  .grid { color: var(--line); stroke-width: 1; }
  .gold { color: var(--flare); }
  .red { color: var(--subject-languages); }
  .dot { fill: currentColor; stroke: none; }
</style>
