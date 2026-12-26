// Where the thousand dots stand: one crowd, then those who tested positive aside, then those who
// tested positive twice. Pure, no DOM.
import { PEOPLE, shuffled, type Counts } from './math'

export type Kind = 'found' | 'missed' | 'false' | 'clear'
export const KINDS: readonly Kind[] = ['found', 'missed', 'false', 'clear']

export interface Person {
  kind: Kind
  /** Places in the whole crowd, after one test, and after two: block and index inside it. */
  one: number
  two: readonly [block: number, at: number]
  three: readonly [block: number, at: number]
}

/** Every person of the crowd with the three places they can stand in. */
export function people(c: Counts, second: { found: number; false: number }): Person[] {
  const healthy = shuffled(PEOPLE - c.sick)
  const positive = c.found + c.false
  const twicePositive = second.found + second.false
  return Array.from({ length: PEOPLE }, (_, i): Person => {
    const sick = i < c.sick
    // The number of this person among those of the same condition: the positive ones come first.
    const n = sick ? i : i - c.sick
    const hit = sick ? n < c.found : n < c.false
    const kind: Kind = sick ? (hit ? 'found' : 'missed') : hit ? 'false' : 'clear'
    const one = sick ? i : c.sick + healthy[n]
    if (!hit) {
      const at = sick ? n - c.found : c.missed + n - c.false
      return { kind, one, two: [1, at], three: [2, at] }
    }
    const two = [0, sick ? n : c.found + n] as const
    const again = sick ? n < second.found : n < second.false
    if (again) return { kind, one, two, three: [0, sick ? n : second.found + n] }
    const at = sick ? n - second.found : c.found - second.found + n - second.false
    return { kind, one, two, three: [1, Math.min(at, positive - twicePositive - 1)] }
  })
}

export interface Field {
  left: number
  top: number
  width: number
  height: number
}

/** How many dots fit a row so that all of them, with up to three headed blocks, fill the field. */
export function grid(field: Field, head: number) {
  const height = Math.max(40, field.height - 3 * head)
  const columns = Math.max(20, Math.min(64, Math.round(Math.sqrt((PEOPLE * field.width) / height))))
  // Each block may end with a row of its own.
  const rows = Math.ceil(PEOPLE / columns) + 2
  const cell = Math.max(2, Math.min(field.width / columns, height / rows))
  return { columns, cell, left: field.left + (field.width - columns * cell) / 2 }
}

/** Tops of the blocks: a heading above each, and the dots under it. */
export function blocks(sizes: readonly number[], top: number, head: number, columns: number, cell: number): number[] {
  const out: number[] = []
  let y = top
  for (const size of sizes) {
    out.push(y)
    y += head + Math.ceil(size / columns) * cell
  }
  return out
}
