import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Weigh, add, bend: what one neuron can do and what it cannot.',
  predict: {
    title: 'Crosswise',
    text: 'A neuron takes two numbers and answers 1 (“yes”) or 0 (“no”). There are four points on the plane: two filled ones in opposite corners, two hollow ones in the other two. The neuron should answer 1 to the filled points and 0 to the hollow ones. It has three numbers inside, and you may choose them as you like.\n\nCan it be done?',
    options: { yes: 'Yes, with the three numbers chosen well', big: 'Yes, but the numbers will have to be huge', no: 'No, none will do' },
    replies: {
      no: 'Right, none will do. A neuron cuts the plane with one straight line and answers 1 on one side of it only. However you draw the line, at least one of the four points ends up on the wrong side. Now you will see where the line comes from.',
      yes: 'It cannot, however long you try. A neuron cuts the plane with one straight line and answers 1 on one side of it only. That gets three of the four points at most. Now you will see where the line comes from.',
      big: 'Size does not help. A neuron cuts the plane with one straight line and answers 1 on one side of it only, and large numbers do not bend the line. Three of the four points is the most.',
    },
  },
  sections: {
    sum: {
      title: 'Weigh and add',
      text: String.raw`This neuron has two [[1:weights]], $\hl{1}{w_1} = 2$ and $\hl{1}{w_2} = 1$, and a [[3:bias]] $\hl{3}{b} = -1$. It multiplies each input by its weight, adds the results and adds the bias. That is the [[2:weighted sum]]:

$$\hl{2}{s} = \hl{1}{w_1} x_1 + \hl{1}{w_2} x_2 + \hl{3}{b}$$

Then the sum goes through a bend. Here it is the sharpest bend there is, a step: if the [[2:sum]] is above zero the answer is 1, otherwise 0. The point on the plane sets the pair of inputs.`,
      goal: {
        ask: 'Put the point in three different places where the sum is exactly 0.',
        done: 'All such places lie on one straight line. On one side of it the sum is above zero and the answer is 1, on the other it is below zero and the answer is 0.',
      },
    },
    turn: {
      title: 'Three knobs, one line',
      text: String.raw`Three numbers fix the line where the [[2:sum is zero]]. The [[1:weights]] turn it: the arrow made of the two weights stands across the line and points to where the answer is 1.

The [[3:bias]] slides the line without turning it. With $\hl{3}{b} = 0$ the line goes through the point where both inputs are zero. The bias sets a threshold: the neuron answers 1 only when the weighted inputs together exceed $-\hl{3}{b}$.`,
      goal: {
        ask: 'Set the three numbers so that every filled point gets 1 and every hollow one 0.',
        done: 'The bias cannot be spared here. For a line through the centre to give 0 to the two hollow points on the axes, no weight may be above zero, and then the filled points get 0 too.',
      },
    },
    bend: {
      title: 'What the bend is for',
      text: String.raw`Put neurons in layers: A and B work out sums of their own, and a third one takes these with [[1:weights]] and adds a [[3:bias]]. The bend is off for now:

$$\begin{gathered} A = x_1 + x_2 - 1, \quad B = x_1 - x_2 + 1 \\ \hl{2}{s} = \hl{1}{w_A} A + \hl{1}{w_B} B + \hl{3}{b} \end{gathered}$$

Put in A and B, open the brackets, and again there is a number at $x_1$, a number at $x_2$ and a number on its own. That is one neuron, and its border is one straight line. However many layers you stack without a bend, they add up to one.`,
      goal: {
        ask: 'With no bend, make the whole network answer 1 exactly to the right of the vertical axis.',
        done: 'The shares of x₂ from A and B cancelled, and one neuron is left. Now switch the bend on with the same numbers: the border turns a corner, which no single line can draw.',
      },
    },
    three: {
      title: 'Two neurons and a third',
      text: String.raw`Back to the four points. Neurons A and B each draw a line, and the step turns their [[2:sums]] into 0 or 1. The third neuron C no longer sees the point, only this pair of answers. The small square shows what reaches it.

Drag the lines A and B by their handles and choose two [[1:weights]] and a [[3:bias]] for C. The weights of A and B are fixed here, only their biases move.`,
      goal: {
        ask: 'Make all four points get the answer they need.',
        done: 'The lines pass on both sides of the filled points, and in the square those points share one corner. One line is enough there: the first layer moved the points so that the task became possible.',
      },
    },
  },
  limits: 'The bend here is the sharpest one: a step that answers 0 or 1. Real networks use bends with a slope, such as ReLU or the sigmoid, because a network is trained by slopes and a step has zero slope almost everywhere. And a neuron there usually has far more than two inputs: instead of a line there is a flat border that cannot be drawn.',
  uses: 'A spam filter can end in one such neuron: it weighs the signs found in a letter, adds a bias and decides whether the letter goes to spam.',
  keep: 'A neuron weighs its inputs, adds a bias and bends the sum: one draws one straight line, and layers with a bend between them draw richer borders.',
  next: { title: 'Backpropagation', why: 'How a network learns which way to turn each of its weights.' },
  words: words.en,
}

export default text
