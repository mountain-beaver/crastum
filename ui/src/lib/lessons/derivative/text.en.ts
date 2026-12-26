import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'How fast is it going at one single instant?',
  predict: {
    title: 'What the speedometer shows',
    text: String.raw`A train leaves the station. After $t$ seconds it has covered $t^2$ metres. What does its speedometer show exactly at second 2?

In a single instant the train covers zero metres in zero seconds, and there is nothing to divide. Still, the needle points at something.

Turn the line until it goes where the curve is going at that point. How steep it is will be your guess.`,
    commit: 'This is my guess',
    replies: {
      close: 'Your line: {value} m/s. The speedometer shows 4. The eye finds this number surprisingly well. Now let us learn to calculate it.',
      steep: 'Your line: {value} m/s. The speedometer shows 4. Look how the line lies now: it follows the curve at that point, while yours cut through it and shot up. Now let us learn to calculate this number.',
      flat: 'Your line: {value} m/s. The speedometer shows 4. Look how the line lies now: it follows the curve at that point, while yours cut through it and lagged behind. Now let us learn to calculate this number.',
    },
  },
  sections: {
    secant: {
      title: 'Two points instead of one',
      text: String.raw`One point is not enough for a speed, so take two: second 2 and a moment [[1:$h$ seconds later]]. In between the train covers [[2:some more metres]]. Write $f(t) = t^2$ for the metres after $t$ seconds. Divide one by the other and you get the average speed. On the picture it is the [[3:slope]] of the line through both points:

$$\hl{3}{\text{slope}} = \frac{\hl{2}{f(2+h)-f(2)}}{\hl{1}{h}}$$

The average is not honest about second 2, because the train keeps speeding up. But the closer the second point, the less time there is to speed up.`,
      goal: {
        ask: 'Bring the second point closer until the slope drops below 4.1.',
        done: 'The slope is closing in on 4. Yet the points must not merge: through a single point you can draw any line you like.',
      },
    },
    zoom: {
      title: 'What it is heading for',
      text: String.raw`Now with letters. While [[1:$h$]] is not zero, you may divide by it, and it cancels:

$$\frac{(2+h)^2-4}{\hl{1}{h}} = \frac{4h+h^2}{\hl{1}{h}} = 4+\hl{1}{h}$$

The smaller [[1:$h$]], the closer the [[3:slope]] is to 4, as close as you like. This number is called the **derivative** and written $\hl{3}{f'(2)} = 4$.

The picture says the same. Look at the point through a magnifier: the curve straightens out and lies down on one line, the [[3:tangent]].`,
      goal: {
        ask: 'Magnify until you cannot tell the curve from the line.',
        done: 'That is why the derivative is so handy: on a small stretch you may replace any smooth curve with a straight line, and lines are easy to work with.',
      },
    },
    trace: {
      title: 'A slope at every point',
      text: String.raw`So far the point stood still. Now lead it along a curve and watch the lower half: it draws the [[3:slope]] at each place, not the height. The result is a new curve, $\hl{3}{f'(x)}$.

Read it like this. Where the upper curve rises, the lower one is above zero. Where it falls, below zero. On a hilltop and at the bottom of a hollow the [[3:tangent]] is level, and $\hl{3}{f'(x)}$ is zero. Height does not matter: a high plateau is still flat.`,
      goal: {
        ask: 'Lead the point to a place where the slope is zero.',
        done: 'The curve turns around here. This is how the highest and the lowest places are found without trying them all.',
      },
    },
    corner: {
      title: 'Where there is no tangent',
      text: String.raw`A magnifier does not always help. Take a sharp corner, $f(x) = |x|$. With the second point on the right the [[3:slope]] is 1, on the left it is −1. However close you look, the corner stays a corner. There is no single number, so at this point there is no derivative.

A curve can be smooth almost everywhere and still have such a place: a ball hitting the floor, a price that jumps to another rate.`,
      goal: {
        ask: 'Move the second point across the corner and compare the slopes.',
        done: 'Halfway between −1 and 1 lies 0, but that does not fit either: no level line ever merges with this corner.',
      },
    },
  },
  limits: 'Real measurements come in steps, say once a second, and you cannot take a smaller h than that. And if h is tiny, the error of the measurement becomes larger than the distance itself. In practice people take h small, but not as small as possible.',
  uses: 'The speedometer of a car does what you did with the second point: it counts how far the wheel has turned in a short stretch of time, and divides.',
  keep: 'The derivative is the slope of a curve at one point: the number that the slope through two points heads for as they come together.',
  next: { title: 'The chain rule', why: 'What is the slope when one quantity drives another, and that one a third?' },
  words: words.en,
}

export default text
