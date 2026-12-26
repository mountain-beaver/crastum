import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'What an arrow is, how arrows add, and how much one goes along another.',
  predict: {
    title: 'Across the river',
    text: 'A boat must cross a river 20 metres wide. Its engine drives it at 4 metres a second, pointed straight at the other bank. The water flows sideways at 3 metres a second and carries the boat downstream. In still water the crossing takes 5 seconds.\n\nHow long does it take in this river?',
    options: { longer: 'Longer than 5 seconds: the path is longer', same: 'Exactly 5 seconds', shorter: 'Less than 5 seconds: the boat moves faster' },
    replies: {
      same: 'Exactly. Both boats stay level all the way. The water moves the boat sideways and neither helps nor hinders the way across. The path is longer, 25 metres, but it is travelled faster, at 5 metres a second.',
      longer: 'Watch the two boats: they stay level all the way and arrive together at 5 seconds. The path is longer, 25 metres, but the boat also covers it faster. The water moves it sideways only.',
      shorter: 'The boat does move faster over the ground, 5 metres a second, but its path is longer too, 25 metres. Both boats arrive at 5 seconds: the water moves it sideways only.',
    },
  },
  sections: {
    step: {
      title: 'An arrow is a step',
      text: String.raw`The boat made two movements at once, and each can be drawn as an arrow. Such an arrow, a **vector**, is not a place. It is a step: so far to the right, so far up. Two numbers say it all, and [[1:arrow a]] is $\hl{1}{a} = (3, 2)$.

A minus means left or down. The length follows from Pythagoras: $\sqrt{3^2+2^2}$. Where the arrow starts is no part of it. Draw the same step from anywhere and it is still the same vector, like the [[2:second arrow]] you are about to make.`,
      goal: {
        ask: 'Drag the tip of arrow b until it is the same vector as a.',
        done: 'The two arrows share no point, and yet they are one vector. That is why a velocity or a force can be drawn wherever it is convenient.',
      },
    },
    sum: {
      title: 'Steps add, tip to tail',
      text: String.raw`Do one step, then the next from where you landed. The single arrow from the start to the finish is their **sum**. In numbers, add right with right and up with up.

The boat now has a stronger [[1:engine]], 5 metres a second, which you can point anywhere. The [[2:current]] is still $(3, 0)$ metres a second. What the boat does over the ground is the [[3:sum]]:

$$\hl{3}{a+b} = (\hl{1}{a_x} + \hl{2}{b_x},\ \hl{1}{a_y} + \hl{2}{b_y})$$`,
      goal: {
        ask: 'Point the engine so that the boat goes straight across.',
        done: 'You had to aim upstream: the sideways 3 of the engine cancels the 3 of the water. The price is that only 4 of the 5 metres a second lead across.',
      },
    },
    scale: {
      title: 'A number times a step',
      text: String.raw`A number in front of a vector stretches it: $2a$ is the same step twice, $0.5a$ is half of it. A minus turns it round, so $-a$ leads back the way you came. Each of the two numbers is multiplied:

$$\hl{1}{k\,a} = (\hl{1}{k}\,a_x,\ \hl{1}{k}\,a_y)$$

Walk the step [[2:b]] first. From its end take some number of steps [[1:a]] and finish on the [[3:flag]].`,
      goal: {
        ask: 'Find the number k that brings you to the flag.',
        done: 'The number came out negative: you went against the arrow. So subtracting a vector is adding it turned round.',
      },
    },
    along: {
      title: 'How much along',
      text: String.raw`How much does [[2:b]] go in the direction of [[1:a]]? Drop a perpendicular from the tip of b onto the line of a: the piece cut off is the [[3:shadow]] of b.

The **dot product** is the length of a times that shadow, counted negative if the shadow points backwards. No angle is needed to find it:

$$\hl{3}{a \cdot b} = \hl{1}{a_x}\hl{2}{b_x} + \hl{1}{a_y}\hl{2}{b_y}$$

It gives a single number, not an arrow.`,
      goal: {
        ask: 'Make the dot product zero without shrinking b to nothing.',
        done: 'Zero means a right angle: b goes neither along a nor against it. Turn b further and the number turns negative.',
      },
    },
  },
  limits: 'These arrows live on a flat sheet and have two numbers. Data often has hundreds of numbers in one vector: sums and dot products are worked out the same way, pair by pair, but no longer drawn. And a real river flows faster in the middle than at the banks.',
  uses: 'In a computer game, how brightly a surface is lit comes from the dot product of the direction to the lamp and the direction the surface faces: a surface turned away gets no light.',
  keep: 'An arrow is a step: steps add tip to tail, and the dot product says how much one goes along the other.',
  next: { title: 'Matrices', why: 'What happens when every arrow of the plane is moved at once.' },
  words: words.en,
}

export default text
