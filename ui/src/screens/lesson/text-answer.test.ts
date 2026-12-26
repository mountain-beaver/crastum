// The markup of a typed answer: where the field stands, what describes it, when the German
// letters are there. Rendered to a string; the logic behind the keys is in typed.test.ts.
import { readFileSync, readdirSync } from 'node:fs'
import { render } from 'svelte/server'
import type { ComponentProps } from 'svelte'
import { describe, expect, it } from 'vitest'
import { emptyDraft } from '../../lib/data/answer'
import TextAnswer from './TextAnswer.svelte'

const spec = { kind: 'text', say: 'the article', lang: 'de' } as const

const html = (over: Partial<ComponentProps<typeof TextAnswer>> = {}) =>
  render(TextAnswer, { props: { spec, draft: emptyDraft(spec), labelledby: 'q', prompt: 'Ich helfe ___ Kollegin.', ...over } }).body.replace(/<!--.*?-->/g, '')

describe('TextAnswer', () => {
  it('stands in the gap of the sentence, described by the sentence and by what to write', () => {
    const out = html()
    expect(out).toMatch(/<p [^>]*tabindex="-1"[^>]*>Ich helfe <input [^>]*\/> Kollegin\.<\/p>/)
    expect(out).toContain('Ich helfe (blank) Kollegin.')
    expect(out).toContain('the article')
    for (const attr of ['lang="de"', 'autocapitalize="none"', 'autocorrect="off"', 'spellcheck="false"', 'aria-label="Answer for the blank"'])
      expect(out).toContain(attr)
    const described = /aria-describedby="([^"]+)"/.exec(out)![1].split(' ')
    expect(described).toHaveLength(2)
    for (const id of described) expect(out).toContain(`id="${id}"`)
  })

  it('keeps the text before and after a gap at either end', () => {
    expect(html({ prompt: '___ Sie mir helfen?' })).toMatch(/><input [^>]*\/> Sie mir helfen\?<\/p>/)
    expect(html({ prompt: 'It prints ___' })).toMatch(/>It prints <input [^>]*\/><\/p>/)
  })

  it('is an ordinary field without a gap, and offers no letters outside German', () => {
    const out = html({ prompt: 'Which article?', spec: { ...spec, lang: null } })
    expect(out).not.toContain('<p tabindex')
    expect(out).toContain('aria-labelledby="q"')
    expect(out).not.toContain('letter-key')
  })

  it('offers the letters for German until the task is finished', () => {
    expect(html().match(/data-testid="letter-key"/g)).toHaveLength(4)
    const settled = html({ settled: true })
    expect(settled).not.toContain('letter-key')
    expect(settled).toContain('readonly')
  })

  it('keeps a polite note region, filled only for a close answer, which is not an error', () => {
    expect(html()).toMatch(/role="status" aria-live="polite" data-testid="near-note"[^>]*><\/p>/)
    const near = html({ near: 'other' })
    expect(near).toContain('another one is asked for here. Write: the article')
    expect(near).toContain('aria-invalid="false"')
  })
})

describe('the name of the answer field', () => {
  it('comes from the question, or from a label the screen really has', () => {
    const screens = new URL('../', import.meta.url)
    const users = readdirSync(screens, { recursive: true, encoding: 'utf8' })
      .filter((f) => f.endsWith('.svelte') && !f.endsWith('AnswerInput.svelte'))
      .map((f) => readFileSync(new URL(f, screens), 'utf8'))
      .filter((source) => source.includes('<AnswerInput'))
    expect(users.length).toBeGreaterThanOrEqual(5)
    for (const source of users)
      // `fieldId` switches `labelledby` off for the field, so a `<label for>` has to stand in.
      for (const [, id] of source.matchAll(/\sfieldId="([^"]+)"/g)) expect(source).toContain(`for="${id}"`)
  })

  it('is the question for a field without a gap', () => {
    expect(html({ prompt: 'Which article?' })).toContain('aria-labelledby="q"')
  })
})
