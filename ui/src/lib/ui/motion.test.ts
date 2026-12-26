import { describe, expect, it } from 'vitest'
import { actAtOnce, takeAtOnce } from './motion'

/** A press as the browser sends it: `detail` counts the clicks of a double click. */
function send(target: EventTarget, type: string, detail: number): boolean {
  let reached = false
  const seen = () => { reached = true }
  target.addEventListener(type, seen)
  target.dispatchEvent(new CustomEvent(type, { detail, cancelable: true }))
  target.removeEventListener(type, seen)
  return reached
}

describe('a choice acted on at the press', () => {
  it('tells one closing layer to play no exit', () => {
    actAtOnce(null)
    expect([takeAtOnce(), takeAtOnce()]).toEqual([true, false])
  })
  it('keeps the second click of a double click from the page', () => {
    const page = new EventTarget()
    actAtOnce(page)
    expect(['mousedown', 'mouseup', 'click', 'dblclick'].map((type) => send(page, type, 2))).toEqual([false, false, false, false])
  })
  it('lets the next first press through, and everything after it', () => {
    const page = new EventTarget()
    actAtOnce(page)
    expect(send(page, 'mousedown', 1)).toBe(true)
    expect(send(page, 'click', 2)).toBe(true)
  })
  it('lets a click made by a key through', () => {
    const page = new EventTarget()
    actAtOnce(page)
    expect(send(page, 'click', 0)).toBe(true)
  })
})
