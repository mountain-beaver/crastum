// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'
import { taskKeys } from './task-keys'

afterEach(() => vi.useRealTimers())

describe('Enter on a verdict', () => {
  it('does not skip a wrong answer for a moment, then goes on', () => {
    vi.useFakeTimers()
    const form = document.createElement('form')
    form.innerHTML = `<h2 tabindex="-1">Not yet</h2><button type="button" data-testid="review-next" data-hold-until="${Date.now() + 600}">Next</button>`
    document.body.replaceChildren(form)
    const next = vi.fn()
    form.querySelector('button')!.addEventListener('click', next)
    const enter = () => {
      const event = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })
      form.querySelector('h2')!.addEventListener('keydown', (e) => taskKeys(e, form), { once: true })
      form.querySelector('h2')!.dispatchEvent(event)
      return event
    }
    vi.advanceTimersByTime(250)
    expect(enter().defaultPrevented).toBe(true)
    expect(next).not.toHaveBeenCalled()
    vi.advanceTimersByTime(400)
    enter()
    expect(next).toHaveBeenCalledOnce()
  })
})

describe('keys of a task behind Settings', () => {
  it('do nothing while Settings are open, also with the focus on the page', () => {
    const form = document.createElement('form')
    form.innerHTML = '<button type="button" data-testid="choice">One</button>'
    const answered = vi.fn()
    form.querySelector('button')!.addEventListener('click', answered)
    const settings = document.createElement('dialog')
    settings.setAttribute('data-app-modal', '')
    document.body.replaceChildren(form, settings)
    const press = () => {
      document.body.addEventListener('keydown', (e) => taskKeys(e, form), { once: true })
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true, cancelable: true }))
    }
    press()
    expect(answered).not.toHaveBeenCalled()
    settings.remove()
    press()
    expect(answered).toHaveBeenCalledOnce()
  })
})

describe('scoped keys in micro-check (V4)', () => {
  it('picks options with 1-9 and submits or advances with Enter only while focus is inside the card', () => {
    const card = document.createElement('div')
    card.innerHTML = `
      <p tabindex="-1">Pick one</p>
      <button type="button" data-testid="choice" aria-pressed="false">First</button>
      <button type="button" data-testid="choice" aria-pressed="false">Second</button>
    `
    const composer = document.createElement('textarea')
    document.body.replaceChildren(card, composer)

    const clicked: number[] = []
    const choices = card.querySelectorAll<HTMLButtonElement>('[data-testid=choice]')
    choices.forEach((btn, idx) =>
      btn.addEventListener('click', () => {
        clicked.push(idx)
        btn.setAttribute('aria-pressed', 'true')
      }),
    )
    const onSubmit = vi.fn()
    const opts = { scoped: true, nextSelector: '[data-testid=check-next]', onSubmit }

    // Digits in the composer never choose an option.
    composer.addEventListener('keydown', (e) => taskKeys(e, card, opts))
    composer.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true, cancelable: true }))
    expect(clicked).toEqual([])

    // Focus on document.body also does nothing when scoped.
    document.body.addEventListener('keydown', (e) => taskKeys(e, card, opts), { once: true })
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true, cancelable: true }))
    expect(clicked).toEqual([])

    // Inside the card: 2 chooses the second option, Enter submits.
    card.addEventListener('keydown', (e) => taskKeys(e, card, opts))
    card.querySelector('p')!.dispatchEvent(new KeyboardEvent('keydown', { key: '2', bubbles: true, cancelable: true }))
    expect(clicked).toEqual([1])

    choices[1].dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
    expect(onSubmit).toHaveBeenCalledOnce()

    // After verdict: Enter clicks check-next.
    const nextBtn = document.createElement('button')
    nextBtn.type = 'button'
    nextBtn.dataset.testid = 'check-next'
    const nextClick = vi.fn()
    nextBtn.addEventListener('click', nextClick)
    card.appendChild(nextBtn)
    card.querySelector('p')!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
    expect(nextClick).toHaveBeenCalledOnce()
  })
})

describe('keys while options are closed', () => {
  it('ignores 1-9 and opens options on Enter instead of submitting', () => {
    const form = document.createElement('form')
    form.innerHTML = `
      <h2 tabindex="-1">Question</h2>
      <button type="button" data-testid="options-open">Show options</button>
      <button type="button" data-testid="review-unknown">I don't know</button>
    `
    document.body.replaceChildren(form)
    const opened = vi.fn()
    const unknown = vi.fn()
    const submitted = vi.fn()
    form.querySelector('[data-testid=options-open]')!.addEventListener('click', opened)
    form.querySelector('[data-testid=review-unknown]')!.addEventListener('click', unknown)
    const opts = { onSubmit: submitted }

    const press = (key: string) => {
      const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })
      form.querySelector('h2')!.addEventListener('keydown', (e) => taskKeys(e, form, opts), { once: true })
      form.querySelector('h2')!.dispatchEvent(event)
      return event
    }

    expect(press('1').defaultPrevented).toBe(false)
    expect(press('2').defaultPrevented).toBe(false)
    expect(opened).not.toHaveBeenCalled()
    expect(unknown).not.toHaveBeenCalled()
    expect(submitted).not.toHaveBeenCalled()

    expect(press('Enter').defaultPrevented).toBe(true)
    expect(opened).toHaveBeenCalledOnce()
    expect(submitted).not.toHaveBeenCalled()
    expect(unknown).not.toHaveBeenCalled()
  })
})
