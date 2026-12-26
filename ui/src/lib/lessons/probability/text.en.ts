import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const marked =
  'Record 2. Look at the marked stretches: the coin gave six alike in a row, the made-up record never more than three. In 40 tosses of a fair coin, five or more alike in a row turn up about 74 times in 100. People avoid long runs, expecting chance to take turns.'

const text: LessonText<Section, Reply, Words> = {
  lead: 'One toss stays a mystery. The share of many does not.',
  predict: {
    title: 'Which record is the coin',
    text: 'Here are two records of 40 coin tosses each. A filled circle is heads, an empty one is tails.\n\nOne record came from a coin (here a random generator stands in for it). The other was made up by someone trying to make it look as random as possible.\n\nWhich one is the coin?',
    options: { top: 'Record 1 is the coin', bottom: 'Record 2 is the coin', even: 'There is no telling' },
    replies: {
      bottom: `You picked the coin. It is ${marked}`,
      top: `It is the other one, ${marked}`,
      even: 'Nobody can be certain: a fair coin gives every record of 40 tosses with equal chance. Still, the clue is strong. Fewer than 5 records in 100 have no four alike in a row, and Record 1 is one of those. The coin wrote Record 2.',
    },
  },
  sections: {
    share: {
      title: 'One throw and many',
      text: String.raw`Throw a thumbtack. It lands [[1:point up]] or on its side, and nobody can say which comes next. Nor can the chance be reasoned out as with a coin: a tack has no equal sides. So throw it again and again, and watch the [[3:share]] of throws with the point up. At first it jumps. Later it hardly moves.

$$\hl{3}{\text{share}} = \frac{\hl{1}{\text{point up}}}{\text{all throws}}$$

The number the share settles towards is the **probability** of the event. One throw stays unknown, a long series does not.`,
      goal: {
        ask: 'Throw at least 300 times, drag the dashed line to where the share holds, and check it.',
        done: 'A tack has no equal sides to count. This number could only be found by throwing, and a new series would come close to it again.',
      },
    },
    drown: {
      title: 'Luck is not paid back',
      text: String.raw`Now a fair coin and a lucky start: ten heads in a row. Are [[1:heads]] now less likely, to make up for it? No. The coin remembers nothing, and the next toss is still even. Yet the [[3:share]] returns to one half. Pair heads with tails: the pairs fill both sides of the bar, and only the [[1:heads without a pair]] stay in the middle.

$$\hl{3}{\text{share}} = \frac12 + \frac{\hl{1}{\text{lead}}}{2\cdot\text{tosses}}$$

In a long series the gap between heads and tails usually even grows, only far more slowly than the series.`,
      goal: {
        ask: 'Let heads lead by more than 10 and still bring their share down to 0.55 or lower.',
        done: 'Heads are further ahead than after the lucky start, yet the share is almost a half. Early luck is not returned, it is drowned.',
      },
    },
    grid: {
      title: 'Count the equal outcomes',
      text: String.raw`A die has six equal faces, so nothing has to be thrown: each face has probability 1/6. Two dice give 36 pairs, and none is favoured, because one die does not care about the other. Then probability is counting:

$$\hl{3}{P} = \frac{\hl{1}{\text{pairs you want}}}{36}$$

Order matters: 2 on the first die and 5 on the second is one pair, 5 and 2 is another. Picture one die red and the other white. Mark the [[1:pairs you want]] in the table.`,
      goal: {
        ask: 'Find the sum that comes up most often and mark every pair that gives it.',
        done: 'Six pairs of 36 give 7, one in six, while 2 has a single pair. The pairs are equally likely, the sums are not.',
      },
    },
    area: {
      title: 'Both at once',
      text: String.raw`Toss a coin and roll a die. [[1:Heads]] comes in one half of the tries. Among those, [[2:a five or a six]] comes in one third, as among all others, since the die knows nothing about the coin. So [[3:both]] happen in a third of a half:

$$\hl{3}{P(A\text{ and }B)} = \hl{1}{P(A)}\cdot\hl{2}{P(B)}$$

On the square it is an area, width times height. Multiply only when one event tells nothing about the other: such events are called **independent**.`,
      goal: {
        ask: 'Make each event happen in at least 6 tries of 10, and both together in fewer than 4 of 10.',
        done: 'A part of a part is smaller than either of them. Two events that are each likely may well come together less than half the time.',
      },
    },
    atleast: {
      title: 'At least once',
      text: String.raw`How likely is [[1:at least one six]] in several rolls? Counting every way is long. Turn it around: this fails only if every roll misses. One roll misses with 5/6, rolls are independent, so the misses multiply:

$$\hl{3}{P} = 1 - \left(\frac56\right)^n$$

Each new roll takes one sixth off what was still left without a six. That rest melts fast but never reaches zero: no number of rolls makes a six certain.`,
      goal: {
        ask: 'Find the fewest rolls that make a six more likely than no six, then press “That is the fewest”.',
        done: 'Three sixths make a half only on paper: adding counts a series with two sixes twice. Three rolls give 0.42, four give 0.52.',
      },
    },
  },
  limits: 'The coin, the tack and the dice here are ideal, and a program only imitates chance. A real tack on another table may behave differently. The share settles for tries made under the same conditions that do not affect each other. Where conditions drift, there may be nothing for it to settle at.',
  uses: 'A help line cannot know who will call next, but from thousands of past calls it sees what share arrives in each hour and plans its shifts by it.',
  keep: 'Probability is the share an event takes in a very long series: one try stays unknown, and an independent try owes nothing to those before it.',
  next: { title: "Bayes' rule", why: 'What a probability turns into when new evidence arrives.' },
  words: words.en,
}

export default text
