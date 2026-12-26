import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'How to learn which way to turn a million knobs without trying them one by one.',
  predict: {
    title: 'A million knobs',
    text: 'A network has a million knobs. To train it you need a slope for each: how much the loss changes when that knob moves a little. You may run an example through the network and work out the loss as often as you like.\n\nHow much extra work does it take to learn all million slopes for one example?',
    options: { each: 'A million more runs, one per knob', part: 'Thousands of runs, if done cleverly', one: 'About as much as one or two more runs' },
    replies: {
      one: 'Right. One pass backwards is enough, and it holds about as much work as one or two runs: almost everything needed is shared between the knobs. In the picture the slopes go from right to left.',
      each: 'That works too, but it is a million runs for one example. There is a shorter way: one pass backwards, with about as much work as one or two runs. Almost everything needed is shared between the knobs.',
      part: 'Even less is needed. One pass backwards is enough, with about as much work as one or two runs: almost everything needed is shared between the knobs.',
    },
  },
  sections: {
    nudge: {
      title: 'Nudge it and look',
      text: String.raw`Here is a tiny network. The input $x = 2$ is multiplied by the [[1:weight]] $w_1$, the [[1:bias]] $b$ is added, and the result goes through ReLU, which turns negative numbers into zero. Then it is multiplied by the [[1:weight]] $w_2$. The loss is $(y - 4)^2$.

The plainest way to find a [[2:slope]]: move the knob by 0.001 and work everything out again.

$$\hl{2}{\frac{\partial L}{\partial w}} \approx \frac{L(\hl{1}{w} + 0.001) - L(\hl{1}{w})}{0.001}$$`,
      goal: {
        ask: 'Nudge all three knobs one by one, then name the one that changes the loss most.',
        done: 'Three knobs took three extra runs. A network with a million knobs would take a million for one example.',
      },
    },
    back: {
      title: 'From right to left',
      text: String.raw`Nothing has to be nudged. Every operation knows its own [[3:local slope]]: how many times it enlarges a small change of its input. Along a chain these numbers multiply.

Start at the end: find the [[2:slope]] by $y$, then step by step multiply it by local slopes, moving to the left. For example:

$$\hl{2}{\frac{\partial L}{\partial w_2}} = \hl{2}{\frac{\partial L}{\partial y}} \cdot \hl{3}{h}$$`,
      goal: {
        ask: 'Open all the slopes from right to left, choosing each time what to multiply by.',
        done: 'The slope by y served all three knobs and was worked out once. So one pass back is enough, however many knobs there are.',
      },
    },
    meet: {
      title: 'Where roads meet',
      text: String.raw`Often one signal goes on by two roads. Here $h$ is multiplied twice, by the weight $w_2$ and by the weight $w_3$. The results are added. Move $h$ and the loss answers along both roads at once. So the [[2:slopes]] that come back by different roads are added. In the picture each share stands on its road and their sum under $h$:

$$\hl{2}{\frac{\partial L}{\partial h}} = \hl{2}{\frac{\partial L}{\partial y}} \cdot \hl{1}{w_2} + \hl{2}{\frac{\partial L}{\partial y}} \cdot \hl{1}{w_3}$$`,
      goal: {
        ask: 'Make the slope by h zero while the loss is not zero.',
        done: 'The two roads carry equal shares with opposite signs. Moving h adds to y along one road exactly what it takes away along the other.',
      },
    },
    closed: {
      title: 'A closed gate',
      text: String.raw`ReLU works like a gate. It lets a positive number through as it is, and its [[3:local slope]] is 1. On a negative input it gives zero, and a small change of the input changes nothing: the local slope is 0.

Multiplying by zero lets nothing back. All the [[2:slopes]] further left become zero, however large the loss is.`,
      goal: {
        ask: 'Set w₁ so that this example has nothing to teach any of the three knobs.',
        done: 'The slope by w₂ is zero too: behind a closed gate h is zero. A step of descent on this example moves nothing, although the loss is 16. Only other examples can help here.',
      },
    },
    vanish: {
      title: 'A long chain',
      text: String.raw`A deep network has many links, and the [[3:local slopes]] multiply one after another. Let all ten be equal to a number $r$. Then the start of the chain gets the final [[2:slope]] multiplied by $r^{10}$:

$$\hl{2}{g_{0}} = \hl{3}{r}^{10} \cdot \hl{2}{g_{10}}$$

If $r$ is well below 1 the slope fades fast, if well above 1 it blows up. The sigmoid, another bend, never has a local slope above 0.25.`,
      goal: {
        ask: 'Choose r so that the start gets at least half of the final slope and at most double.',
        done: 'Only a narrow band around 1 works. This is one reason why starting weights and bends are chosen with care: the factors should stay close to one.',
      },
    },
  },
  limits: 'In a real network large tables of numbers travel along the roads instead of single numbers, and a local slope becomes a table too. The way back needs numbers worked out on the way forward. They have to be kept, so training takes much more memory than using a finished network. ReLU has no slope exactly at zero, and one is assigned by convention.',
  uses: 'Libraries for training neural networks keep a record of the operations on the way forward, then walk it from the end and work out all the slopes themselves.',
  keep: 'The slope by a knob is the product of local slopes from the end to it; where roads meet the shares are added, and one pass back serves all knobs.',
  next: { title: 'Overfitting', why: 'The network can now learn from examples. The question is what it will learn.' },
  words: words.en,
}

export default text
