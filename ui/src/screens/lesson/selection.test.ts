// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { MAX_QUOTE, quoteOf } from './selection'

function select(startNode: Node, startOffset: number, endNode: Node, endOffset: number): Range {
  const range = document.createRange()
  range.setStart(startNode, startOffset)
  range.setEnd(endNode, endOffset)
  return range
}

describe('quoteOf', () => {
  it('returns empty string for a collapsed range or selection outside a tutor reply', () => {
    document.body.innerHTML = `
      <div data-testid="sent-message"><p>Learner question</p></div>
      <div data-testid="tutor-reply"><p>Tutor answer</p></div>
    `
    const learnerText = document.querySelector('[data-testid="sent-message"] p')!.firstChild!
    expect(quoteOf(select(learnerText, 0, learnerText, 7))).toBe('')

    const tutorText = document.querySelector('[data-testid="tutor-reply"] p')!.firstChild!
    expect(quoteOf(select(tutorText, 2, tutorText, 2))).toBe('')
  })

  it('extracts a whole inline or display KaTeX formula from its TeX annotation', () => {
    document.body.innerHTML = `
      <div data-testid="tutor-reply">
        <p>Here is <span class="math-inline"><span class="katex"><span class="katex-mathml"><math><semantics><annotation encoding="application/x-tex">x^2 + 1</annotation></semantics></math></span><span class="katex-html">x2+1</span></span></span> in prose.</p>
      </div>
    `
    const p = document.querySelector('p')!
    const htmlPart = p.querySelector('.katex-html')!.firstChild!
    // Selecting only part of the rendered formula expands to the whole TeX annotation.
    expect(quoteOf(select(htmlPart, 0, htmlPart, 1))).toBe('$x^2 + 1$')

    // Selecting across prose and part of the formula keeps prose and the whole formula.
    const lead = p.firstChild!
    expect(quoteOf(select(lead, 0, htmlPart, 1))).toBe('Here is $x^2 + 1$')
  })

  it('strips colour marks from prose and TeX annotations', () => {
    document.body.innerHTML = `
      <div data-testid="tutor-reply">
        <p>The [[1:height]] equals <span class="math-inline"><span class="katex"><annotation encoding="application/x-tex">\\hl{1}{\\sin \\theta}</annotation><span class="katex-html">sin</span></span></span>.</p>
      </div>
    `
    const p = document.querySelector('p')!
    expect(quoteOf(select(p.firstChild!, 0, p.lastChild!, 1))).toBe('The height equals $\\sin \\theta$.')
  })

  it('clips long selections to 600 code points without splitting a surrogate pair', () => {
    const body = 'a'.repeat(MAX_QUOTE - 1) + '😀' + 'bcdef'
    document.body.innerHTML = `<div data-testid="tutor-reply"><p>${body}</p></div>`
    const text = document.querySelector('p')!.firstChild!
    const quoted = quoteOf(select(text, 0, text, body.length))
    expect([...quoted].length).toBe(MAX_QUOTE)
    expect(quoted.endsWith('😀')).toBe(true)
    // No unpaired UTF-16 surrogates.
    expect(/[\uD800-\uDFFF]/.test(quoted.replace(/😀/g, ''))).toBe(false)
  })

  it('cuts a selection across two tutor replies to the first reply and skips action chrome', () => {
    document.body.innerHTML = `
      <div data-testid="tutor-reply">
        <span class="sr-only">Model label</span>
        <p>First reply text</p>
        <div data-testid="message-actions"><button>Copy</button></div>
      </div>
      <div data-testid="tutor-reply">
        <p>Second reply text</p>
      </div>
    `
    const replies = document.querySelectorAll('[data-testid="tutor-reply"]')
    const firstText = replies[0].querySelector('p')!.firstChild!
    const secondText = replies[1].querySelector('p')!.firstChild!
    expect(quoteOf(select(firstText, 0, secondText, 12))).toBe('First reply text')
  })
})
