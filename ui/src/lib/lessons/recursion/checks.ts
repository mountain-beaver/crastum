// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'

/** A thing of level n made of `copies` things of level n − 1 and `own` parts more. */
const level = (n: number, first: number, copies: number, own: number): number => (n === 1 ? first : copies * level(n - 1, first, copies, own) + own)

/** A team: its leader and the teams right under them. */
type Team = readonly Team[]
const count = (team: Team): number => team.reduce((sum, below) => sum + count(below), 1)
const alone = (n: number): Team[] => Array.from({ length: n }, () => [])

/** The first call of f(n − step) or f(n + step) that walks past the stop. */
function endless(starts: Readonly<Record<string, number>>, step: number, stop: number): string {
  const reaches = (n: number): boolean => {
    for (let i = 0; i < 100; i++, n += step) if (n === stop) return true
    return false
  }
  return Object.keys(starts).filter((k) => !reaches(starts[k])).join()
}

/** What p(n) writes, and the key of the option that shows it. */
function written(n: number, step: number, before: boolean, after: boolean, say: (n: number) => number): string {
  if (n === 0) return ''
  const line = String(say(n))
  return [before ? line : '', written(n - step, step, before, after, say), after ? line : ''].filter(Boolean).join(' ')
}
const keyOf = (options: Readonly<Record<string, string>>, text: string) => Object.keys(options).find((k) => options[k] === text) ?? ''

const down = (n: number, base: number, atBase: number, join: (n: number, below: number) => number): number =>
  n === base ? atBase : join(n, down(n - 1, base, atBase, join))

/** Calls made in all by a function that calls itself with n − s for every s of `steps`. */
const calls = (n: number, stops: (n: number) => boolean, steps: readonly number[]): number =>
  stops(n) ? 1 : steps.reduce((sum, s) => sum + calls(n - s, stops, steps), 1)

const same = (n: number) => n
const checks: Checks = {
  'tower-blocks': [level(4, 1, 2, 3), level(4, 2, 2, 1), level(3, 1, 3, 2), level(4, 3, 2, 1)],
  team: [
    count([alone(3), [alone(2), ...alone(1)]]),
    count([alone(2), alone(4), []]),
    count([[alone(5), alone(3)]]),
    count([[alone(4)], alone(6)]),
  ],
  'never-stops': [
    endless({ a: 6, b: 9, c: 10, d: 12 }, -3, 0),
    endless({ a: 14, b: 8, c: 12, d: 16 }, -4, 0),
    endless({ a: 2, b: 4, c: 6, d: 7 }, 2, 10),
    endless({ a: 10, b: 23, c: 15, d: 20 }, -5, 0),
  ],
  'output-order': [
    keyOf({ a: '6 4 2', b: '2 4 6', c: '6 4 2 2 4 6' }, written(6, 2, false, true, same)),
    keyOf({ a: '9 6 3', b: '3 6 9', c: '9 6 3 3 6 9' }, written(9, 3, true, false, same)),
    keyOf({ a: '8 4', b: '4 8 8 4', c: '8 4 4 8' }, written(8, 4, true, true, same)),
    keyOf({ a: '9 4 1', b: '1 4 9', c: '1 2 3' }, written(3, 1, false, true, (n) => n * n)),
  ],
  'return-value': [
    down(5, 0, 0, (n, below) => n + below),
    down(3, 0, 0, (n, below) => n * n + below),
    down(6, 0, 1, (_, below) => 2 + below),
    down(4, 1, 1, (n, below) => n * below),
  ],
  'count-calls': [
    calls(4, (n) => n < 2, [1, 1]),
    calls(2, (n) => n === 0, [1, 1, 1]),
    calls(6, (n) => n < 3, [1, 3]),
    calls(8, (n) => n === 0, [2, 2]),
  ],
  remember: [null, null, null, null],
}

export default checks
