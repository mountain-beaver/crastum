// Learner messages for every store code of docs/storage.md and for unreadable expressions.
import { describe, expect, it } from 'vitest'
import { STORE_CODES, describeExpression, errorLine, errorMessage, expressionMessage, notAsked } from '../data/errors'
import { PortError } from './port'

const refusal = (code: string, extra: Partial<ConstructorParameters<typeof PortError>[0]> = {}) =>
  new PortError({ code, message: 'm', retryable: false, ...extra })

describe('error messages', () => {
  it('gives every store code a title and a body of its own, with no dash or key left', () => {
    const titles = new Set<string>()
    for (const code of STORE_CODES) {
      const m = errorMessage(refusal(code))
      expect(m.code).toBe(code)
      expect(m.title, code).not.toMatch(/^error\./)
      expect(m.body, code).not.toMatch(/^error\./)
      expect(m.title.length, code).toBeGreaterThan(3)
      expect(m.body.length, code).toBeGreaterThan(10)
      expect(`${m.title} ${m.body}`, code).not.toMatch(/—/)
      titles.add(m.title)
    }
    expect(titles.size).toBe(STORE_CODES.length)
  })

  it('says what the codes the brief names mean for the learner', () => {
    expect(errorMessage(refusal('too_large')).title).toMatch(/too large/i)
    expect(errorMessage(refusal('unsupported_version')).body).toMatch(/newer/i)
    expect(errorMessage(refusal('busy')).body).toMatch(/again/i)
    expect(errorMessage(refusal('write_failed')).body).toMatch(/again|saved/i)
    expect(errorMessage(refusal('storage_full')).title).toMatch(/full/i)
  })

  it('falls back to internal for an unknown code or a thrown string, keeping retryable', () => {
    expect(errorMessage(refusal('something_new')).code).toBe('internal')
    const m = errorMessage('boom')
    expect(m.code).toBe('internal')
    expect(m.retryable).toBe(true)
    expect(errorLine(refusal('busy'))).toBe(`${errorMessage(refusal('busy')).title}. ${errorMessage(refusal('busy')).body}`)
  })

  it('says where an expression could not be read, counting characters from 1', () => {
    const e = refusal('session', { answer: { kind: 'expression', code: 'expr_syntax', at: 11 } })
    expect(expressionMessage(e)).toMatch(/character 12\.$/)
    expect(describeExpression({ kind: 'expression', code: 'expr_unknown_name', token: 'y' })).toContain('“y”')
    expect(describeExpression({ kind: 'expression', code: 'expr_new_kind' })).toBe(describeExpression({ kind: 'expression', code: 'expr_syntax' }))
    expect(expressionMessage(refusal('session'))).toBeNull()
    expect(expressionMessage(new Error('x'))).toBeNull()
  })
})

describe('a close typed answer', () => {
  const refused = (extra: object) => new PortError({ code: 'session', message: 'not asked', retryable: false, ...extra })

  it('is told apart by its reason, wherever the host puts it', () => {
    for (const why of ['other', 'case', 'spelling'] as const) {
      expect(notAsked(refused({ detail: { kind: 'not_asked', why } }))).toBe(why)
      expect(notAsked(refused({ answer: { kind: 'not_asked', why } }))).toBe(why)
    }
    expect(notAsked(refused({ detail: { kind: 'not_asked', why: 'unheard_of' } }))).toBeNull()
    expect(notAsked(refused({}))).toBeNull()
    expect(notAsked(new Error('x'))).toBeNull()
  })

  it('is not read as an unreadable expression', () => {
    expect(expressionMessage(refused({ answer: { kind: 'not_asked', why: 'case' } }))).toBeNull()
  })
})
