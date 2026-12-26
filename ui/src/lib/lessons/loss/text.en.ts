import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'One number for how wrong a model is, and why the way of counting decides what the model learns.',
  predict: {
    title: 'Who is less wrong',
    text: 'Five bus rides took 9, 11, 12, 16 and 27 minutes (an example). A newcomer wants one number: how long is the ride?\n\nOne friend says 12. Another says 15. Which of them is less wrong?',
    options: { lengths: 'The one who said 12', squares: 'The one who said 15', depends: 'It depends on how you count' },
    replies: {
      lengths: 'Add up the minutes of each miss and yes: 23 against 26. Square every miss first and 15 wins: 206 against 251. The same rides, another winner.',
      squares: 'Add up the squares of the misses and yes: 206 against 251. Add up the plain minutes and 12 wins: 23 against 26. The same rides, another winner.',
      depends: 'It does. By minutes of miss 12 is better: 23 against 26. By their squares 15 is better: 206 against 251. The rides do not say which count is right: somebody chooses it.',
    },
  },
  sections: {
    square: {
      title: 'Square every miss',
      text: String.raw`Here the [[1:prediction]] is a single number, and you move it yourself. A miss is the distance from it to a true answer. There is a [[2:square]] on every miss, and the areas of the squares are added. The sum says in one number how wrong the model is. The rule that computes such a number is called a **loss function**.

Watch the squares grow: a miss twice as long costs four times as much. So a distant answer pulls the [[1:prediction]] harder than the rest.`,
      goal: {
        ask: 'Let go of the prediction where the sum of squares is smallest.',
        done: 'The bottom is at 15, the average of the five answers. Here the misses on the left and on the right balance: 13 minutes in total on each side.',
      },
    },
    length: {
      title: 'Or just the length',
      text: String.raw`Squares are not the only way. You can add up the [[3:lengths]] of the misses as they are.

Move the [[1:prediction]] one minute to the right and count. Every answer left behind it adds a minute to the [[3:sum]], and every answer to the right takes one away. So while more answers lie to the right, going right pays. Find where it stops paying, and compare with the place the squares chose.`,
      goal: {
        ask: 'Let go of the prediction where the sum of lengths is smallest.',
        done: 'It is 12: two answers below and two above. This middle value is called the median, and lengths of misses lead exactly there.',
      },
    },
    wild: {
      title: 'One wild answer',
      text: String.raw`Say the bus broke down one day and the ride dragged on. Drag the farthest answer and watch two marks: the best prediction by [[2:squares]] and the best by [[3:lengths]].

The square of a huge miss is huge, so it pays to predict every ordinary day a little worse for its sake. With [[3:lengths]] only the side of an answer matters: how far away it is makes no difference to the prediction.`,
      goal: {
        ask: 'Drag the far answer until the average is above four of the five answers.',
        done: 'One answer carried the average above all the others. The median stood at 12 and still does.',
      },
    },
    knob: {
      title: 'Every position has its loss',
      text: String.raw`This model has a single knob: its [[1:prediction]]. Every position of the knob has its own loss, and together they make a curve. The height of the point is the same [[2:sum of squares]] as before. Training a model means finding the bottom of this curve.

With one knob it is easy to try all the positions. A neural network may have millions of [[1:knobs]] and cannot be set by trying: it has to walk down the slope.`,
      goal: {
        ask: 'At 9 the loss is 386. Let go of the point where the loss is the same on the other side.',
        done: 'It is 21: as far from the bottom, only to the right. The curve is alike on both sides, and its slope under the point tells which way the bottom is.',
      },
    },
  },
  limits: 'This model has one knob and one answer for every ride. A real model looks at the data of each case (hour, route, weather) and sets many knobs, though the misses are still counted example by example and added. Squares and lengths are not the only ways: when the guess is a kind (cat or dog) and not a number, another loss function is used.',
  uses: 'A network that removes noise from photos is taught by comparing each of its pixels with the pixel of a clean picture: by the square of the difference or by its length.',
  keep: 'A loss function turns all the misses into one number, and the way of counting decides where the model ends up: squares lead to the average, lengths to the median.',
  next: { title: 'Gradient descent', why: 'How to find the bottom of the curve when you cannot try every position of every knob.' },
  words: words.en,
}

export default text
