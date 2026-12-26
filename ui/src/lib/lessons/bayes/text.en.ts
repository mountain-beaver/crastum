import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const seen = 'Watch the dots: 9 people who have it stepped aside, and with them 99 who do not. A positive result puts a person among those 108, and only 9 of them have it.'

const text: LessonText<Section, Reply, Words> = {
  lead: 'A good test says yes. How likely is it to be right?',
  predict: {
    title: 'What a yes is worth',
    text: 'This is an invented example. A condition is found in 10 people out of 1000. A test finds it in 9 of 10 who have it. Among those who do not, it raises a false alarm for 10 of 100.\n\nA person picked at random tests positive. How likely is it that they have the condition?',
    options: { high: 'About 9 in 10', half: 'About 1 in 2', low: 'Less than 1 in 10' },
    replies: {
      low: `Right: about 8 in 100. ${seen}`,
      half: `It is lower, about 8 in 100. ${seen}`,
      high: `It is about 8 in 100. The 9 in 10 says how often the test finds those who have it, which is another question. ${seen}`,
    },
  },
  sections: {
    crowd: {
      title: 'Count the people',
      text: 'Take a thousand people and test them all. The positive ones step aside, and two very different groups stand there: [[1:people who have the condition]] and people the test [[2:alarmed for nothing]]. Those without it are so many that even a small share of mistakes makes a crowd. Which group is larger decides [[3:what a positive result is worth]]. Three sliders set how rare the condition is, how often the test misses and how often it alarms for nothing.',
      goal: {
        ask: 'Test everyone, then make most of those who stepped aside people who have it.',
        done: 'The condition had to get commoner or the false alarms rarer. Missing fewer people was not enough: at the start there were only ten to find.',
      },
    },
    formula: {
      title: 'From counts to a formula',
      text: String.raw`A positive result cuts away everyone who tested negative. Only those who stepped aside remain, and the [[3:chance of having it]] is their share who do. Let $H$ mean “has it” and $+$ mean “positive”; the bar is read “given”:

$$\hl{3}{P(H\mid +)} = \frac{\hl{1}{P(H)\,P(+\mid H)}}{P(+)}$$

On top stand the [[1:people who have it and were found]]. Below is everyone who tested positive, the [[2:false alarms]] included. This is **Bayes' rule**: the start $P(H)$, reweighed by the evidence.`,
      goal: {
        ask: 'Make a positive result mean the condition in exactly half of the cases.',
        done: 'One half means the two groups aside are equal: as many real finds as false alarms. So the rarer the condition, the rarer the false alarms have to be.',
      },
    },
    again: {
      title: 'A second test',
      text: String.raw`Those who stepped aside are a new crowd, and in it the condition is far less rare. Test only them with a second test whose mistakes [[2:do not depend]] on the first. The [[3:answer]] of the first test is the start of the second, and the rule stays:

$$\hl{3}{P_{\text{new}}} = \frac{\hl{1}{P_{\text{old}}\,P(+\mid H)}}{P(+)}$$

Here $P(+)$ is counted in the new crowd. Most [[1:real finds]] pass again, while only one false alarm in ten does.`,
      goal: {
        ask: 'Choose how rare the condition is so that two positive results mean it in about half the cases.',
        done: 'With about 12 in 1000, one positive gives 0.10 and two give 0.50. A second test helps only if it does not repeat the mistakes of the first.',
      },
    },
    reverse: {
      title: 'Two different questions',
      text: String.raw`“How often does the test find someone who has it?” and “how often does a positive person have it?” sound alike. Both shares have the same [[1:real finds]] on top. They divide by different groups: the first by all who have it, the second by all who tested positive, [[2:false alarms]] included. So they can differ many times over:

$$\hl{1}{P(+\mid H)} \ne \hl{3}{P(H\mid +)}$$

Switch which group you divide by and watch who is counted.`,
      goal: {
        ask: 'Make the two shares equal while the test still errs both ways.',
        done: 'They meet when the false alarms are as many as the missed cases: then both shares are divided by groups of one size.',
      },
    },
  },
  limits: 'The condition and the test here are invented. The quality of a real test differs between groups of people and is known only roughly, and two tests often err for one shared reason. This lesson is about counting, not about anyone’s health.',
  uses: 'A simple spam filter counts this way: a word in a letter is the evidence, weighed by how often it turns up in spam and in ordinary mail, and by how much of each arrives.',
  keep: 'Evidence cuts away what does not fit it: the chance is a share of what is left, so how common the thing was before still counts.',
  next: { title: 'Linear regression', why: 'How to draw one line through points that will not lie on it.' },
  words: words.en,
}

export default text
