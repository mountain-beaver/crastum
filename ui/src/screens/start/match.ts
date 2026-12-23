// Built-in topics related to a request: the learner's own topic offers them as links.
import type { Topic, TopicId } from '../../lib/demo'

/** Words a learner may use for each topic, besides the words of its title and opening question. */
// Only words that point to one topic on their own: everyday words such as "two", "line", "square",
// "current" or "search" would claim a lesson for requests about something else ("French numbers:
// one, two, three", "a line of a poem"). Titles still add their own words with a lower weight.
const WORDS: Record<TopicId, string[]> = {
  sine: ['sin', 'sine', 'sines', 'cosine', 'cos', 'trig', 'trigonometry', 'unit circle', 'radian', 'radians', 'sine wave'],
  parabola: ['parabola', 'parabolas', 'quadratic', 'quadratics', 'vertex form', 'shift a parabola'],
  slope: ['slope', 'gradient', 'linear function', 'linear equation', 'steepness', 'rise over run', 'straight line'],
  harmonic: ['harmonic', 'oscillation', 'oscillations', 'oscillator', 'pendulum', 'pendulums', 'spring constant', 'simple harmonic'],
  ohm: ['ohm', 'ohms', 'voltage', 'resistance', 'resistor', 'resistors', 'electric current', 'ampere', 'amperes'],
  'binary-search': ['binary search', 'bisection', 'sorted list', 'sorted array'],
  'powers-of-two': ['powers of two', 'power of two', 'exponent', 'exponents', 'exponential', 'doubling', 'binary number', 'binary numbers', 'binary digit', 'binary digits'],
}

/** Words that carry no topic on their own ("what is", "how does"). */
const STOP = new Set(
  'a an and are as at be by can do does for from how i in is it learn me of on or teach the to understand want what when where which who why with work works you about explain'.split(' '),
)

function words(text: string, keepStops = false): string[] {
  return text
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[’']s\b/g, '')
    .split(/[^a-z0-9]+/)
    .filter((w) => w && (keepStops || !STOP.has(w)))
}

/** The request as words, plus all its words joined (phrases may contain "of" or "a"). */
function parse(request: string): { req: string[]; joined: string } {
  return { req: words(request), joined: ` ${words(request, true).join(' ')} ` }
}

/**
 * Score of one topic for a request: `listed` counts the words of the list above (phrases three,
 * single words two), `title` the words of the title the request shares (one each). Only listed
 * words name a topic on their own; title words relate a request to it.
 */
function score(topic: Topic, request: string[], joined: string): { listed: number; title: number } {
  let listed = 0
  for (const phrase of WORDS[topic.id]) {
    if (phrase.includes(' ')) {
      if (joined.includes(` ${phrase} `)) listed += 3
    } else if (request.includes(phrase)) listed += 2
  }
  const titleWords = new Set(words(topic.title))
  const title = new Set(request.filter((w) => titleWords.has(w))).size
  return { listed, title }
}

/**
 * Up to `n` built-in topics related to the request, closest first: a listed word, or at least two
 * words of the title. One shared title word is too weak ("Motion pictures" is not Harmonic motion).
 */
export function closestTopics(topics: readonly Topic[], request: string, n: number): Topic[] {
  const { req, joined } = parse(request)
  if (!req.length) return []
  return topics
    .map((topic) => {
      const { listed, title } = score(topic, req, joined)
      return { topic, s: listed > 0 || title >= 2 ? listed + title : 0 }
    })
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s)
    .slice(0, n)
    .map((x) => x.topic)
}
