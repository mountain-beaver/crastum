import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'A task that hands a smaller copy of itself on.',
  predict: {
    title: 'Ten rings',
    text: 'Rings of different sizes sit on one of three pegs, the largest at the bottom. You move one ring at a time and never put a larger ring on a smaller one. The whole tower has to end up on another peg.\n\nFor 3 rings you need 7 moves at the very least. How many do you need for 10 rings?',
    options: { few: 'About 25', hundred: 'About 100', thousand: 'About 1000' },
    replies: {
      thousand: '1023. Every new ring more than doubles the work: the whole smaller tower has to get out of the way of the new ring, and then climb back on top of it.',
      hundred: 'It is 1023, far more. Every new ring more than doubles the work: the whole smaller tower has to get out of the way of the new ring, and then climb back on top of it.',
      few: 'It is 1023. Seven more rings do not add a few moves each: every new ring more than doubles the work, because the whole smaller tower has to move out of its way and then back.',
    },
  },
  sections: {
    tower: {
      title: 'The same job, only smaller',
      text: String.raw`Watch the [[3:largest ring]]. It can move only when all the others stand together on the spare peg. So moving 3 rings means: [[1:2 rings]] aside, the [[3:largest]] across, [[1:2 rings]] back on top.

Moving 2 rings is the same job, only smaller. A solution that uses itself like this is called **recursion**. One ring takes one move, and for $n$ rings the [[2:count of moves]] $\hl{2}{M(n)}$ follows the plan:

$$\hl{2}{M(n)} = 2\,\hl{1}{M(n-1)} + \hl{3}{1}$$`,
      goal: {
        ask: 'Move all 3 rings to the right peg in 7 moves.',
        done: 'The tower of 2 was solved twice, once before the large ring and once after. A program for 100 rings says no more: solve for 99, move one, solve for 99 again.',
      },
    },
    folders: {
      title: 'Answers come back',
      text: String.raw`How many files does a folder hold, on all levels together? Count the files you see, and about each [[1:folder inside]] ask the very same question.

A folder with no folders inside can [[3:answer at once]]. Then the [[2:answers]] climb back: every waiting folder adds what came from below to its own files and hands one number up. Nobody ever counts the whole tree alone.`,
      goal: {
        ask: 'Get the number for “photos” without opening any folder outside it.',
        done: '8 files, and the rest of the tree was never touched. An inner folder is a complete question of its own, which is why the same rule can answer it.',
      },
    },
    stop: {
      title: 'Where it stops',
      text: String.raw`This function [[1:calls itself]] with a smaller number. The line with the [[3:stop]] makes no further call: it is the **base case**.

A base case alone is not enough. The calls have to reach it. Each waiting call takes some memory, so a chain that misses the stop grows until the room for calls, the stack, is full. This is called a stack overflow.`,
      goal: {
        ask: 'Change the start or the step so that the calls never meet the stop.',
        done: 'The rule n == 0 was there all along, and the numbers stepped over it. The stop n ≤ 0 is safer: it catches every chain that goes down.',
      },
    },
    back: {
      title: 'Before and after',
      text: String.raw`A call does not disappear when it hands the job on. It [[1:waits]], keeps its own $\hl{1}{n}$, and goes on from the next line when the inner call is done.

So a line before the inner call runs on the way down, and a line after it runs on the way back, the deepest call first. The very same [[2:writing]] line then gives the opposite order.`,
      goal: {
        ask: 'Make count(3) write 1 2 3.',
        done: 'Of the calls that write, the one with 1 is the deepest, and it gets to its writing line before the others. The last to begin is the first to finish.',
      },
    },
    memo: {
      title: 'The same work again',
      text: String.raw`A Fibonacci number is the sum of the two before it, and the first two, 0 and 1, are given. So fib(n) calls itself twice. The tree of [[2:calls]] repeats itself: whole [[1:branches]] grow again and again.

Write each answer down the first time, and a repeated call [[3:answers from memory]] at once, like one more base case. This is called **memoisation**. The bushy tree shrinks to one path with short twigs.`,
      goal: {
        ask: 'Make fib(6) take fewer calls than fib(5) takes without memory.',
        done: '11 against 15. Without memory fib(30) needs about 2.7 million calls, with it 59. The answer is the same, only no question is worked out twice.',
      },
    },
  },
  limits: 'These folders have no shortcuts: a link back to an outer folder would send the same rule in circles, so real programs watch for that. Real room for calls holds thousands of them, not six. And some languages do not keep a call that has nothing left to do.',
  uses: 'A browser lays out a page as boxes inside boxes: to find how tall one box is, it first works out every box inside it, by the same rule.',
  keep: 'Trust the same rule with a smaller copy of the task, add your own step, and make sure some case is small enough to need no copy.',
  next: { title: 'Hash table', why: 'Memory made recursion fast. Next: how to find a stored answer at once.' },
  words: words.en,
}

export default text
