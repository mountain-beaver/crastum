import { describe, expect, it } from 'vitest'
import { content } from '../../lib/bridge/content'
import { closestTopics } from './match'

const topics = content.topics()
const pick = (q: string) => closestTopics(topics, q, 1)[0]?.id ?? null

describe('closest built-in topic', () => {
  it('finds each topic from everyday wording', () => {
    expect(pick('Why does sine look like a wave?')).toBe('sine')
    expect(pick('unit circle')).toBe('sine')
    expect(pick('trigonometry')).toBe('sine')
    expect(pick('how to shift a quadratic')).toBe('parabola')
    expect(pick('gradient of a straight line')).toBe('slope')
    expect(pick('springs and pendulums')).toBe('harmonic')
    expect(pick('pendulum')).toBe('harmonic')
    expect(pick('Ohm’s law')).toBe('ohm')
    expect(pick('voltage and current')).toBe('ohm')
    expect(pick('binary search')).toBe('binary-search')
    expect(pick('exponents')).toBe('powers-of-two')
    expect(pick('doubling every year')).toBe('powers-of-two')
    expect(pick('what are powers of two')).toBe('powers-of-two')
    expect(pick('rise over run')).toBe('slope')
    expect(pick('binary numbers')).toBe('powers-of-two')
    expect(pick('binary digit')).toBe('powers-of-two')
    expect(pick('binary digits')).toBe('powers-of-two')
  })

  it('matches every topic by its own title', () => {
    for (const t of topics) expect(pick(t.title)).toBe(t.id)
  })

  it('says nothing when no topic is close', () => {
    expect(pick('')).toBeNull()
    expect(pick('   ')).toBeNull()
    expect(pick('what is')).toBeNull()
    expect(pick('French irregular verbs')).toBeNull()
    expect(pick('photosynthesis')).toBeNull()
    expect(pick('motion')).toBeNull()
    // Everyday words do not claim a lesson for a request about something else.
    expect(pick('French numbers: one, two, three')).toBeNull()
    expect(pick('a line of a poem')).toBeNull()
    expect(pick('square dance')).toBeNull()
    expect(pick('current events')).toBeNull()
    expect(pick('search engines')).toBeNull()
    expect(pick('phase of the moon')).toBeNull()
  })
})

describe('closest built-in topics', () => {
  it('ranks related lessons for a topic no lesson covers', () => {
    // Two words of a title relate; one shared word ("motion") is too weak.
    expect(closestTopics(topics, 'Search in a binary tree', 3).map((t) => t.id)).toEqual(['binary-search'])
    expect(closestTopics(topics, 'Motion pictures', 3)).toEqual([])
    expect(closestTopics(topics, 'French irregular verbs', 3)).toEqual([])
    expect(closestTopics(topics, 'binary numbers', 3).map((t) => t.id)).toEqual(['powers-of-two'])
  })
})
