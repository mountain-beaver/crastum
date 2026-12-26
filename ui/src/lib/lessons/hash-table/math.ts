// The hash table of the lesson: the rule that sends a key to its cell, the chains of the cells and
// what a search costs. Pure; the numbers of the tasks are worked out apart (checks.ts).

/** The whole rule: what is left after dividing the key by the number of cells. */
export const cellOf = (key: number, cells: number): number => key % cells

/** The keys of every cell, in the order they came. */
export function chains(keys: readonly number[], cells: number): number[][] {
  const out: number[][] = Array.from({ length: cells }, () => [])
  for (const key of keys) out[cellOf(key, cells)].push(key)
  return out
}

/** Looks a search needs for a key of the table: its place in the chain of its cell. */
export const looks = (keys: readonly number[], cells: number, key: number): number => chains(keys, cells)[cellOf(key, cells)].indexOf(key) + 1

/** Looks a search needs on average, over all keys of the table. */
export function average(keys: readonly number[], cells: number): number {
  if (!keys.length) return 0
  const total = chains(keys, cells).reduce((sum, chain) => sum + (chain.length * (chain.length + 1)) / 2, 0)
  return total / keys.length
}

export const longest = (keys: readonly number[], cells: number): number => Math.max(...chains(keys, cells).map((chain) => chain.length))

/** The keys whose cell changes when the table gets another size. */
export const movedKeys = (keys: readonly number[], from: number, to: number): number[] => keys.filter((key) => cellOf(key, from) !== cellOf(key, to))

/** The keys that the learner puts in by hand. */
export const BY_HAND: readonly number[] = [29, 10, 48, 39]
/** The keys of the growing table, mixed so that they fill every size evenly. */
export const SEQUENCE: readonly number[] = [21, 44, 50, 11, 64, 25, 46, 87, 4, 61, 65, 26, 35, 8, 95, 54, 69, 12, 18, 43, 16, 73, 14, 39]
/** The table of the opening; the sought one is 157. */
export const SOUGHT = 157
export const OPENING: readonly number[] = [21, 44, 50, 11, 64, 25, 46, 87, 4, SOUGHT, 65, 26]
/** Keys that all share a factor with 12. */
export const TWELVES: readonly number[] = [12, 24, 36, 48, 60, 72]
