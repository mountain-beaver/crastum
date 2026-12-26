import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'A machine that gives one answer to each input.',
  predict: {
    title: 'Where the hill goes',
    text: String.raw`Here is a machine $f$: give it a number $x$ and it returns $4 - x^2$. All its answers together draw a hill with its top over zero.

Now one step is put in front of the machine: first subtract 2, then do what was done before. This is written $f(x - 2)$.

Where will the hill move?`,
    options: { left: '2 to the left', right: '2 to the right', down: '2 down' },
    replies: {
      left: 'The hill moved to the right. The minus sign pulls you to the left, but it subtracts from the input; it does not push the picture. We will sort it out once we see where a graph comes from.',
      right: '2 to the right, although the formula has a minus. Why it turns round will show once we see what a graph is made of.',
      down: 'The hill moved to the right and kept its height: the answers are the very same, only they are given at other inputs. Let us see where a graph comes from.',
    },
  },
  sections: {
    record: {
      title: 'A graph is every answer at once',
      text: String.raw`A function works like a machine: for each [[1:input]] it gives exactly one [[2:output]], its answer. Ours is written $f(\hl{1}{x}) = \hl{2}{4 - x^2}$.

Lead the point along the horizontal axis. Above every [[1:input]] the machine puts a mark at the height of the [[2:output]]. The marks run into a line, and that line is the [[3:graph]]: a logbook of all the answers. To read $f(0)$ from it, go to 0 and look how high the line is there.`,
      goal: {
        ask: 'Find both inputs where the machine answers 3 and let the point go on each (Enter on a keyboard).',
        done: 'Different inputs may get the same answer, nothing forbids that. What is forbidden is the reverse: one input with two different answers.',
      },
    },
    shift: {
      title: 'Inside and outside',
      text: String.raw`The new machine $g(x) = f(\hl{1}{x - 2})$ first changes the [[1:input]] and only then asks the old one. For the old one to get 0 and answer with its top, the new one must be given 2. So everything on the [[3:graph]] happens 2 further right: what is inside seems to act the wrong way round.

An addition outside, $f(x) + \hl{2}{2}$, has no such twist: it is added to the finished [[2:answer]], and the hill rises by 2.`,
      goal: {
        ask: 'Set both sliders so that the new graph lies on the dashed one.',
        done: 'The top of the target stands over −2. For the old machine to get 0 there, 2 has to be added inside. The height is changed outside.',
      },
    },
    single: {
      title: 'Two answers are not allowed',
      text: String.raw`A circle is a line in the plane too, but it cannot be the graph of a function. Draw a vertical line through the [[1:input]] 1: it meets the circle twice, so one number has two [[2:answers]]. Which one should the machine give?

Hence a simple test: any vertical line crosses the [[3:graph]] of a function at most once. A line that fails the test can be trimmed.`,
      goal: {
        ask: 'Raise the boundary until you have a function with as little erased as possible, then let go.',
        done: 'The upper arc is left, the function √(9 − x²). The square root works the same way: of the two numbers that fit, it always takes the one that is not negative.',
      },
    },
    undo: {
      title: 'The machine backwards',
      text: String.raw`The machine $f(\hl{1}{x}) = 2x + 1$ multiplies by 2 and adds 1. The way back receives the [[2:output]] and returns the [[1:input]] it was made from. It undoes the steps from the last one: a sock goes on before a shoe and comes off after it.

Not every function can be run backwards. For $4 - x^2$ both 1 and −1 give the answer 3, and the way back cannot know which one to return.`,
      goal: {
        ask: 'Build a machine of two steps that returns whatever went in.',
        done: 'First − 1, then / 2. The graph of the way back is the same graph in the mirror y = x: inputs and outputs have swapped places.',
      },
    },
  },
  limits: 'A function need not be a formula: it can be a table, a program or a rule in words, and its inputs need not be numbers. And a graph on a screen shows only what fits into the window.',
  uses: 'A simple brightness slider in a photo editor is a function: one number is added to every pixel, outside. Everything that hits pure white has become the same, and no machine can turn that back.',
  keep: 'A function gives each input exactly one output, and its graph is all those answers at once.',
  next: { title: 'The derivative as slope', why: 'There we ask how fast the answer changes when the input moves a little.' },
  words: words.en,
}

export default text
