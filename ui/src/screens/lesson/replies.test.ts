// The flows of the topics: one each, kept across screens, stopped only on purpose.
import { describe, expect, it } from 'vitest'
import { clearNewAnswer, flowFor, replyStateOf, resetReplyStates, setReplyState, stopReplies, type Flow } from './replies'

function fake(endsAfter = 0) {
  const flow = {
    phase: 'streaming',
    stops: 0,
    stop() {
      this.stops += 1
      if (endsAfter >= 0) setTimeout(() => (this.phase = 'idle'), endsAfter)
    },
  }
  return flow satisfies Flow
}

describe('flowFor', () => {
  it('gives a topic the same flow on every visit and stops nothing', () => {
    const a = { id: 'a' }
    const first = flowFor(a, fake)
    const other = flowFor({ id: 'b' }, fake)
    expect(flowFor(a, fake)).toBe(first)
    expect(other).not.toBe(first)
    expect(first.stops + other.stops).toBe(0)
  })

  it('stops the flow of a topic that was read anew', async () => {
    const old = flowFor({ id: 'c' }, fake)
    expect(flowFor({ id: 'c' }, fake)).not.toBe(old)
    await Promise.resolve()
    expect(old.stops).toBe(1)
  })
})

describe('stopReplies', () => {
  it('stops one topic and waits for its end', async () => {
    const one = flowFor({ id: 'd' }, () => fake(30))
    const two = flowFor({ id: 'e' }, fake)
    await stopReplies('d')
    expect([one.stops, one.phase, two.stops]).toEqual([1, 'idle', 0])
  })

  it('does not wait for ever for a reply that will not end', async () => {
    const stuck = flowFor({ id: 'f' }, () => fake(-1))
    await stopReplies('f', 40)
    expect(stuck.phase).toBe('streaming')
  })
})

describe('topic reply status (V3)', () => {
  it('tracks answering and new answer states and clears new on open without clearing answering', () => {
    resetReplyStates()
    expect(replyStateOf('t-1')).toBeNull()

    setReplyState('t-1', 'answering')
    expect(replyStateOf('t-1')).toBe('answering')
    // Opening a topic while it is still answering keeps the answering dot.
    clearNewAnswer('t-1')
    expect(replyStateOf('t-1')).toBe('answering')

    setReplyState('t-1', 'new')
    expect(replyStateOf('t-1')).toBe('new')
    clearNewAnswer('t-1')
    expect(replyStateOf('t-1')).toBeNull()
  })

  it('clears the answering status once stopReplies finishes', async () => {
    resetReplyStates()
    flowFor({ id: 'g' }, () => fake(10))
    setReplyState('g', 'answering')
    await stopReplies('g')
    expect(replyStateOf('g')).toBeNull()
  })
})
