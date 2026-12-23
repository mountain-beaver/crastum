// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { toast } from '../ui'
import { data } from './app.svelte'
import { followExternal } from './links'
import { tutor } from './tutor.svelte'

const openLink = vi.fn(() => Promise.resolve())

function click(html: string, button = 0): MouseEvent {
  document.body.innerHTML = html
  const e = new MouseEvent(button ? 'auxclick' : 'click', { bubbles: true, cancelable: true, button })
  // Prevented at the end in any case: jsdom has nowhere to go.
  document.body.querySelector('b')!.dispatchEvent(e)
  return e
}

describe('links that leave the app', () => {
  beforeEach(() => {
    openLink.mockClear()
    vi.spyOn(data, 'host', 'get').mockReturnValue('native')
    vi.spyOn(tutor, 'port', 'get').mockReturnValue({ openLink } as unknown as typeof tutor.port)
    vi.spyOn(toast, 'show').mockImplementation(() => undefined as never)
    window.addEventListener('click', followExternal)
    window.addEventListener('auxclick', followExternal)
  })
  afterEach(() => {
    window.removeEventListener('click', followExternal)
    window.removeEventListener('auxclick', followExternal)
    vi.restoreAllMocks()
  })

  it('go to the host with a click and a middle click', () => {
    const link = '<a target="_blank" href="https://example.org/a"><b>x</b></a>'
    expect(click(link).defaultPrevented).toBe(true)
    expect(click(link, 1).defaultPrevented).toBe(true)
    expect(openLink.mock.calls).toEqual([[{ url: 'https://example.org/a' }], [{ url: 'https://example.org/a' }]])
  })

  it('stay closed for plain http, with a reason', () => {
    expect(click('<a target="_blank" href="http://example.org/"><b>x</b></a>').defaultPrevented).toBe(true)
    expect(openLink).not.toHaveBeenCalled()
    expect(toast.show).toHaveBeenCalledOnce()
  })

  it('leave the links of the app and the browser alone', () => {
    expect(click('<a href="#x"><b>x</b></a>').defaultPrevented).toBe(false)
    vi.spyOn(data, 'host', 'get').mockReturnValue('web')
    expect(click('<a target="_blank" href="https://example.org/"><b>x</b></a>').defaultPrevented).toBe(false)
    expect(openLink).not.toHaveBeenCalled()
  })
})
