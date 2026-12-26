<script lang="ts">
  import { Button } from '../../ui'
  import { short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import '../kit/kit.css'
  import Drawing, { type Dot, type Stroke } from './Drawing.svelte'
  import { CITY, joins, nameOf } from './math'
  import { END, FROM, SOUGHT, type GraphModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: GraphModel; words: Words } = $props()
  const count = (v: number) => short(v, 0)
  const city = $derived(model.scene === 'start' || model.scene === 'shape' || model.scene === 'odd')
  const searching = $derived(model.scene === 'rings' || model.scene === 'order')
  const walking = $derived(model.scene === 'start' || (model.scene === 'odd' && !model.building))
  /** Points of a list that are written out. */
  const SHOWN = 9
  const listed = (points: readonly number[]) => (points.length ? points.map(nameOf).join(' ') : words.emptyList)

  const big = $derived.by((): { label: string; value: string; tone: 1 | 2 } => {
    switch (model.scene) {
      case 'start':
        return { label: words.crossed, value: words.of(model.used.length, model.links.length), tone: 1 }
      case 'shape':
        return { label: words.lines, value: words.of(model.links.length, CITY.links.length), tone: 1 }
      case 'odd':
        return { label: words.oddPoints, value: count(model.odd), tone: 2 }
      case 'rings': {
        const steps = model.search.steps[SOUGHT]
        return { label: words.stepsTo(nameOf(SOUGHT)), value: steps === null ? words.unknown : count(steps), tone: 2 }
      }
      case 'order':
        return { label: words.taken, value: count(model.search.taken.length), tone: 1 }
      case 'length':
        return { label: words.minutes, value: count(model.time), tone: 2 }
    }
  })

  /** The waiting list, the order taken or the way, under the large number. */
  const lines = $derived.by(() => {
    if (searching) {
      // A long walk in circles keeps only the points near the end that is taken from.
      const waiting = model.search.list
      const kind = model.kind === 'queue' ? words.queue : words.stack
      const shown = waiting.length <= SHOWN ? listed(waiting) : model.kind === 'queue' ? `${listed(waiting.slice(0, SHOWN))} …` : `… ${listed(waiting.slice(-SHOWN))}`
      // Both lines keep their room before there is anything to write, so the drawing stays still.
      return { waits: words.list(kind, shown), way: model.search.taken.length ? words.takenList(listed(model.search.taken.slice(-SHOWN))) : '\u00a0' }
    }
    if (model.scene === 'length') return { waits: '', way: words.path(model.way.map(nameOf).join(' ')) }
    if (model.scene === 'odd') return { waits: '', way: `${words.crossed}: ${words.of(model.used.length, model.links.length)}` }
    return { waits: '', way: '' }
  })

  const message = $derived.by((): { text: string; bad?: boolean } => {
    if (model.note === 'no-bridge') return { text: words.noBridge, bad: true }
    if (model.note === 'no-road') return { text: words.noRoad, bad: true }
    if (model.note === 'too-many') return { text: words.tooMany, bad: true }
    if (model.note === 'none-here') return { text: words.noneHere, bad: true }
    if (model.note === 'not-next') return { text: words.notNext(model.kind), bad: true }
    if (model.note === 'circles') return { text: words.circles(nameOf(model.search.taken.at(-1)!)), bad: true }
    const picked = model.picked === null ? null : nameOf(model.picked)
    if (model.scene === 'shape') return { text: picked ? words.drawMore(picked) : model.links.length === CITY.links.length ? words.drawDone : words.drawHint }
    if (model.scene === 'rings') return { text: picked ? words.linkMore(picked) : words.linkHint }
    if (model.scene === 'order') return { text: model.search.list.length ? words.takeHint : words.allTaken }
    if (model.scene === 'length') return { text: model.way.at(-1) === END ? words.wayDone(model.time) : words.wayHint }
    if (!walking) return { text: picked ? words.linkMore(picked) : words.buildHint }
    if (model.walked) return { text: words.walkDone }
    if (model.stuck) return { text: words.walkStuck(model.used.length, model.links.length), bad: true }
    return { text: model.here === null ? words.walkStart : words.walkOn(nameOf(model.here)) }
  })

  const strokes = $derived.by((): Stroke[] => {
    const { from, taken } = model.search
    return model.links.map((link, i) => {
      if (searching) return { link, used: taken.some((p) => from[p] !== null && joins(link, p, from[p]!)) }
      if (model.scene === 'length') {
        const used = model.way.slice(1).some((p, k) => joins(link, p, model.way[k]))
        return { link, used, label: count(link.length!) }
      }
      const used = model.used.includes(i)
      // While the land is seen, its bridges carry the walk; the lines come as the land goes.
      return { link, used, faint: !used && model.scene === 'start' && model.land.value > 0.5 }
    })
  })

  const dots = $derived(
    model.net.points.map((point, i): Dot => {
      const aria = city ? words.point(nameOf(i), model.degrees[i]) : words.place(nameOf(i))
      const picked = model.picked === i ? ('picked' as const) : undefined
      if (city) {
        const shown = model.scene !== 'start' || model.guessed
        return { point, aria, badge: shown ? count(model.degrees[i]) : undefined, odd: model.degrees[i] % 2 === 1, look: picked ?? (walking && model.here === i ? 'here' : undefined) }
      }
      if (model.scene === 'length') return { point, aria, look: i === model.way.at(-1) ? 'here' : model.way.includes(i) ? 'used' : i === FROM || i === END ? 'picked' : undefined }
      const steps = model.search.steps[i]
      const look = picked ?? (model.search.taken.at(-1) === i ? 'here' : model.search.list.includes(i) ? 'waits' : model.search.taken.includes(i) ? 'used' : undefined)
      return { point, aria, badge: steps === null ? undefined : count(steps), look }
    }),
  )

  const said = $derived.by(() => {
    const links = model.links.map((l) => `${nameOf(l.a)} ${nameOf(l.b)}`)
    const about = links.length ? words.saidLinks(links.join(', ')) : words.noLinks
    return `${big.label}: ${big.value}. ${lines.waits} ${about}`
  })
  const label = $derived(model.scene === 'shape' ? words.drawLabel : model.scene === 'length' ? words.roadsLabel : searching ? words.netLabel : words.cityLabel)
  const decks = $derived(CITY.links.map((link, i) => ({ link, used: model.scene === 'start' && model.used.includes(i) })))
</script>

<div class="gr">
  <div class="head">
    <p class="big tone-{big.tone}"><span>{big.label}</span><strong>{big.value}</strong></p>
    <div class="lines">
      {#if lines.waits}<p class="waits">{lines.waits}</p>{/if}
      {#if lines.way}<p class="way">{lines.way}</p>{/if}
    </div>
  </div>
  <p class="message" class:bad={message.bad} role="status">{message.text}</p>
  <Drawing {label} {strokes} {dots} {decks} land={model.land.value} onpoint={(i) => model.tap(i)} />
  <div class="bar">
    {#if model.scene === 'start'}
      <Button onclick={() => model.restart()}>{words.restart}</Button>
    {:else if model.scene === 'shape'}
      <Button onclick={() => model.restore()}>{words.clear}</Button>
    {:else if model.scene === 'odd'}
      <Button variant={model.building ? 'primary' : 'secondary'} aria-pressed={model.building} onclick={() => model.build(!model.building)}>{words.build}</Button>
      <Button onclick={() => model.restart()}>{words.restart}</Button>
      <Button variant="ghost" onclick={() => model.restore()}>{words.restore}</Button>
    {:else if model.scene === 'rings'}
      <Button variant="primary" aria-disabled={model.over} onclick={() => model.step()}>{words.step}</Button>
      <Button aria-disabled={model.over} onclick={() => model.runAll()}>{words.runAll}</Button>
      <Button variant="ghost" onclick={() => model.restore()}>{words.restore}</Button>
    {:else if model.scene === 'order'}
      <span class="switch">
        <Button variant={model.kind === 'queue' ? 'primary' : 'secondary'} aria-pressed={model.kind === 'queue'} onclick={() => model.list('queue')}>{words.queue}</Button>
        <Button variant={model.kind === 'stack' ? 'primary' : 'secondary'} aria-pressed={model.kind === 'stack'} onclick={() => model.list('stack')}>{words.stack}</Button>
      </span>
      <Button onclick={() => model.remember(!model.marks)}>{words.marks(model.marks)}</Button>
      <Button variant="ghost" onclick={() => model.restart()}>{words.restart}</Button>
    {:else}
      <Button onclick={() => model.restart()}>{words.clear}</Button>
    {/if}
  </div>
</div>
<Spoken text={said} />

<style>
  .gr {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
    min-height: 0;
    padding: var(--space-6) var(--space-6) var(--space-5);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-2) var(--space-8);
  }

  .big {
    display: flex;
    flex-direction: column;
    min-width: 9em;
  }

  .big span,
  .lines p,
  .message {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .big strong {
    color: var(--tone);
    font-size: 34px;
    font-weight: var(--weight-medium);
    line-height: 1.15;
    letter-spacing: var(--tracking-heading);
    font-variant-numeric: tabular-nums;
  }

  .lines {
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding-bottom: 4px;
    font-variant-numeric: tabular-nums;
  }

  .lines .waits {
    color: var(--link-3);
    font-size: 16px;
    font-weight: var(--weight-medium);
  }

  .lines .way {
    color: var(--link-1);
  }

  .message {
    min-height: 2.8em;
    line-height: 1.4;
  }

  .message.bad {
    color: var(--danger);
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--control-h);
  }

  .switch {
    display: inline-flex;
    gap: 2px;
  }

  .bar :global(.btn[aria-disabled='true']) {
    opacity: 0.45;
    cursor: default;
  }

  @media (max-width: 1099px) {
    .gr {
      gap: var(--space-1);
      padding: var(--space-2) var(--page-gutter);
    }

    .head {
      flex-wrap: nowrap;
      align-items: center;
      gap: var(--space-3);
      min-height: 3em;
    }

    .lines p {
      line-height: 1.4;
    }

    .big {
      flex: none;
      flex-direction: row;
      align-items: baseline;
      gap: var(--space-2);
      min-width: 0;
    }

    .big strong {
      font-size: 22px;
      white-space: nowrap;
    }

    .lines .waits {
      font-size: var(--text-small);
    }

    .bar {
      gap: var(--space-1);
    }

    /* Four buttons stay in one line at 360 px. */
    .bar :global(.btn) {
      padding-inline: 6px;
    }
  }
</style>
