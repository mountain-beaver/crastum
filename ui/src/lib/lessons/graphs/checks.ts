// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** Links of a net where each of `points` has `each` of them: the ends come in pairs. */
function links(points: number, each: number): number {
  let ends = 0
  for (let i = 0; i < points; i++) ends += each
  return ends / 2
}

/** Which walk over every link a connected net with these degrees has. */
function walkKind(degrees: readonly number[]): 'loop' | 'ends' | 'never' {
  const odd = degrees.filter((d) => d % 2 === 1).length
  return odd === 0 ? 'loop' : odd === 2 ? 'ends' : 'never'
}
const walk = (degrees: readonly number[], keys: Readonly<Record<'loop' | 'ends' | 'never', string>>) => keys[walkKind(degrees)]

/** New links until no more than `allowed` points are odd; each one puts two right. */
function toBuild(odd: number, allowed: 0 | 2): number {
  let built = 0
  for (let left = odd; left > allowed; left -= 2) built++
  return built
}

/** Both ends of every pair written as "AB". */
const beside = (pairs: string, point: string) =>
  pairs
    .split(' ')
    .flatMap(([a, b]) => (a === point ? [b] : b === point ? [a] : []))
    .sort()

/** Links from the start to the goal, ring after ring. */
function steps(pairs: string, goal: string): number {
  let ring = ['A']
  const seen = new Set(ring)
  for (let n = 0; ring.length; n++) {
    if (ring.includes(goal)) return n
    ring = ring.flatMap((p) => beside(pairs, p)).filter((p) => !seen.has(p) && seen.add(p))
  }
  return -1
}

/** The order a search from A takes the points of a net without rings in. */
function order(pairs: string, kind: 'queue' | 'stack'): string {
  const list = ['A']
  const seen = new Set(list)
  const taken: string[] = []
  while (list.length) {
    const point = kind === 'queue' ? list.shift()! : list.pop()!
    taken.push(point)
    for (const next of beside(pairs, point)) {
      if (seen.has(next)) continue
      seen.add(next)
      list.push(next)
    }
  }
  return taken.join(' ')
}
const orderKey = (options: Readonly<Record<string, string>>, text: string) => Object.keys(options).find((k) => options[k] === text) ?? ''

/** The fewest minutes from A, by shortening times until nothing gets shorter. */
function quickest(roads: string, goal: string): number {
  const list = roads.split(' ').map((r) => [r[0], r[1], Number(r.slice(2))] as const)
  const time: Record<string, number> = { A: 0 }
  for (let changed = true; changed; ) {
    changed = false
    for (const [a, b, m] of list) {
      for (const [from, to] of [[a, b], [b, a]]) {
        if (from in time && time[from] + m < (time[to] ?? Infinity)) {
          time[to] = time[from] + m
          changed = true
        }
      }
    }
  }
  return time[goal]
}

const checks: Checks = {
  'count-cables': [links(10, 3), links(12, 5), links(8, 3), links(15, 4)],
  'walk-possible': [
    walk([3, 2, 4, 3, 2], { loop: 'a', ends: 'b', never: 'c' }),
    walk([2, 4, 2, 4, 2], { ends: 'a', never: 'b', loop: 'c' }),
    walk([3, 3, 3, 3, 2], { ends: 'a', loop: 'b', never: 'd' }),
    walk([1, 4, 2, 2, 1], { ends: 'a', never: 'b', loop: 'd' }),
  ],
  'fix-walk': [toBuild(8, 2), toBuild(12, 2), toBuild(10, 0), toBuild(14, 2)],
  'fewest-steps': [
    steps('AB BC CD DE EF FG BE', 'G'),
    steps('AC AD BC BE DF EI FG GI GH', 'H'),
    steps('AB BC CD DE EF AG GE', 'F'),
    steps('AB BC CD DE EF AG GH HF', 'F'),
  ],
  'visit-order': [
    orderKey({ a: 'A C D F B E', b: 'A B C D E F', c: 'A D E B C F', d: 'A D C B E F' }, order('AC AD BD CF DE', 'stack')),
    orderKey({ a: 'A C D B F E', b: 'A D E C F B', c: 'A B C D E F', d: 'A C F B D E' }, order('AC AD CB DE CF', 'queue')),
    orderKey({ a: 'A B D E C F', b: 'A B C D E F', c: 'A D B C F E', d: 'A D F C B E' }, order('AB AD DC DF BE', 'stack')),
    orderKey({ a: 'A E C B D F', b: 'A B E D C F', c: 'A B C D E F', d: 'A B D F E C' }, order('AB AE BD EC DF', 'queue')),
  ],
  'never-stops': [null, null, null, null],
  'quickest-way': [
    quickest('AB6 BD7 AC2 CE3 ED4', 'D'),
    quickest('AB5 BE8 AC1 CD4 DE2', 'E'),
    quickest('AB9 BF6 AC4 CD2 DE3 EF1', 'F'),
    quickest('AB3 BD12 AC6 CE2 ED1', 'D'),
  ],
}

export default checks
