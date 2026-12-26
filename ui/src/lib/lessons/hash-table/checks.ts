// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** What is left of the key after taking the size away as often as it goes. */
function left(key: number, size: number): number {
  let rest = key
  while (rest >= size) rest -= size
  return rest
}

const keyOf = (options: Readonly<Record<string, number>>, is: (n: number) => boolean) => Object.keys(options).find((k) => is(options[k])) ?? ''

/** The option whose key leaves the remainder of the first one. */
const joins = (size: number, first: number, options: Readonly<Record<string, number>>) => keyOf(options, (k) => left(k, size) === left(first, size))

/** The fewest keys at which a shared cell is more likely than not, with every cell equally likely. */
function firstShared(cells: number): number {
  let apart = 1
  let keys = 0
  while (apart >= 0.5) apart *= (cells - keys++) / cells
  return keys
}
const early = (cells: number, options: Readonly<Record<string, number>>) => keyOf(options, (n) => n === firstShared(cells))

/** The mean number of looks over every key of chains of equal length. */
function mean(cells: number, keys: number): number {
  const chain = keys / cells
  let total = 0
  for (let place = 1; place <= chain; place++) total += place
  return total / chain
}

interface Log {
  from: number
  key: number
  /** The cell each line of the log names, or null where the line names none. */
  lines: readonly (boolean | null)[]
}
/** The first line that disagrees with the rule. */
const broken = ({ lines }: Log): string => String(lines.findIndex((ok) => ok === false) + 1)

const checks: Checks = {
  'which-cell': [left(347, 7), left(512, 9), left(1000, 13), left(829, 11)],
  'join-chain': [
    joins(13, 45, { a: 55, b: 84, c: 65, d: 90 }),
    joins(7, 30, { a: 40, b: 35, c: 60, d: 51 }),
    joins(11, 27, { a: 82, b: 37, c: 55, d: 54 }),
    joins(9, 23, { a: 43, b: 45, c: 59, d: 46 }),
  ],
  'meet-early': [
    early(365, { a: 182, b: 366, c: 23, d: 91 }),
    early(1000, { a: 38, b: 500, c: 1001, d: 250 }),
    early(10_000, { a: 5000, b: 10_001, c: 2500, d: 119 }),
    early(1_000_000, { a: 500_000, b: 1178, c: 1_000_001, d: 250_000 }),
  ],
  'average-looks': [mean(500, 1500), mean(200, 1000), mean(100, 900), mean(1000, 7000)],
  'wrong-move': [
    broken({ from: 10, key: 57, lines: [left(57, 10) === 7, 2 * 10 === 20, left(57, 20) === 7, null] }),
    broken({ from: 8, key: 45, lines: [left(45, 8) === 5, 2 * 8 === 16, left(45, 16) === 13, left(45, 16) === 5] }),
    broken({ from: 5, key: 23, lines: [left(23, 5) === 3, left(23, 10) === 6, null, null] }),
    broken({ from: 6, key: 40, lines: [left(40, 6) === 6, 2 * 6 === 12, left(40, 12) === 4, left(40, 12) === 4] }),
  ],
  'same-number': [null, null, null, null],
}

export default checks
