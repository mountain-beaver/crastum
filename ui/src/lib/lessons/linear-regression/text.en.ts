import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'How a few measurements can speak about what nobody measured.',
  predict: {
    title: 'Height at thirty',
    text: 'Here are the heights of nine children aged 3 to 11. The numbers are invented for the example, but they look like real ones. A straight line passes close to every point.\n\nAsk it about a person of 30. What will it answer?',
    options: { adult: 'About 1.7 metres', two: 'About 2 metres', giant: 'More than 2.5 metres' },
    replies: {
      giant: 'It does say that: {h}\u00a0cm. On the children the line was nearly exact, and about a grown-up it talks nonsense. We will see why at the end. First, where does a line come from?',
      adult: 'A person would say so. The line answers {h}\u00a0cm: it knows nothing about people and simply goes on at the same rate. First, where does such a line come from?',
      two: 'Higher than that: {h}\u00a0cm. The line knows nothing about people and goes on at the same rate, whatever age you ask about. First, where does it come from?',
    },
  },
  sections: {
    lay: {
      title: 'Lay your own line',
      text: String.raw`Here the **model** is a line: give it an age and it gives back a height. It misses the real children, and every [[1:miss]] shows as a segment from the point to the line. The segment stands upright, because it is the height we get wrong; the age is known.

To compare two lines we need one number. The usual way is to square every [[1:miss]] and add the squares. The smaller the sum, the better the line. Why squares is the subject of the next lesson.`,
      goal: {
        ask: 'Move the ends of the line until the sum of squares is 130 or less.',
        done: 'This is learning: turning the line until the misses are small. A machine does the same, only it works out by itself which way to turn.',
      },
    },
    knobs: {
      title: 'Slope and intercept',
      text: String.raw`A line has only two knobs:

$$h = \hl{2}{k} \cdot a + \hl{3}{b}$$

Here $a$ is the age in years and $h$ the height in centimetres. The [[2:slope]] $\hl{2}{k}$ says how many centimetres the answer grows in one year: it is measured in centimetres per year. The [[3:intercept]] $\hl{3}{b}$ is the answer at age 0, in centimetres. The first knob turns the line; the second lifts the whole of it and leaves the steepness alone.`,
      goal: {
        ask: 'Set both knobs so that the line says 104\u00a0cm at age 4 and 140\u00a0cm at age 10.',
        done: 'Six years brought 36\u00a0cm, so 6 a year. What is left, 80\u00a0cm, the line gives to a newborn, though nobody measured a baby.',
      },
    },
    best: {
      title: 'The best line and a far point',
      text: String.raw`Among all lines one has the smallest sum of squares. There is no need to hunt for it by hand: for a line a formula gives it at once, and that is the line drawn here.

Change somebody's height and the best line rebuilds itself to make the [[1:misses]] as small as possible again. The average age here is 7. Two children can be moved: the one of exactly that age and the oldest. Watch which of them changes the [[2:slope]] more.`,
      goal: {
        ask: 'Move one point so that the best line grows less than 5\u00a0cm a year.',
        done: 'The child of average age only lifts and lowers the line. The oldest turns it: the farther a point is from the average age, the harder it turns.',
      },
    },
    beyond: {
      title: 'Beyond the data',
      text: String.raw`Back to the start. The line was laid through children from 3 to 11, and only there was it ever checked. Past that it just carries on: the same [[2:slope]], as if a person grew all their life. The empty circles show how height really goes (an example too). The segment from a circle to the line is the same [[1:miss]] as before. The formula answers for any age and never warns that it has left the data.`,
      goal: {
        ask: 'Find the first age at which the line is off by more than 10\u00a0cm.',
        done: 'It is 17. For several years past the edge the line still looked decent, and nothing inside the data could tell where it would break.',
      },
    },
  },
  limits: 'The straight shape was chosen beforehand, while a real link may bend. "Best" only means the smallest sum of squares: count the misses differently and another line comes out. And a line only shows that two quantities change together, not that one causes the other.',
  uses: 'In a school physics lab a spring is stretched with weights, the force is plotted for every extension and a line is laid through the points. Its slope is the stiffness of the spring.',
  keep: 'Training a line means choosing slope and intercept so that the misses are small, and it can be trusted only near the data it has seen.',
  next: { title: 'The loss function', why: 'Why squares, and what changes if the misses are counted another way.' },
  words: words.en,
}

export default text
