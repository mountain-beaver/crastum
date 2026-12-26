import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'How a machine finds the bottom without seeing it.',
  predict: {
    title: 'In the fog',
    text: 'You are standing on a slope in thick fog. You can feel the ground under your feet and see nothing beyond a few steps. You want the lowest place in the whole area. To your right the ground goes down.\n\nWhere is that lowest place?',
    options: { left: 'To the left', right: 'To the right', unknown: 'I cannot tell from here' },
    replies: {
      right: 'The fog is gone. There is a valley on the right, but the deepest one was on the left, behind the hill. The slope under your feet was honest about the next step. About the whole area it said nothing.',
      left: 'It is on the left, behind the hill. But the ground did not tell you that: it was pulling you to the right. The slope under your feet is honest about the next step and says nothing about the whole area.',
      unknown: 'Nobody could. The slope under your feet is honest about the next step and says nothing about the whole area. Going down to the right, you would have missed the deepest valley.',
    },
  },
  sections: {
    rule: {
      title: 'A step against the slope',
      text: String.raw`This is how nearly every neural network learns. Picture a model with a single [[1:knob]] $\hl{1}{w}$. The ball shows where it is turned, the height shows the **loss**: how badly the model does its job. We want to get low.

The machine does not see the curve. It knows only the [[2:slope]] where it stands. A positive slope means the curve rises to the right, so go left. A negative one means go right. That is why the slope is subtracted:

$$\hl{1}{w} \leftarrow \hl{1}{w} - \hl{3}{\eta} \cdot \hl{2}{L'(w)}$$

You choose the [[3:step size]] $\hl{3}{\eta}$ (say “eta”).`,
      goal: {
        ask: 'Put the ball on either side and take steps until it settles at the bottom.',
        done: 'You never changed the rule, yet the steps got shorter by themselves. Near the bottom the slope is almost zero, and so is the step.',
      },
    },
    size: {
      title: 'Too small, too large',
      text: String.raw`The rule stays, the [[3:step size]] decides everything. If it is tiny, the ball crawls and you pay with time. If it is larger, the ball arrives in a few steps. Larger still, and it flies over the bottom and lands on the opposite side.

Here is the trap. If that side is steeper, the [[2:slope]] there is larger, so the next jump is longer, and every step takes the ball higher. The rule is not broken. The slope at a point simply does not know what the ground is like a whole [[3:step]] away.`,
      goal: {
        ask: 'Find a step size that throws the ball out of the valley.',
        done: 'This is called divergence. On this curve the border is exactly 1: there the ball jumps from side to side forever at the same height.',
      },
    },
    map: {
      title: 'Two knobs',
      text: String.raw`With two knobs the curve becomes a landscape. You look at it from above: each ring joins places with the same loss, the bottom is in the middle.

Now there are two slopes, one along $a$ and one along $b$. Together they make the [[2:gradient]], an arrow pointing where the ground rises fastest. The [[1:point]] goes the opposite way, across the rings. Each knob follows the old rule with a slope of its own:

$$\hl{1}{a} \leftarrow \hl{1}{a} - \hl{3}{\eta}\,\hl{2}{L'_a} \qquad \hl{1}{b} \leftarrow \hl{1}{b} - \hl{3}{\eta}\,\hl{2}{L'_b}$$`,
      goal: {
        ask: 'Find a start from which the path runs straight, without zigzags.',
        done: 'On the axis of the ravine one of the two slopes is zero. From almost anywhere else the steepest way down points past the bottom, and the point bounces between the walls.',
      },
    },
    valleys: {
      title: 'A bottom, but the wrong one',
      text: String.raw`Back to the fog, now without it. This landscape has two bottoms, and in both the [[2:slope]] is zero. A [[3:step]] is the step size times the slope, so there it is zero as well. The ball stops for good and never learns that there is a lower place behind the hill.

The start decides where it ends. So people train a model several times from different places, and take larger steps at first: they carry the ball over small pits.`,
      goal: {
        ask: 'Let the ball go so that it ends in the deepest valley.',
        done: 'The border runs along the top of the hill. Move the start across it by a hair, and the ending is a different one.',
      },
    },
  },
  limits: 'A real model has millions or billions of knobs, and no picture can show that. Closed pits are rarer there; long flat stretches and saddles get in the way more often. The slope is also measured on a random handful of examples, not on all of them, so a real path trembles.',
  uses: 'A language model guesses the next word, misses, and each of its billions of knobs moves a little against its own slope. Then comes the next piece of text.',
  keep: 'Each knob moves against its own slope, and the steeper the slope, the longer the move.',
  next: { title: 'The neuron', why: 'What these knobs are, and why a model needs so many.' },
  words: words.en,
}

export default text
