// @vitest-environment jsdom
// Focus handoff after restoring a withdrawn task: next row button, else section summary, else page heading.
import { afterEach, describe, expect, it } from 'vitest'
import { focusAfterRestore } from './place-view'

afterEach(() => {
  document.body.replaceChildren()
})

describe('focusAfterRestore', () => {
  it('moves focus to the next row button, or to the section summary when restoring the last row', () => {
    document.body.innerHTML = `
      <main id="main">
        <h1 tabindex="-1" data-page-heading>Physics</h1>
        <details data-testid="withdrawn" open>
          <summary tabindex="0">Taken out of the review · 2</summary>
          <ul>
            <li><button type="button" data-testid="withdrawn-restore">Put back 1</button></li>
            <li><button type="button" data-testid="withdrawn-restore">Put back 2</button></li>
          </ul>
        </details>
      </main>
    `
    const summary = document.querySelector<HTMLElement>('summary')!
    const list = document.querySelector<HTMLElement>('ul')!
    const buttons = list.querySelectorAll<HTMLButtonElement>('[data-testid="withdrawn-restore"]')

    // Index 0 restored -> remaining button at index 0 gets focus.
    focusAfterRestore(list, summary, 0)
    expect(document.activeElement).toBe(buttons[0])

    // Last row restored -> no button at index 2, so summary gets focus.
    focusAfterRestore(list, summary, 2)
    expect(document.activeElement).toBe(summary)

    // Whole section unmounted after restoring the last task -> page heading gets focus.
    document.querySelector('details')!.remove()
    focusAfterRestore(list, summary, 0)
    expect(document.activeElement).toBe(document.querySelector('h1'))
  })
})
