import { describe, expect, it, vi } from 'vitest'
import { focusIsFree, undoOffer } from './deleting'

const body = {} as Element
const element = (testid: string, value = '') =>
  ({ value, ownerDocument: { body }, getAttribute: () => testid }) as unknown as Element

describe('after a topic was deleted', () => {
  it('ends the first deletion when a second one is offered', () => {
    const offer = undoOffer()
    const first = vi.fn(async () => {})
    const second = vi.fn(async () => {})
    offer.hold(1, first)
    offer.hold(2, second)
    offer.settle(2)
    expect([first.mock.calls, second.mock.calls]).toEqual([[[false]], []])
    offer.settle(undefined)
    offer.settle(undefined)
    expect(second.mock.calls).toEqual([[false]])
  })
  it('takes the focus only when nobody is using it', () => {
    const lost = Object.assign(body, { ownerDocument: { body } })
    expect(focusIsFree(lost, false)).toBe(true)
    expect(focusIsFree(element('start-input'), true)).toBe(true)
    expect(focusIsFree(element('start-input', 'why'), true)).toBe(false)
    expect(focusIsFree(element('start-input'), false)).toBe(false)
    expect(focusIsFree(element('composer-input'), true)).toBe(false)
  })
})
