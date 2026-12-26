import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Do not search for the place. Work it out from the key itself.',
  predict: {
    title: 'A million names',
    text: 'A program keeps a million records, each a name and a phone number. While they stand in alphabetical order, halving finds one in about 20 looks.\n\nSuppose it may lay them out any way it likes. How many looks would it need, on average, to find one?',
    options: { twenty: 'About 20, it cannot do better', ten: 'About 10', one: '1 or 2' },
    replies: {
      one: '1 or 2. The place of a record has to be worked out from the record itself: then the program does not search, it goes there. The model uses numbers instead of names, and for the key 157 it has opened one cell.',
      ten: '1 or 2 are enough. Halving chooses its way by asking questions, but there need be no choosing at all: work the place out from the record and open only that. The model has found the key 157 like this.',
      twenty: '1 or 2 are enough. Twenty are needed when the place is learnt by asking. It can instead be worked out from the record, and only that place opened. The model has found the key 157 like this.',
    },
  },
  sections: {
    place: {
      title: 'Work out the place',
      text: String.raw`The table has 8 [[2:cells]], numbered 0 to 7. A rule sends every [[1:key]] to one of them: divide by 8 and keep what is left over.

$$\hl{2}{i} = \hl{1}{k} \bmod 8$$

Here $\bmod$ means the remainder of a division. Such a rule is called a **hash function**. Storing and searching use the same one, so a search computes the number of a cell and [[3:looks only there]].`,
      goal: {
        ask: 'Put the four keys into the cells the rule names.',
        done: 'Finding any of them costs one division and one look. With 8 million cells the calculation would be the same.',
      },
    },
    collide: {
      title: 'Two keys in one cell',
      text: String.raw`There are far more possible keys than cells, so sooner or later one [[2:cell]] is given to two of them. This is a **collision**. Both [[1:keys]] stay there in a chain, one after the other.

Having arrived, the program compares the keys in turn, and each comparison is one more [[3:look]]. Collisions start long before the table is full: any pair of keys can meet, and there are far more pairs than keys.`,
      goal: {
        ask: 'Add keys until searching for one of them takes 3 looks.',
        done: 'The keys of one chain share a remainder, so they differ by 8, 16, 24 and so on. The calculation gives the cell, and inside it the search is one by one again.',
      },
    },
    grow: {
      title: 'When it gets crowded',
      text: String.raw`The more keys there are for each [[2:cell]], the longer the chains and the dearer the search. So the table watches its **load**: the number of keys $n$ divided by the number of cells $m$.

When it is crowded, the table is doubled. [[1:Every key]] is placed anew by $\hl{2}{i} = \hl{1}{k} \bmod m$, because $m$ has changed. That is long work, but rare. Afterwards a search takes few [[3:looks]] again.`,
      goal: {
        ask: 'Add keys until a search takes 2 looks on average. Then bring it back to 1.5 or less without taking any out.',
        done: 'On doubling a key either keeps its cell number or moves on by exactly the old number of cells. So about half of them move.',
      },
    },
    rule: {
      title: 'A poor rule',
      text: String.raw`All of this rests on [[1:keys]] spreading evenly over the [[2:cells]]. Here every key is a multiple of 12, and there are 12 cells. Every remainder is zero, so the table has become a plain list. This is the **worst case**: a search can take as many [[3:looks]] as there are keys.

Real hash functions mix the key well first. Then a search takes constant time on average, but nothing promises it for one particular set of keys.`,
      goal: {
        ask: 'With 8 cells these six keys crowd into two of them. Find an even smaller table where each key gets a cell of its own.',
        done: '7 and 12 share no divisor but 1, so multiples of 12 get different remainders. 8 and 12 share the divisor 4, and the keys only ever reached cells 0 and 4. That is why a prime size is often chosen.',
      },
    },
  },
  limits: 'Here a key is a small number and the whole rule is a remainder. Real tables mix the bits of the key first, and some put colliding keys into free cells nearby instead of a chain. Computing the rule also takes longer for a longer key.',
  uses: 'Dictionaries and sets in Python are hash tables. For strings, Python mixes a random number into the rule each time it starts, so that a stranger cannot prepare names that all land in one cell.',
  keep: 'Work the place out from the key, leave the table room so that chains stay short, and remember that one or two looks is an average, never a promise.',
  next: { title: 'Graphs', why: 'A table keeps things one by one. Next: what the links between them can tell.' },
  words: words.en,
}

export default text
