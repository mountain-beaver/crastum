import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Not how many seconds, but how the work grows.',
  predict: {
    title: 'A thousand names',
    text: 'A program looks for names that appear twice in a list. To do it, it compares each name with each other name. A list of 1000 names takes it 1 second.\n\nThe list grows to 2000 names. The computer stays the same. How long will it take now?',
    options: { two: 'About 2 seconds', four: 'About 4 seconds', depends: 'Only the computer can tell' },
    replies: {
      four: 'Four seconds. There are twice as many names, and each of them now has twice as many others to meet. The square on the model shows it: the old second fits into the new work four times.',
      two: 'It is about 4 seconds. Twice the names would mean twice the time if each name were looked at once. Here each name also has twice as many others to meet, and the old second fits into the new work four times.',
      depends: 'The computer decides how long the first thousand takes, and here that was 1 second. What happens next it does not decide: the work grows four times, so it takes about 4 seconds.',
    },
  },
  sections: {
    row: {
      title: 'One look at each',
      text: String.raw`Start with the simplest job: find one [[3:name]] in a list that is in no order. There is nothing to do but look at the names one after another. Every look is one [[2:step]].

Luck may give you the first place. You cannot count on it, so people count the **worst case**: the name is last, or missing. In a [[1:list]] of $\hl{1}{n}$ names that is $\hl{2}{n}$ steps. Twice the list, twice the work.`,
      goal: {
        ask: 'With 8 names the worst search takes 8 looks. Make a list whose worst search takes twice as many, and show that search.',
        done: 'A missing name costs as much as the last one: every place has to be looked at. The lucky search takes 1 look however long the list is, so it says nothing about the program.',
      },
    },
    pairs: {
      title: 'Each with each',
      text: String.raw`Back to the repeats. The first name is compared with all the others, the second with all that are left, and so on. Each pair is one [[2:step]], a cell below the diagonal of the square, and there are

$$\hl{2}{\frac{n(n-1)}{2}}$$

of them. Make the [[1:list]] twice as long and compare with the [[3:dashed square]] of the old size. New names meet the old ones, and each other too.`,
      goal: {
        ask: 'With 8 names there are 28 comparisons. Make the program do about four times as much.',
        done: '16 names give 120. That is a little more than four times 28, and the longer the list, the closer to four: 1000 names give 499,500 pairs, 2000 names give 1,999,000.',
      },
    },
    halve: {
      title: 'Throw half away',
      text: String.raw`Now the list is sorted. Ask the name in the middle: it tells you which half to keep, and the other half is gone without a single look inside. Each next row of the model shows what is left after one [[2:question]].

Make the [[1:list]] twice as long and you add just one row: the first question cuts it back to the [[3:half]], the old length. The number of questions is written $\hl{2}{\log_2 n}$: how many times $\hl{1}{n}$ can be halved, rounded up.`,
      goal: {
        ask: 'Find the longest list that 4 questions cut down to one name. Check that one name more needs a fifth.',
        done: 'It is 16. With every new question the list may be twice as long, so 30 questions are enough for a billion names.',
      },
    },
    fade: {
      title: 'What stops mattering',
      text: String.raw`Two programs do the same job. One has a hundred small chores for every name: [[3:100n steps]]. The other compares every name with every name: [[2:n² steps]]. On a short list the second one wins.

Make the [[1:list]] longer. The strip stays 100 wide, the square grows both ways. So people name only how the work grows, $O(n)$ or $O(n^2)$, and leave out constant factors and smaller terms. So $\frac{n(n-1)}{2}$ is $O(n^2)$ too.`,
      goal: {
        ask: 'Find the length at which the second program does ten times as many steps as the first.',
        done: 'At 1000 names. Run the second program on a computer 10 times faster, and it only draws level there. Speed moves the meeting point further out, it does not remove it.',
      },
    },
    sort: {
      title: 'n times log n',
      text: String.raw`To put a list in order there is no need to compare every name with every name. Merge sort joins neighbours into sorted pairs, pairs into fours, and so on. One round moves every name once: $\hl{1}{n}$ [[2:moves]].

The sorted runs double each time, so there are $\log_2 n$ rounds. Altogether:

$$\hl{2}{n \log_2 n}$$

Twice the [[1:names]] is a little more than twice the work.`,
      goal: {
        ask: 'Sort a list in which every name is moved 5 times.',
        done: '32 names, 5 rounds, 160 moves, while comparing each with each would take 496 comparisons. For a million names it is about 20 million against 500 billion.',
      },
    },
  },
  limits: 'We count one kind of step and treat all steps as equal. Real ones differ: reading from memory, from a disk and over a network differ in time by thousands of times and more. And on short lists the constants we left out may decide which program wins.',
  uses: 'A database keeps a sorted index, so finding one row among millions takes a few dozen comparisons instead of a walk through all of them.',
  keep: 'Ask not how long it takes but what happens when the input doubles: the work may gain one step, double, or grow four times.',
  next: { title: 'Recursion', why: 'In halving and in merge sort alike, the task hands on a smaller copy of itself.' },
  words: words.en,
}

export default text
