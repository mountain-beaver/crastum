// Which buttons of the help ladder stand where: the check card holds the solution back until the
// second wrong attempt, then offers it as a button of its own.
import { render } from 'svelte/server'
import type { ComponentProps } from 'svelte'
import { describe, expect, it } from 'vitest'
import HelpPanel from './HelpPanel.svelte'

const noop = () => {}
const html = (over: Partial<ComponentProps<typeof HelpPanel>>) =>
  render(HelpPanel, { props: { help: [], nextHint: 'principle', offered: false, busy: false, onhint: noop, onoffer: noop, onconfirm: noop, ondecline: noop, ...over } }).body
const shows = (out: string) => ({ hint: out.includes('data-testid="hint-button"'), solution: out.includes('data-testid="solution-button"') })

describe('HelpPanel', () => {
  it('offers only the hint while the solution is held back', () => {
    expect(shows(html({ solution: 'held' }))).toEqual({ hint: true, solution: false })
    expect(shows(html({ solution: 'held', nextHint: 'worked_example' }))).toEqual({ hint: false, solution: false })
  })

  it('shows the solution as its own button, beside a hint that is left', () => {
    expect(shows(html({ solution: 'open' }))).toEqual({ hint: true, solution: true })
    expect(shows(html({ solution: 'open', nextHint: 'worked_example' }))).toEqual({ hint: false, solution: true })
    expect(shows(html({ solution: 'open', nextHint: null }))).toEqual({ hint: false, solution: false })
  })

  it('asks for confirmation once offered, with no second button', () => {
    const out = html({ solution: 'open', offered: true, nextHint: 'worked_example' })
    expect(out).toContain('data-testid="solution-confirm"')
    expect(shows(out)).toEqual({ hint: false, solution: false })
  })

  it('keeps the ladder of a lesson question, the solution last, on every host', () => {
    expect(shows(html({ nextHint: 'worked_example' }))).toEqual({ hint: true, solution: false })
  })
})
