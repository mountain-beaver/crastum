// What the number lines show in each scene: for every quantity its rule, where it stands, how
// long its step is and by which factor its link multiplies. Pure.
import { short } from '../kit/format'
import type { Tone } from '../kit/tone'
import { INNER, SMALL } from './math'
import type { ChainModel } from './model.svelte'

export interface Row {
  /** The letter of the quantity. */
  name: string
  /** "u = 3x + 1 = 4": the rule and where the quantity stands. */
  rule: string
  at: number
  step: number
  tone: Tone
  /** How the link into this line multiplies; absent on the first one. */
  factor?: string
}

export interface Chain {
  rows: readonly Row[]
  /** Units across the drawing, the same on every line, and where on it the quantities stand. */
  span: number
  anchor: number
}

const times = (f: number) => `× ${short(f)}`
/** "2x", or "x" for a factor of 1, "−x" for −1. */
const scaled = (f: number, of: string) => (f === 1 ? of : f === -1 ? `−${of}` : `${short(f)}${of}`)

function linear(names: readonly string[], factors: readonly number[], dx: number): Row[] {
  const rows: Row[] = [{ name: names[0], rule: `${names[0]} = 1`, at: 1, step: dx, tone: 1 }]
  factors.forEach((f, i) => {
    const before = rows[i]
    const name = names[i + 1]
    const at = before.at * f
    rows.push({
      name,
      rule: `${name} = ${scaled(f, names[i])} = ${short(at, 2)}`,
      at,
      step: before.step * f,
      tone: i === factors.length - 1 ? 3 : 2,
      factor: times(f),
    })
  })
  return rows
}

export function chainOf(model: ChainModel): Chain {
  if (model.scene === 'rates') return { rows: linear(['x', 'u', 'y'], [model.a, model.b], model.dx), span: 5, anchor: 0.1 }
  if (model.scene === 'longer') return { rows: linear(['x', 'u', 'v', 'y'], model.links, SMALL), span: 6, anchor: 0.5 }
  const { x, u } = model
  return {
    rows: [
      { name: 'x', rule: `x = ${short(x, 1)}`, at: x, step: SMALL, tone: 1 },
      { name: 'u', rule: `u = ${INNER}x + 1 = ${short(u, 1)}`, at: u, step: model.du, tone: 2, factor: times(INNER) },
      { name: 'y', rule: `y = u² = ${short(u * u, 2)}`, at: u * u, step: model.dy, tone: 3, factor: `× 2u = ${short(model.outerFactor, 1)}` },
    ],
    span: 5,
    anchor: 0.1,
  }
}
