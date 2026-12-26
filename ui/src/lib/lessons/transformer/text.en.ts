import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'What happens inside while a model writes you an answer.',
  predict: {
    title: 'How many words at once?',
    text: 'You ask a language model for a paragraph. What comes back hangs together: an opening, examples, a conclusion, as if it had all been ready in advance.\n\nHow much text does one run of its network give, one pass from input to output?',
    options: { all: 'The whole paragraph at once', sentence: 'One sentence', one: 'One piece: a word or a part of one' },
    replies: {
      one: 'Yes. A run gives shares for the next piece only: one is chosen, written down, and everything runs again. That does not rule out preparation inside: researchers have found a model getting a rhyme ready several words ahead. But what comes out is one piece each time.',
      all: 'Far less, in fact. A run gives shares for the next piece only: one is chosen, written down, and everything runs again. Inside, a model may prepare something ahead, a rhyme for instance, but it hands out one piece at a time.',
      sentence: 'Less still. A run gives shares for the next piece only: one is chosen, written down, and everything runs again. Inside, a model may prepare something ahead, a rhyme for instance, but it hands out one piece at a time.',
    },
  },
  sections: {
    loop: {
      title: 'One loop',
      text: String.raw`Text is cut into pieces: words or parts of words. Each piece becomes numbers. Layers add something to them. From the numbers of the last one come shares: how well each piece of the vocabulary would continue the text. One is [[1:chosen and written down]], and it all starts again.

Here the vocabulary has nine pieces, and each has just two numbers, so it can stand on a plane as a point. Everything is computed for real: open the stages and check. The [[3:additions]] are drawn as arrows.`,
      goal: {
        ask: 'Write the sentence to its full stop, taking a piece that is not the most likely at least once.',
        done: 'The model does not take a choice back: the next runs carry on from the text as it now is. That is why two answers to one question can differ.',
      },
    },
    order: {
      title: 'Order has to be added',
      text: String.raw`Attention adds up what it takes from the pieces, and a sum does not care about the order of its terms. “Five minus two” and “two minus five” look alike to it. So the [[2:numbers of its place]], first, second, third, are added to the numbers of every piece beforehand.

On the plane “is” gathers its [[3:additions]] in each of the two sentences, one after another. The way of the first is solid, of the second dashed.`,
      goal: {
        ask: 'Make the model unable to tell one sentence from the other.',
        done: 'Without places both ways end at one point, though the sentences have different answers: 3 and −3. From equal numbers only the same thing can follow.',
      },
    },
    add: {
      title: 'Add, do not replace',
      text: String.raw`A real model has many layers, all built alike: attention takes from other pieces, then a small network works on each piece by itself. Both [[3:add a correction]] to the numbers that were there and never write over them.

See why. Here are three [[1:pieces]] on a plane and layers of attention alone. Add them one by one, and switch between adding and replacing.`,
      goal: {
        ask: 'Make the layers wipe out the difference between the pieces.',
        done: 'Three different pieces ran into one point: which was “five” and which “minus” can no longer be told. Adding keeps what was there and only refines it.',
      },
    },
    grow: {
      title: 'Each with each',
      text: String.raw`Attention compares pieces in pairs: each with itself and with all the earlier ones. A text of 10 pieces has 55 such [[3:pairs]], and a text of $n$ [[1:pieces]] has

$$\frac{n(n+1)}{2}$$

Make the text longer and watch the table. Its size decides how much there is to compute and to keep, one reason why a model limits how long a conversation may be.`,
      goal: {
        ask: 'Find the shortest text in which there are more pairs than four times 55.',
        done: '21 pieces were enough, a text a little over twice as long. The pairs grow roughly as the square of the length.',
      },
    },
    likely: {
      title: 'Likely is not the same as true',
      text: String.raw`Where do the shares come from? In training, the numbers of a model are tuned so that it guesses the next piece better across a huge number of texts. Whether what those texts say is true, nobody checks at this point.

Here is a tiny library: [[1:lines]] from a textbook and from a tale. This toy model simply counts what came after “The Moon is made of”. A real one does not count lines, it tunes numbers, but it leans the same way.`,
      goal: {
        ask: 'Keep two textbook lines and give “cheese” a share of 0.75.',
        done: 'The model states an untruth with confidence, and nothing in it is broken: a share reflects what was in the texts, not what is so.',
      },
    },
  },
  limits: 'This is a toy: nine pieces of two numbers each, one layer, and numbers fitted for the picture. A real model has a vocabulary of tens of thousands of pieces or more, hundreds or thousands of numbers per piece, and usually tens of layers. Its attention takes questions, labels and contents, not the raw numbers. The numbers are rescaled between layers, and what earlier runs computed is stored so that it is not computed again. To save time, some systems guess several pieces in one run. Many present models take place into account inside attention itself. Order is lost entirely only with a single layer: several layers with the future shut would pick up some of it even without places. And to turn a text continuer into something you can talk to, the model is trained further.',
  uses: 'This is how chat assistants that answer questions and write code are built: the loop goes round once for every piece of the answer.',
  keep: 'A language model works out shares for the next piece from the whole text, chooses one, writes it down and starts again.',
  next: { title: 'The AI series ends here', why: 'Everything in this loop is built from parts you have met: arrows, softmax, attention and training by gradient descent.', last: true },
  words: words.en,
}

export default text
