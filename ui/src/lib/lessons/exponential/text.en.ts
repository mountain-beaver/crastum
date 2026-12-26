import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Equal steps that multiply instead of adding.',
  predict: {
    title: 'When is it half covered',
    text: String.raw`Water lilies grow in a pond. Every day the area under them doubles. On day 30 the pond is covered completely.

On which day was exactly half of it covered? Set your day on the line below the pond.`,
    commit: 'This is my day',
    replies: {
      half: 'Day {value}, and so it is. If tomorrow there are twice as many lilies, then half the pond was yesterday. Now see what went on before: move through the days.',
      last: 'On day 30 the whole pond is covered already. Half was one day earlier: in that one day the lilies doubled. Move through the days and see what came before.',
      early: 'Your day is {value}. Only {share} of the pond was covered then. Half appeared only on day 29: if tomorrow there is twice as much, half was yesterday.',
      near: 'Your day is {value}. {share} of the pond was covered then, not yet half. Half appeared on day 29: if tomorrow there is twice as much, half was yesterday.',
    },
  },
  sections: {
    race: {
      title: 'Adding or multiplying',
      text: String.raw`Two quantities grow day by day. The [[2:straight line]] adds the same number every day. [[3:Doubling]] multiplies by 2 every day, so the amount it gains grows along with it. From one lily, after [[1:$n$ days]] there are

$$\hl{3}{2^{n}} = \underbrace{2 \cdot 2 \cdot \ldots \cdot 2}_{\hl{1}{n}\ \text{times}}$$

From the first day the line is ahead. Give it a longer stride and see for how long that helps.`,
      goal: {
        ask: 'Give the line its longest stride and let the point go on the day when doubling overtakes it (Enter on a keyboard).',
        done: 'The stride became a hundred times longer, and the overtaking only moved from day 6 to day 14. Doubling passes any straight line; only the day differs.',
      },
    },
    log: {
      title: 'The question turned round',
      text: String.raw`So far we asked how much there is after so many doublings. Now the reverse: [[1:how many doublings]] turn 1 into a [[3:given number]]? The answer is called the logarithm:

$$\hl{1}{\log_2 a = n} \quad\text{means}\quad 2^{\hl{1}{n}} = \hl{3}{a}$$

For 8 it is exactly 3. For 5 it is about 2.32: two whole doublings are too few, three are too many, and growth does not stop between whole days. Lead the number up the vertical axis and read the answer below.`,
      goal: {
        ask: 'Find the number that takes exactly 3 more doublings to reach than 5 does, and let go there.',
        done: 'It is 40, that is 5 · 8. Three extra doublings multiply by 8: where numbers are multiplied, their logarithms are added.',
      },
    },
    ruler: {
      title: 'A ruler that multiplies',
      text: String.raw`Let us mark a scale by [[1:doublings]]: from 1 to 2 is the same length as from 2 to 4 and from 32 to 64. Such a scale is called logarithmic. On it, to [[3:multiply]] is to walk a certain length, wherever you stand.

Take two such scales and slide the upper one: every number below becomes the same [[3:number of times]] larger than the one above. This is a slide rule.`,
      goal: {
        ask: 'Find with the ruler how many times 96 is larger than 12: put one above the other and let go.',
        done: 'Under the upper 1 stands 8. Division has turned into subtracting lengths: that is how engineers calculated before there were calculators.',
      },
    },
    base: {
      title: 'A special base, e',
      text: String.raw`The [[2:slope]] of an exponential is proportional to its [[3:height]] at every point: the more there is, the faster it grows. For $2^x$ the slope is about 0.69 of the height, for $3^x$ about 1.10. Between them lies a base for which the two are simply equal. It is called $e$ (the stroke in the formula means slope):

$$\left(\hl{3}{e^{x}}\right)' = \hl{2}{e^{x}}$$

Then the tangent crosses the axis exactly 1 to the left of the point.`,
      goal: {
        ask: 'Find the base for which the slope equals the height.',
        done: 'This is e, about 2.718. Move the point along the curve: the equality holds everywhere, not in one lucky place.',
      },
    },
  },
  limits: 'Real lilies do not double for ever: the pond ends, light and food run short, and growth slows long before the finish. Doubling describes only the time when there is room to spare.',
  uses: 'Radioactive decay goes the same way with a factor below 1: after every half-life half is left. So the age of old wood is found with a logarithm from how much carbon-14 remains in it.',
  keep: 'An exponential multiplies by the same number in equal steps, and a logarithm says how many such multiplications are needed.',
  next: { title: 'Probability', why: 'Multiplication is needed again there: the chances of independent events are multiplied.' },
  words: words.en,
}

export default text
