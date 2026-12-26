import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'One thing drives another, and that one drives a third. How fast does the third go?',
  predict: {
    title: 'A growing square',
    text: String.raw`The side of a square grows by 2 cm every second. At this moment it is 5 cm long.

How fast is the area growing at this moment?`,
    options: { ten: '10 cm² each second', four: '4 cm² each second', twenty: '20 cm² each second' },
    replies: {
      twenty: 'Yes, 20. In a quarter of a second the side grows by 0.5 cm and the square gains two strips of 2.5 cm² and a tiny corner. 5 cm² in a quarter of a second is 20 in a second, and the corner fades as the time gets shorter.',
      ten: 'Look at the two strips. Each centimetre of side is worth 10 cm² of area here. But the side gains 2 cm every second, so the area gains 10 · 2 = 20 cm² each second.',
      four: '4 is the speed of the side times itself. Look at the two strips: they are as long as the side, so each centimetre of side is worth 10 cm², and 2 cm come every second. That is 20 cm².',
    },
  },
  sections: {
    rates: {
      title: 'Rates in a row',
      text: String.raw`Three number lines, all to one scale. A step of [[1:x]] makes [[2:u]] take a longer step, and that one makes [[3:y]] take a longer one still. Inside each new step the step above is laid off, so you can count how many times it fits.

$$\frac{\hl{3}{dy}}{\hl{1}{dx}} = \frac{\hl{3}{dy}}{\hl{2}{du}} \cdot \frac{\hl{2}{du}}{\hl{1}{dx}}$$

Here dx is the step of x, and du and dy are the steps it causes. Each link has a factor of its own. Stretch the step of x and see that the factors do not care how long it is.`,
      goal: {
        ask: 'Make y move exactly as far as x, with neither factor at × 1.',
        done: 'One link doubles, the other halves, and nothing is left of either. Had the factors added up, 2 and 0.5 would give 2.5.',
      },
    },
    place: {
      title: 'Where the factor is taken',
      text: String.raw`Now [[2:u = 3x + 1]] and [[3:y = u²]], together $y = (3x+1)^2$. The factor of the first link is always 3. That of the second is the slope of $u^2$, which is $2u$, taken where [[2:u]] stands now, not where [[1:x]] stands:

$$\frac{\hl{3}{dy}}{\hl{1}{dx}} = \hl{3}{2u} \cdot \hl{2}{3}$$

The real step of y is a touch longer than the step of u times $2u$. The extra is the step of u squared, and it fades fast as the step shrinks. For a cube, $u^3$, the slope is $3u^2$.`,
      goal: {
        ask: 'Find the x where the two factors together give 24, and let go.',
        done: 'There u is 4, so the second factor is 8. Take it at x instead of u and you get 2, which makes the whole chain only 6.',
      },
    },
    longer: {
      title: 'A longer chain',
      text: String.raw`Add a link: [[1:x]] drives [[2:u]], u drives [[2:v]], v drives [[3:y]]. Nothing new happens. The step passes through every link and is multiplied each time:

$$\frac{\hl{3}{dy}}{\hl{1}{dx}} = \frac{\hl{3}{dy}}{\hl{2}{dv}} \cdot \frac{\hl{2}{dv}}{\hl{2}{du}} \cdot \frac{\hl{2}{du}}{\hl{1}{dx}}$$

A factor smaller than 1 in size shortens the step, a minus turns it round. When the links are curved, each factor is read at its own place.`,
      goal: {
        ask: 'Press the factors until y goes backwards, three times as far as x.',
        done: 'One minus turns the whole chain round, and a second minus would turn it back. The length does not care about signs: it is 2 · 0.5 · 3.',
      },
    },
    layers: {
      title: 'Many layers',
      text: String.raw`A neural network is like a long chain: each layer takes what the one before gives out. To learn, it must know how a change near the input shows at the end, so it multiplies one factor per layer.

Here are ten layers with the same factor $w$. The bars show the [[1:first step]], its length [[2:after each layer]] and [[3:at the end]]:

$$\hl{3}{\text{end}} = w^{10} \cdot \hl{1}{\text{start}}$$`,
      goal: {
        ask: 'Find two factors and let go on each: with one about a tenth of the step arrives, with the other the step grows about ten times.',
        done: 'Both 0.8 and 1.26 are close to 1, yet ten layers blow the difference up. A deep network meets both troubles: its first layers hardly learn, or they are thrown about.',
      },
    },
  },
  limits: 'The factors multiply exactly in the limit of small steps: with a curved link a real step has a small extra. And this lesson has one path only. When a quantity reaches the result by several routes, the products of the routes are added, and a real network has a great many of them.',
  uses: 'A neural network in training walks from the error at the end back towards each weight, multiplying the factors of the layers it passes. This is called backpropagation.',
  keep: 'When one quantity drives a second and the second a third, their rates multiply, and each rate is taken where its own link stands.',
  next: { title: 'The integral as area', why: 'The way back: from a speed to the whole distance.' },
  words: words.en,
}

export default text
