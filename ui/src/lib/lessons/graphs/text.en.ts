import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import { words, type Words } from './words'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Roads, friendships and links between pages can be drawn as one picture.',
  predict: {
    title: 'Seven bridges',
    text: 'In the city of Königsberg a river flowed round an island and cut the city into four pieces of land. Seven bridges joined them. People asked whether one could take a walk that crosses every bridge exactly once.\n\nTry it on the model: tap a piece of land, then a neighbouring one. What do you say?',
    options: { start: 'Yes, from the right place', long: 'Yes, but the way is very hard to find', never: 'No, wherever you start' },
    replies: {
      never: 'Right, there is no such walk. Leonhard Euler proved it in the 18th century, and graph theory begins with his argument. Four points and seven lines are enough to see why.',
      start: 'No, wherever you start: at least one bridge is left over. Leonhard Euler proved it in the 18th century. Four points and seven lines are enough to see why.',
      long: 'There is nothing to find: no such walk exists. Leonhard Euler proved it in the 18th century, without trying every walk. Four points and seven lines were enough.',
    },
  },
  sections: {
    shape: {
      title: 'Only points and lines',
      text: String.raw`Neither the width of the river nor the shape of the island matters to the walk. All that matters is what is joined to what. Make every piece of land a point and every bridge a [[1:line]].

This is a **graph**: the points are its vertices and the lines its edges. The number of lines at a point is its [[2:degree]]. Roads between towns, friendships and links between pages are drawn the same way.`,
      goal: {
        ask: 'Draw the city as a graph: between two points put as many lines as there are bridges between those pieces of land.',
        done: 'The degrees 5, 3, 3 and 3 add up to 14, exactly twice the number of bridges. Every line has two ends, so the sum of degrees is always even.',
      },
    },
    odd: {
      title: 'In and out',
      text: String.raw`Passing through a point, you arrive by one [[1:bridge]] and leave by another. Its bridges are used up in pairs. If the [[2:degree]] is odd, one bridge is left without a partner: the walk has to start or end at that point.

A walk has only one start and one end. So with more than two [[2:odd points]] there is no walk. With two or none there always is one, if the graph is **connected**, that is, all in one piece. Königsberg has four.`,
      goal: {
        ask: 'Add one bridge, then cross every bridge once.',
        done: 'Two odd points are left, and the walk goes from one to the other. With no odd points it would end where it began.',
      },
    },
    rings: {
      title: 'Rings from the start',
      text: String.raw`How do you find the way with the fewest links? Put the start into a [[3:queue]]. Take the first point from it and add its neighbours that you have not seen to the end.

The search spreads in rings: first all points one [[2:step]] from the start, then two, and so on. It is called **breadth first search**. The first [[1:way]] it finds to a point has the fewest steps.`,
      goal: {
        ask: 'Draw one new link so that I is 2 steps away, and let the search confirm it.',
        done: 'Several links do it: what is needed is one point in the middle, next to both A and I. One good link shortens the way for many points at once.',
      },
    },
    order: {
      title: 'Queue or stack',
      text: String.raw`Now put the [[3:waiting points]] on a stack and take the one that went on last. Neighbours go on in the order of the alphabet, and one that was waiting already moves to the top. The [[1:search]] follows one branch deep and turns back only at a dead end. This is **depth first search**.

Both searches need marks on what they have visited: without them a ring of links can be walked for ever.`,
      goal: {
        ask: 'Do the whole stack search yourself: each time tap the point that is taken next.',
        done: 'The same points and links, another order. Depth first is fine for looking at everything, but its way to a point can be long.',
      },
    },
    length: {
      title: 'When links have lengths',
      text: String.raw`On a map every road has a [[2:length]], say minutes of driving. Breadth first search counts only links, so it would choose two slow roads and miss four quick ones.

What has to be compared here is the [[2:sum]] of lengths along a [[1:way]]. Dijkstra’s algorithm also grows from the start, but each time it takes the point whose sum is the smallest so far.`,
      goal: {
        ask: 'Build the quickest way from A to F out of the points.',
        done: 'Four roads take 10 minutes, and two roads take 17. A navigator cares about the sum of minutes, not the number of crossings.',
      },
    },
  },
  limits: 'Every link here goes both ways. Links between pages and one-way streets need arrows, and their rules differ. Dijkstra’s algorithm can be trusted only while no length is negative.',
  uses: 'A search engine’s crawler follows the links of sites and remembers the addresses it has seen, and a navigator looks for a route in a graph of roads.',
  keep: 'Turn the problem into points and links, then ask: how many links a point has, what can be reached, and which way is cheapest.',
  next: { title: 'The computing series ends here', why: 'Counting work, a task inside a task, a computed place and links: most programs are built from these four.', last: true },
  words: words.en,
}

export default text
