import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'How a word in a text finds out what it means right there.',
  predict: {
    title: 'What is “it”?',
    text: 'Take the sentence “The trophy does not fit in the suitcase because it is too big”, and the same one ending in “small”. In the first, “it” is the trophy. In the second, the suitcase. The last word changes, and “it” moves.\n\nNow read one word at a time and stop at “it”, with the rest covered. Can you already say what it stands for?',
    options: { cat: 'Yes, the trophy: the sentence starts with it', box: 'Yes, the suitcase: it is the nearer noun', wait: 'No: the word that decides has not come yet' },
    replies: {
      wait: 'Right. With only the beginning in view, “it” may turn out to be either. The last word decides. It is uncovered now, and “it” reaches for the trophy. Put “small” in its place.',
      cat: 'You may well guess so, but it is a bet. Had the sentence ended in “small”, “it” would be the suitcase. A word that was covered decides. Change it under the picture.',
      box: 'Being nearer does not settle it: with “big” at the end, “it” is the trophy, the farther noun. With “small” it is the suitcase. A word that was covered decides. Change it under the picture.',
    },
  },
  sections: {
    look: {
      title: 'Whom to take from',
      text: String.raw`A model holds each word as a list of numbers (where they come from is the lesson on embeddings). At first the numbers of “it” hold no trophy and no suitcase. **Attention** lets a word take part of the content of other words: [[3:much from one, a little from another]]. All the shares together make one.

Here the model reads the whole sentence. Choose the [[1:word that takes]]: the thicker the arc and the longer the bar, the larger the share.`,
      goal: {
        ask: 'Change the last word and find one more word that moves from the trophy to the suitcase together with “it”.',
        done: 'It is the last word itself: “big” was said of the trophy, “small” of the suitcase. “Does not fit” still looks at the trophy, for that is what fails to fit. Each word has its own shares.',
      },
    },
    ask: {
      title: 'Question and label',
      text: String.raw`Where do the shares come from? From the numbers of each word three new lists are made. A [[1:question]]: what the word is after. A [[2:label]]: what others find it by. A [[3:content]]: what it hands over. They are called query, key and value.

The question of “it” is checked against every label, and the better the match, the larger the share. The new “it” is put together from the three contents, each counted with its share. Question and labels are drawn here as arrows.`,
      goal: {
        ask: 'Turn the question until the new “it” has more “leather” than “gold”, and let go.',
        done: 'No content was touched. You changed only the question, and the word came to mean something else. How to make questions, labels and contents is what a model learns.',
      },
    },
    score: {
      title: 'Score and share',
      text: String.raw`How well two arrows match is told by their dot product: multiply their numbers pair by pair and add. A [[2:label]] checked against the [[1:question]] gets a **score**:

$$s = \hl{1}{q}\cdot\hl{2}{k}$$

A score may be negative, a share may not. So the scores go through softmax: each becomes the positive number $e^{s}$, divided by the sum of all of them. A higher score gets a larger [[3:share]], and together they make exactly one.`,
      goal: {
        ask: 'Make all three words get the same share.',
        done: 'A question of length zero scores 0 everywhere, and equal scores give equal shares. A word with nothing to ask takes a little from everyone.',
      },
    },
    later: {
      title: 'No peeking',
      text: String.raw`So far the model read the whole sentence, and any word could see any other. A model that writes adds one word at a time: when it reaches “it”, [[3:nothing further exists yet]]. It is trained the same way: the cells where a word would take from later ones are shut, and the shares of the row are divided anew.

In the table a [[1:row]] shows whom one word takes from. Close the future and watch the row of “it”.`,
      goal: {
        ask: 'Close the future. Find the word that can now take only from itself, and the word that has lost nothing.',
        done: 'The first word has nobody to take from, the last sees everything. “It” in between decides blind, trophy and suitcase nearly even. The matter can only be settled where both “it” and “big” are in view.',
      },
    },
    heads: {
      title: 'Several heads',
      text: String.raw`One question per word is too few. It matters who is meant, which word stands next, where the action goes. So attention runs as several **heads** at once. Each has its own [[1:questions]], [[2:labels]] and [[3:contents]], and what they take is combined afterwards.

There are three heads here, without names. Switch between them and watch whom each word takes from.`,
      goal: {
        ask: 'One head seems to ask “where?”. Find it and check it on “does not fit”.',
        done: 'It is head 3: there “does not fit” looks at the suitcase. Head 1 looks for what is meant, head 2 at the neighbour on the left. Nobody hands out these roles: they form in training and cannot always be put in words.',
      },
    },
  },
  limits: 'All the numbers here are made up for the picture. In a real model each list holds tens or hundreds of numbers, the text is not necessarily cut into words, and the score is also divided by a number that depends on the length of the list before softmax. What is taken is added to the old numbers of the word, not put in their place. One layer alone would not move “it” from the trophy to the suitcase because of the last word: that is the result of several layers. And attention shares do not explain why a model answered as it did: they are one of very many steps inside it.',
  uses: 'A neural translator, writing its next word, uses attention to look back at the words of the source sentence it needs right then, even where the two languages order them differently.',
  keep: 'Attention works like this: the question of a word is checked against labels, and the better the match, the larger the share of that content the word takes.',
  next: { title: 'The transformer', why: 'How attention, repeated many times over, becomes a model that writes text.' },
  words: words.en,
}

export default text
