import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'How a word becomes a place, and what it means for two places to be near.',
  predict: {
    title: 'A reader that has seen nothing',
    text: 'A program has never seen a cat or a bus, or anything else. All it ever had is a great pile of text. Ask it which word is closest to “cat”, and it may well answer “dog”.\n\nWhat could it possibly go by?',
    options: { letters: 'By the letters the words are made of', neighbours: 'By the words that stand around them', nothing: 'By nothing: somebody had to tell it' },
    replies: {
      letters: 'Watch the words find their places. Cat and dog end up together, bus and tram together, and their letters have little in common. Each word was placed by the words that stand around it.',
      neighbours: 'That is all it has, and it goes a long way. Each word here is placed by just two counts: how often it stands near “feed” and near “repair”.',
      nothing: 'Nobody told it. Watch the words find their places: each is put there by two counts, how often it stands near “feed” and near “repair”.',
    },
  },
  sections: {
    company: {
      title: 'Known by its neighbours',
      text: 'The program counts the sentences in which a word stands with “feed” and with “repair”. Two counts are two coordinates, and the word becomes a [[1:place]]. These counts are invented.\n\nNow a word you have never met, in all the sentences there are:\n\n“Feed the glim before school.”\n“Did anyone feed the glim?”\n“We feed our glim at seven.”\n“Grandpa will repair the glim’s cage.”\n\nPut [[1:glim]] where its counts say.',
      goal: {
        ask: 'Count the four sentences and drag glim to its place.',
        done: 'Glim landed by the cat and the dog. You still do not know what a glim is, only that people treat the word much as they treat those.',
      },
    },
    angle: {
      title: 'Direction, not length',
      text: String.raw`A word that turns up often has large counts, a rare one small counts. Its [[1:arrow]] from the corner gets longer, though it keeps the same company. So words are compared by the angle between their arrows, through its [[2:cosine]]:

$$\hl{2}{\cos\theta} = \frac{\hl{1}{a} \cdot \hl{1}{b}}{|\hl{1}{a}|\,|\hl{1}{b}|}$$

Here $\hl{1}{a} \cdot \hl{1}{b}$ means: multiply the counts in pairs and add. $|\hl{1}{a}|$ is the square root of the sum of the squared counts.

It is 1 for arrows that point the same way and 0 for arrows at a right angle.`,
      goal: {
        ask: 'Move kitten to at least 5 away from cat, keeping the likeness 0.99 or more.',
        done: 'By distance this kitten is now nearer to a moped than to a cat. By angle it is still the cat’s twin, only mentioned less often.',
      },
    },
    steps: {
      title: 'A step that means something',
      text: String.raw`Real maps are not counted by hand. A network adjusts hundreds of numbers for each word until it guesses the neighbours well, and no single number has a name. Yet a [[3:direction]] can carry a meaning. Take the [[3:step]] from cat $a$ to kitten $b$ and add it to another word $c$:

$$\hl{1}{c} + (\hl{3}{b - a})$$

The answer is the nearest word to where you land, the three words of the question left aside.`,
      goal: {
        ask: 'Carry the step to the end from the horse, and then from the sheep.',
        done: 'From the horse it lands by the foal. From the sheep it lands by wool, not by the lamb. Real maps too get such sums right only some of the time.',
      },
    },
    texts: {
      title: 'The map repeats its texts',
      text: 'Places come from texts, so other texts give another map. In tales a [[1:mouse]] is fed, in computer magazines it is repaired. Mix the two and watch how [[2:alike]] it is to a hamster and to a keyboard.\n\nWhatever the texts say again and again, the map keeps, unfair habits of speaking about people included. A program that relies on the map carries them on unless somebody checks.',
      goal: {
        ask: 'Find the mix of texts in which mouse is as like a hamster as a keyboard, and let go.',
        done: 'Half and half: 0.80 to each, and at home with neither. One place has to serve both senses, unless the sentence around the word is allowed to move it.',
      },
    },
  },
  limits: 'The counts, the places and the pairs here are invented to fit on a flat picture. Real maps have hundreds of numbers for each word, learned by a network, and sums like the one from cat to kitten come out only for some words.',
  uses: 'A search can find a page about a couch when you typed “sofa”, because the two words stand close on its map.',
  keep: 'A word gets its place from the company it keeps: near means used alike, judged by angle, and the map repeats whatever its texts say.',
  next: { title: 'Attention', why: 'How the other words of a sentence move this one towards the right sense.' },
  words: words.en,
}

export default text
