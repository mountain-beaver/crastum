import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'You know only the speed, moment by moment. How far did it get?',
  predict: {
    title: 'Who is ahead',
    text: String.raw`Anna and Boris start together. Anna runs at a steady 4 m/s. Boris starts at 1 m/s and speeds up evenly, so that after 10 seconds he is doing 6 m/s.

Who is ahead after those 10 seconds?`,
    options: { boris: 'Boris', even: 'They are level', anna: 'Anna' },
    replies: {
      anna: 'Yes, Anna: 40 m against 35 m. Boris finishes faster, but until second 6 he was the slower one, and he lost more than he later won back. Distance is the whole area under a speed line.',
      boris: 'Boris is faster at the end, yet Anna is ahead: 40 m against 35 m. For 6 of the 10 seconds she was the faster one. Distance is not the speed at the finish but the whole area under the speed line.',
      even: 'Their speeds are equal once, at second 6, but that does not make their distances equal. Anna covered 40 m and Boris 35 m: each is the area under a speed line.',
    },
  },
  sections: {
    strips: {
      title: 'Cut time into pieces',
      text: String.raw`Anna was easy: [[2:4 m/s]] for [[1:10 s]] makes [[3:40 m]], a rectangle. When the speed keeps changing, cut the time into short pieces [[1:$\Delta t$]] and pretend it holds still in each. Every piece gives a thin strip:

$$\hl{3}{s} \approx \sum \hl{2}{v}\,\hl{1}{\Delta t}$$

Here the speed at the start of a piece gives too little, at its end too much. The thinner the strips, the closer both come to one number: the **integral** $\int v\,dt$.`,
      goal: {
        ask: 'Find the fewest strips with which the two sums differ by no more than 2 m, and let go.',
        done: 'The boxes on top, pushed together, make one column: 5 m/s high and one strip wide. Half the width means half the gap.',
      },
    },
    signed: {
      title: 'Going back counts as minus',
      text: String.raw`Now the speed [[2:$v = 4 - 2t$]] drops below zero: after 2 seconds you walk back. A strip under the axis has a negative height, so its [[3:area]] is taken away. The integral says how far you are from where you started, not how many metres your feet covered. Drag the right edge of the time and watch the [[3:striped part]] eat up the solid one.`,
      goal: {
        ask: 'Stop where you are 5 m behind the start.',
        done: 'You walked 13 m: 4 forward and 9 back. The integral keeps only the difference, 4 − 9 = −5.',
      },
    },
    running: {
      title: 'The area has a slope',
      text: String.raw`Move the right edge and note the [[3:area so far]] at every moment. That gives a new function $\hl{3}{A(t)}$, drawn below. How fast does it change? In a short time [[1:$h$]] it gains one thin strip of height [[2:$v(t)$]]:

$$\frac{\hl{3}{A(t+h)-A(t)}}{\hl{1}{h}} \approx \hl{2}{v(t)}$$

As $h$ shrinks this becomes exact: the derivative of the area is the height, $\hl{3}{A'(t)} = \hl{2}{v(t)}$.`,
      goal: {
        ask: 'Find the moment when the lower curve falls by 4 m each second.',
        done: 'At second 4 you are back at the start, A = 0, yet moving at full −4 m/s. An area can add up to nothing and still be changing fast.',
      },
    },
    anti: {
      title: 'No strips at all',
      text: String.raw`The slope of the area is the height. So look for a function whose derivative is [[2:that height]]. For [[2:$v = 3t^2$]] one is $\hl{3}{F(t)} = t^3$. In general the slope of $t^n$ is $n t^{n-1}$, and the slope of $ct$ is $c$. The [[3:area]] from 1 to $b$ is how much $F$ has changed:

$$\int_1^{b} \hl{2}{v}\,dt = \hl{3}{F(b) - F(1)}$$

Add any constant to $F$: both ends rise together, and the change stays the same.`,
      goal: {
        ask: 'Move the right edge until the area from 1 is 26.',
        done: 'F(3) − F(1) = 27 − 1 = 26. Not a single strip was added up, and the constant made no difference.',
      },
    },
  },
  limits: 'The shortcut needs a function with the right derivative that can be written down. For many heights, the bell curve of probability among them, no such formula exists, and computers add up thin strips, only more cleverly than here.',
  uses: 'An electricity meter adds up power times time, moment after moment, and shows the energy you have used.',
  keep: 'The integral adds up a rate times small pieces of time: the area under its curve, where parts below zero count as minus.',
  next: { title: 'Vectors', why: 'From one number at a time to arrows that carry several.' },
  words: words.en,
}

export default text
