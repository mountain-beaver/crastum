import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'The few arrows a move does not turn, and why they decide everything.',
  predict: {
    title: 'Again and again',
    text: 'Here is a move of the plane, the matrix with the columns (2, 1) and (1, 2). Take twelve arrows pointing all round and apply the move to them again and again. The arrows grow, so we watch only where each one points.\n\nWhat will you see after several moves?',
    options: { own: 'Each arrow keeps a direction of its own', gather: 'Nearly all of them gather along one line', spin: 'They keep going round the centre' },
    replies: {
      gather: 'Yes. Ten of the twelve end up along one line, at both its ends. Only the two that stand exactly across it stay out. Both lines are special, and they decide what a repeated move does.',
      own: 'That holds for the arrows on two lines only. All the others turn, and in the end ten of the twelve lie along one line, while two stand exactly across it. Those two lines decide what a repeated move does.',
      spin: 'There is turning, but it ends: ten of the twelve gather along one line and stay there. The other two stand exactly across it and never turn. These two lines decide what a repeated move does.',
    },
  },
  sections: {
    find: {
      title: 'Arrows that keep their line',
      text: String.raw`Take another move, with the columns $(3, 1)$ and $(0, 2)$. It takes your [[1:arrow v]] and makes [[2:Av]] of it, usually turned. A few arrows stay on their own line and are only stretched:

$$\hl{2}{A v} = \hl{3}{\lambda}\,\hl{1}{v}$$

Such a $\hl{1}{v}$ is an **eigenvector**, and the [[3:stretch factor]] $\hl{3}{\lambda}$ (say “lambda”) is its **eigenvalue**. A negative value would mean turned back. Turn v and hunt for those lines.`,
      goal: {
        ask: 'Turn v until Av lies on its line, and find both such lines.',
        done: 'Two lines, stretched by 3 and by 2, and they are not at a right angle. Every arrow along such a line is an eigenvector, long or short, forwards or back.',
      },
    },
    compute: {
      title: 'How to find the number',
      text: String.raw`Back to the first move. Bring both sides of $Av = \hl{3}{\lambda} v$ together: $(A - \hl{3}{\lambda} E)\,v = 0$, where $E$ leaves every arrow as it is. So $A - \hl{3}{\lambda} E$ sends a whole line of arrows to zero. It flattens the plane, and its determinant is zero:

$$\begin{gathered} \det\begin{pmatrix} 2-\hl{3}{\lambda} & 1 \\ 1 & 2-\hl{3}{\lambda} \end{pmatrix} \\ = (2-\hl{3}{\lambda})^2 - 1 = 0 \end{gathered}$$

Try [[3:values]] on the slider. The arrows that fall to zero are the [[1:eigenvectors]].`,
      goal: {
        ask: 'Find both values of λ at which the plane goes flat.',
        done: 'They are the two roots, 1 and 3. Solve the equation, put each root back in, and see which arrows it sends to zero.',
      },
    },
    repeat: {
      title: 'The strongest line wins',
      text: String.raw`Split any arrow into two parts, one along each special line. A move multiplies the first by 3 and the second by 1. After $n$ moves:

$$A^n v = \hl{3}{3^n}\,(\text{part 1}) + 1^n\,(\text{part 2})$$

The first part grows so fast that the other stops mattering: the [[2:arrow]] leans towards the [[3:strong line]]. This is why nearly all twelve arrows gathered there. Choose a [[1:start]], then repeat the move and watch the angle.`,
      goal: {
        ask: 'Find a start that never leans to the strong line, and repeat the move thrice.',
        done: 'That start has no part along the strong line, so there is nothing to grow. The slightest nudge gives it such a part, and in the end that part wins.',
      },
    },
    turn: {
      title: 'A quarter turn keeps no line',
      text: String.raw`Now the move only turns the plane. A quarter turn sends every [[1:arrow v]] to an [[2:arrow Av]] at a right angle to it, so none stays on its line. The matrix with the columns $(0, 1)$ and $(-1, 0)$ gives an equation that agrees:

$$\lambda^2 + 1 = 0$$

No real number solves it. So not every move has eigenvectors among real arrows, and such a turn cannot be taken apart line by line.`,
      goal: {
        ask: 'Find a turn, not a full one, after which arrows keep their line.',
        done: 'A half turn sends each arrow to its opposite: every arrow is an eigenvector, and λ is −1.',
      },
    },
  },
  limits: 'Not every move has two such lines: a quarter turn has none, and a shear, which slides rows of the grid along each other, has only one. With complex numbers eigenvalues always exist, but they are no longer a stretch you can draw on this sheet.',
  uses: 'PageRank, the method Google Search began with, takes an eigenvector of the matrix of links, found by applying that matrix again and again.',
  keep: 'An eigenvector keeps its line under the move, and its eigenvalue says how many times it is stretched.',
  next: { title: 'The exponential', why: 'What grows by the same factor at every step, as the arrow on the strong line does.' },
  words: words.en,
}

export default text
