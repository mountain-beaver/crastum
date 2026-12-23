// Every tutor reason code has a learner line; outputs and draft problems read as plain text.
import { describe, expect, it } from 'vitest'
import { en } from '../i18n/en'
import { STORE_CODES } from './errors'
import {
  draftKindLine,
  meterAllTimeLine,
  meterTotalLine,
  outputText,
  outputView,
  pdfLine,
  reasonLine,
  TUTOR_REASONS,
} from './tutor-text'

describe('counted lines', () => {
  it('say one request, page or repair in the singular', () => {
    const one = { requests: 1, input_tokens: 10, output_tokens: 2, estimated_usd: 0.5 }
    expect(meterTotalLine(one)).toBe('1 request · 10 in · 2 out · $0.50')
    expect(meterTotalLine({ ...one, requests: 2 })).toBe('2 requests · 10 in · 2 out · $0.50')
    expect(meterAllTimeLine({ requests: 1, estimated_usd: 0 })).toBe('All time: 1 request · $0.00')
    expect(meterAllTimeLine({ requests: 0, estimated_usd: 0.004 })).toBe('All time: 0 requests · $0.0040')
    expect(pdfLine(1, '2 KB')).toBe('PDF · 1 page · 2 KB · text only, no images')
    expect(pdfLine(2, '2 KB')).toBe('PDF · 2 pages · 2 KB · text only, no images')
    expect(draftKindLine(1)).toBe('Lesson draft · up to 1 automatic repair under this approval')
    expect(draftKindLine(2)).toBe('Lesson draft · up to 2 automatic repairs under this approval')
    expect(draftKindLine(0)).toBe('Lesson draft · no automatic repairs')
  })
})

describe('tutor text', () => {
  it('has a short learner line for every reason code, without an em dash', () => {
    for (const code of TUTOR_REASONS) {
      const key = `tutor.reason.${code}` as keyof typeof en
      expect(en[key], code).toBeTruthy()
      expect(en[key]).not.toMatch(/—/)
      expect(en[key].length, code).toBeLessThan(120)
    }
    expect(reasonLine('brand_new_code')).toBe('Something went wrong (brand_new_code).')
  })

  it('knows the tutor store code', () => {
    expect(STORE_CODES).toContain('tutor')
    expect(en['error.store.tutor.title']).toBeTruthy()
    expect(en['error.store.tutor.body']).toBeTruthy()
  })

  it('renders the tutor and hint outputs and falls back to fields', () => {
    const base = { skill: 'x', references: [], verification: 'unverified_prose' as const }
    expect(outputView({ ...base, type: 'tutor_turn', payload: { question: '<b>Why?</b>' } })).toEqual({ kind: 'question', text: '<b>Why?</b>' })
    expect(outputText({ ...base, type: 'hint', payload: { level: 'principle', text: 'Look at h.' } })).toBe('Rule to use: Look at h.')
    expect(outputView({ ...base, type: 'feedback', payload: { evidence: 'a', next_step: 'b', first_mismatch: 2 } })).toEqual({
      kind: 'fields',
      fields: [
        { key: 'evidence', text: 'a' },
        { key: 'next_step', text: 'b' },
        { key: 'first_mismatch', text: '2' },
      ],
    })
  })
})
