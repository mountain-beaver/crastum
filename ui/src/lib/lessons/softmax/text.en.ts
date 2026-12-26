import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'How a list of scores turns into shares, and why only the gaps between them count.',
  predict: {
    title: 'Ten more for everyone',
    text: 'A model is finishing a sentence: “The cat jumped onto the …”. It gives each candidate word a score, and a rule turns the scores into shares that add up to 100%. The words and numbers here are invented.\n\nNow every score grows by 10: the scores 3, 2, 1, 0 become 13, 12, 11, 10. What happens to the shares?',
    options: { even: 'They even out: 13 is hardly more than 10', sharp: 'The leader takes even more', same: 'They stay as they are' },
    replies: {
      even: 'Watch the shares: not one of them moved. 13 and 10 look closer than 3 and 0, but the rule never divides one score by another. It looks at how far apart they are, and that is still 3.',
      sharp: 'Watch the shares: not one of them moved. The sofa got 10 more, and so did every rival. The rule looks at how far apart the scores are, and no gap changed.',
      same: 'Not one share moved. The rule looks only at how far apart the scores are, and adding the same to all of them leaves every gap as it was.',
    },
  },
  sections: {
    shares: {
      title: 'From scores to shares',
      text: String.raw`A network ends with one number for each word, its [[1:score]] $\hl{1}{s}$. A score can be anything, below zero too. A share cannot: each must be positive, and together they must make one. So every score first goes into the exponential, which is always above zero, and then each result is divided by their sum:

$$\hl{2}{p_i} = \frac{e^{\hl{1}{s_i}}}{\sum_j e^{\hl{1}{s_j}}}$$

This rule is called **softmax**. The bar below is the whole, cut into [[2:shares]].`,
      goal: {
        ask: 'Pull every score below zero and give all four words the same share.',
        done: 'Four equal scores give quarters wherever they stand, far below zero too. A score says nothing by itself, only next to the others.',
      },
    },
    difference: {
      title: 'Only the gap counts',
      text: String.raw`Divide one [[2:share]] by another. The sum underneath is the same for both, so it cancels:

$$\frac{\hl{2}{p_a}}{\hl{2}{p_b}} = e^{\,\hl{1}{s_a} - \hl{1}{s_b}}$$

Only the gap between the two [[1:scores]] is left. With a gap of 1 the first word is $e \approx 2.72$ times as likely as the second, with a gap of 2 it is $e^2$ times. Each further point multiplies the ratio by $e$ once more. The other words have no say in it.`,
      goal: {
        ask: 'Make the sofa about 7.39 times as likely as the table, with both scores below zero, and let go.',
        done: 'The gap is 2, and where the pair stands does not matter. That is why a model may count its scores from any zero it likes.',
      },
    },
    temperature: {
      title: 'Temperature',
      text: String.raw`Before the rule, every score can be divided by one number, the [[3:temperature]] $\hl{3}{T}$:

$$\hl{2}{p_i} = \frac{e^{\hl{1}{s_i}/\hl{3}{T}}}{\sum_j e^{\hl{1}{s_j}/\hl{3}{T}}}$$

A small $\hl{3}{T}$ stretches the gaps, and the leader takes almost everything. A large $\hl{3}{T}$ squeezes them, and the [[2:shares]] grow alike. The order of the words never changes. The dashed outlines keep the shares that the scores 3, 2, 1, 0 had at $\hl{3}{T} = 1$.`,
      goal: {
        ask: 'Set the temperature to 2, then drag the scores until the shares fill the outlines again.',
        done: 'Scores 6, 4, 2, 0 at temperature 2 are the same as 3, 2, 1, 0 at temperature 1. Temperature only changes the size of the gaps.',
      },
    },
    draw: {
      title: 'Which word to take',
      text: String.raw`The shares are ready, but the sentence needs one word. A program can always take the largest [[2:share]]: then the same start gives the same word every time. Or it can draw at random: a point falls anywhere on the whole bar, and a wider part catches it more often. The [[3:temperature]] decides how bold such drawing is.

A large share is not the same as being right. It shows what the model leans to, and nothing here has checked it.`,
      goal: {
        ask: 'Draw 100 words so that the piano comes out at least 15 times.',
        done: 'Always taking the top word would never give the piano. Drawing gives it about as often as its share, and a higher temperature lets rare words in, good and bad alike.',
      },
    },
  },
  limits: 'The words and scores are invented. A real model scores tens or even hundreds of thousands of pieces of words, not four words, and often drops the very unlikely ones before it draws.',
  uses: 'A program that tells photographs apart ends the same way: a score for cat, a score for dog, a score for fox, and softmax turns them into shares.',
  keep: 'Softmax turns scores into shares that add up to one, and only the gaps count: each point of a gap multiplies the ratio by e.',
  next: { title: 'Embeddings', why: 'Before a model can score words, a word has to become numbers.' },
  words: words.en,
}

export default text
