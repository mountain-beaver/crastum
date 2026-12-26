import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Why a model without a single miss may be the worst of all.',
  predict: {
    title: 'The eleventh throw',
    text: 'You throw a paper plane at different angles and note how far it flew. Here are ten throws, invented for the example, and two curves. One passes exactly through every point; the other is calmer and misses each a little.\n\nWhich will predict the eleventh throw better?',
    options: { exact: 'The one through every point', smooth: 'The calmer one', unknown: 'These points cannot tell' },
    replies: {
      exact: 'Here are thirty more throws. On them the typical miss of the curve that hit all ten points is 2.8\u00a0m, and of the calmer one 0.5\u00a0m. Hitting the old points promised nothing.',
      smooth: 'It turned out so: on thirty new throws the typical miss of the calmer one is 0.5\u00a0m, and of the one through every point 2.8\u00a0m. The ten old points could not show it.',
      unknown: 'Right, ten points cannot tell. It takes throws the curves have not seen. Here they are: the typical miss of the calmer one is 0.5\u00a0m, of the one through every point 2.8\u00a0m.',
    },
  },
  sections: {
    bend: {
      title: 'A curve that bends more',
      text: String.raw`A straight line is not enough here: the distance rises and then falls. Take a more flexible curve, a polynomial:

$$y = c_0 + c_1 x + c_2 x^2 + \dots + c_n x^{\hl{2}{n}}$$

The higher the [[2:degree]] $\hl{2}{n}$, the more often the curve may turn: degree 1 is a straight line, degree 2 turns once, degree 9 up to eight times. Every time the coefficients $c$ are chosen so that the sum of squared misses on the [[1:known points]] is smallest.

The number at the top is the typical [[1:miss]]: the root of the mean squared miss, in metres.`,
      goal: {
        ask: 'Find the degree at which the curve passes through all ten points.',
        done: 'It is 9: such a curve has ten coefficients, one for each point. The miss is zero. Look at what it does between them.',
      },
    },
    new: {
      title: 'Points the model has not seen',
      text: String.raw`So far the [[1:miss]] was measured on the very throws the curve was built from. That is like testing a student on questions whose answers they have learnt. The real question is another: what will the model say about a throw it has not seen?

Throw thirty more planes. The curve knows nothing of them, and the [[3:miss on new ones]] shows what it is worth. The [[2:degree]] is still yours to set.`,
      goal: {
        ask: 'Show the new throws and find a degree that does worse on them than a straight line.',
        done: 'It is 9, the one that never missed. On new throws even a straight line beat it.',
      },
    },
    curves: {
      title: 'Two curves of error',
      text: String.raw`Put the [[2:degree]] across and the typical miss upwards. Two lines come out. The miss on [[1:known points]] only falls: the more freedom, the closer to every point. The miss on [[3:new ones]] falls first, then wavers a little higher and at the end shoots up.

On the left the model is too simple to follow the arc: that is **underfitting**. On the right it repeats the chance wobbles of the points: that is **overfitting**.`,
      goal: {
        ask: 'Walk up to degree nine, then come back to the one you would keep.',
        done: 'It is 3. Beyond it the miss on known points still falls, but on new ones it is never this small again: the curve is memorising the chance wobbles of ten throws.',
      },
    },
    more: {
      title: 'More data or a simpler model',
      text: String.raw`Flexibility is not bad in itself. A curve of the [[2:ninth degree]] gets too little from ten points: it passes through each one together with its chance wobble. Add [[1:throws]] and no single point can drag the curve after it.

This gives two cures for overfitting: a simpler model, or more data. Only the [[3:miss on new ones]] says whether it helped.`,
      goal: {
        ask: 'At degree 9 add throws and stop where the miss on new ones is first no more than 0.52\u00a0m.',
        done: 'It takes 40 throws. The curve is as flexible as before, and on new throws it now misses no more than the curve of degree 3 built from ten.',
      },
    },
    peek: {
      title: 'Do not peek',
      text: String.raw`Say you have only five new throws to check with, and you choose the degree by them. Every [[2:degree]] is one more attempt to please those five, and the winner may simply be the lucky one. Its [[3:miss]] usually looks better than it will be on fresh throws.

That is why data are split three ways: the [[1:training part]] teaches the model, the validation part chooses the degree, and the test part is looked at once, at the very end.`,
      goal: {
        ask: 'Choose the degree with the smallest miss on these five throws.',
        done: 'It is 6. The five promised 0.41\u00a0m, while on thirty fresh throws it is 0.69\u00a0m, worse than the 0.52\u00a0m of degree 3. Along with the degree you picked the luck of those five.',
      },
    },
  },
  limits: 'The throws are invented and picked so that the difference is easy to see: with other points the best degree and all the numbers may come out different. A single knob sets the flexibility here. Large neural networks are more complicated: sometimes a very flexible model starts to err less again. The rule about new data stands: judge only by what the model has not seen.',
  uses: 'Speech recognition is tested on recordings of people whose voices were not used in training: otherwise nobody knows whether it follows speech or remembers those people.',
  keep: 'A small miss on familiar data promises nothing: trust the error measured on data the model did not see and was not chosen by.',
  next: { title: 'Softmax', why: 'How a model states not one number but how sure it is of each answer.' },
  words: words.en,
}

export default text
