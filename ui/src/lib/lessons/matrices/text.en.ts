import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'A table of four numbers that moves the whole plane.',
  predict: {
    title: 'Two arrows are told',
    text: 'The whole plane is about to move. Grid lines stay straight, parallel and evenly spaced, and the centre stays where it is. You are told only two things: the arrow (1, 0) will end at (2, 1), and the arrow (0, 1) at (−1, 1).\n\nA point sits at (1, 2). Where will it end up? Drag the white marker there.',
    commit: 'That is where it goes',
    replies: {
      hit: 'Exactly, (0, 3). The point was 1 step of the first arrow and 2 of the second, and after the move it still is. Only the two steps themselves have changed. So two arrows decide where everything goes.',
      stayed: 'The whole plane moved, and the point with it: it is now at (0, 3). It was 1 step of the first arrow and 2 of the second, and it still is. So two arrows decide where everything goes.',
      miss: 'It lands at (0, 3). The point was 1 step of the first arrow and 2 of the second, and after the move it still is. Only the two steps themselves have changed. So two arrows decide where everything goes.',
    },
  },
  sections: {
    columns: {
      title: 'Two columns say it all',
      text: String.raw`A move like this is written as a **matrix**. Its two columns are the landing places of the two unit arrows, first $(1, 0)$, then $(0, 1)$:

$$M = \begin{pmatrix} \hl{1}{a} & \hl{2}{b} \\ \hl{1}{c} & \hl{2}{d} \end{pmatrix}$$

Read it by columns: the [[1:first arrow]] goes to $(\hl{1}{a}, \hl{1}{c})$, the [[2:second]] to $(\hl{2}{b}, \hl{2}{d})$. Drag the two landing places and watch the grid follow. The letter F shows what happens to anything drawn on the plane.`,
      goal: {
        ask: 'Turn the whole plane a quarter turn anticlockwise.',
        done: 'You only asked where two arrows go. The first turned up to (0, 1), the second to the left, (−1, 0), and every other point had no choice but to follow.',
      },
    },
    mix: {
      title: 'Every point is a mix',
      text: String.raw`The point $(x, y)$ means $x$ steps along $(1, 0)$ and then $y$ along $(0, 1)$. After the move the same counts are taken along the **columns**:

$$M\,(x, y) = x \cdot \hl{1}{(a, c)} + y \cdot \hl{2}{(b, d)}$$

So multiplying a matrix by a vector means: take $x$ of the [[1:first column]] and $y$ of the [[2:second]], tip to tail. Here is the move from the puzzle. Choose the counts so that you arrive at the [[3:flag]].`,
      goal: {
        ask: 'Set x and y so that the mix ends on the flag.',
        done: 'Two first columns and minus one second: the move sends the point (2, −1) to (5, 1). Running a matrix backwards means solving for those counts.',
      },
    },
    order: {
      title: 'One move after another',
      text: String.raw`Two moves in a row are again one move, so again one matrix. Its columns are where [[1:(1, 0)]] and [[2:(0, 1)]] finish after both journeys.

Here are a quarter turn and a sideways stretch. Press them in turn and watch the letter F. The dashed [[3:outline]] shows where it has to arrive.

First $A$, then $B$ is written $BA$, because the point is read in from the right: $B(Av)$.`,
      goal: {
        ask: 'Bring the F onto the dashed outline with two moves.',
        done: 'Stretch first, and the bars of the F grow longer. Turn first, and it is the stem that lies sideways and gets stretched. So AB and BA differ.',
      },
    },
    area: {
      title: 'What happens to area',
      text: String.raw`Watch the square with side 1. The move turns it into a [[3:parallelogram]], and every other shape grows by the same factor. This factor is the **determinant**:

$$\det M = \hl{1}{a}\,\hl{2}{d} - \hl{2}{b}\,\hl{1}{c}$$

A negative value means the plane was turned over, as in a mirror, and the area factor is its size without the sign. Drag the [[1:first]] and [[2:second]] columns and watch the number. Some choices make it vanish.`,
      goal: {
        ask: 'Flatten the plane without making either column zero.',
        done: 'The determinant is zero: the whole plane lies on one line. Many points now share one place, so no move can send them back.',
      },
    },
  },
  limits: 'A matrix can only do moves that keep the centre in place and grid lines straight and evenly spaced: it cannot shift the whole plane or bend it. And real data is moved in spaces with far more than two directions.',
  uses: 'A 3D game turns a character by multiplying every corner of its model by the same matrix, and several turns in a row are first multiplied into one.',
  keep: 'The columns of a matrix are where the two unit arrows land, and every other point follows them.',
  next: { title: 'Eigenvectors', why: 'Almost every arrow is turned by a move. Which ones are not?' },
  words: words.en,
}

export default text
