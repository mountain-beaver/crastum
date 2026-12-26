// Answers of the tasks, worked out again from the situation of each one (docs/lessons.md).
import type { Checks } from '../types'
import { pairs } from './math'

/** One run of the network for every piece of the answer. */
const runs = (answer: number) => Array.from({ length: answer }).length
/** What goes into the run that gives the n-th piece of an answer. */
const input = (question: number, n: number) => question + n - 1
/** How often a piece of this share comes up. */
const often = (share: number, times: number) => Math.round(share * times)
/** One number of a piece after the layers have added theirs. */
const after = (start: number, ...added: number[]) => added.reduce((sum, a) => sum + a, start)

type Texts = readonly [string, string]
/**
 * The pair whose last piece gets the same numbers: the same last word, and before it the same words
 * in another order. One layer adds them up, and a sum has no order.
 */
function alike(offered: Readonly<Record<string, Texts>>): string {
  const bag = (text: string) => text.split(' ').slice(0, -1).sort().join(' ')
  const last = (text: string) => text.split(' ').at(-1)
  return Object.keys(offered).find((k) => {
    const [a, b] = offered[k]
    return a !== b && last(a) === last(b) && bag(a) === bag(b)
  }) ?? 'none'
}

const checks: Checks = {
  runs: [runs(50), runs(30), input(10, 20)],
  picks: [often(0.2, 1000), often(0.2, 600), often(0.1, 400)],
  written: [null, null, null],
  'same-numbers': [
    alike({ word: ['Ann beat Bob so', 'Ann beat Eve so'], order: ['Ann beat Bob so', 'Bob beat Ann so'], last: ['Ann beat Bob so', 'Ann beat Bob but'], extra: ['Ann beat Bob so', 'Ann also beat Bob so'] }),
    alike({
      order: ['first left then right and', 'first right then left and'],
      last: ['first left then right and', 'first left then right or'],
      word: ['first left then right and', 'first left then back and'],
      extra: ['first left then right and', 'first left and then right and'],
    }),
    alike({
      extra: ['ten divided by five is', 'ten divided by only five is'],
      word: ['ten divided by five is', 'ten divided by two is'],
      order: ['ten divided by five is', 'five divided by ten is'],
      last: ['ten divided by five is', 'ten divided by five gives'],
    }),
  ],
  'two-layers': [after(2, 0.5, -1), after(4, -1, 0.5), after(1, -2, 4)],
  'many-pairs': [pairs(100), pairs(40), Math.round(pairs(2000) / pairs(1000))],
  fluent: [null, null, null],
}

export default checks
