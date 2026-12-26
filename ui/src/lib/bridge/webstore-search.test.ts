import { describe, expect, it } from 'vitest'
import { phraseOfLine, searchMessages } from './webstore-search'
import type * as W from './wire'

const makeThread = (id: string, updated_utc: number, extra: Partial<W.ThreadSummary> = {}): W.ThreadSummary => ({
  id,
  subject: 'math',
  title: id,
  kind: 'own',
  topic: null,
  created_utc: updated_utc,
  updated_utc,
  archived: false,
  pinned: false,
  chat_mode: 'explain',
  ...extra,
})

const makeMessage = (
  thread_id: string,
  id: string,
  ordinal: number,
  kind: W.MessageKind,
  body: string,
  attachment: unknown = null,
): W.Message => ({
  id,
  thread_id,
  ordinal,
  kind,
  body,
  attachment,
  status: 'complete',
  attempt_id: null,
  created_utc: ordinal,
})

describe('web store message search', () => {
  it('matches Cyrillic case-insensitively and folds ё to е', () => {
    const threads = [makeThread('t-1', 100)]
    const messages = [makeMessage('t-1', 'm-1', 1, 'tutor', 'Чёткий расчёт ускорения на плоскости.')]

    const hits = searchMessages(threads, messages, 'ЧЕТКИЙ расчет')
    expect(hits).toHaveLength(1)
    expect(hits[0]).toMatchObject({ thread_id: 't-1', message_id: 'm-1' })
    expect(hits[0].snippet).toContain('Чёткий расчёт')
  })

  it('requires all words in the same message', () => {
    const threads = [makeThread('t-1', 100)]
    const messages = [
      makeMessage('t-1', 'm-1', 1, 'learner', 'alpha beta'),
      makeMessage('t-1', 'm-2', 2, 'tutor', 'gamma delta'),
    ]

    expect(searchMessages(threads, messages, 'alpha gamma')).toEqual([])
    expect(searchMessages(threads, messages, 'delta gamma').map((h) => h.message_id)).toEqual(['m-2'])
  })

  it('excludes archived threads and system messages', () => {
    const threads = [makeThread('t-active', 100), makeThread('t-arch', 200, { archived: true })]
    const messages = [
      makeMessage('t-active', 'm-sys', 1, 'system', 'quantum receipt'),
      makeMessage('t-arch', 'm-arch', 1, 'tutor', 'quantum explanation'),
    ]

    expect(searchMessages(threads, messages, 'quantum')).toEqual([])
  })

  it('orders by thread activity ignoring pinning, newest message first, capped at 3 per thread and 8 total', () => {
    const threads = [
      makeThread('t-old', 100, { pinned: true }),
      makeThread('t-mid', 200),
      makeThread('t-new', 300),
    ]
    const messages: W.Message[] = []
    for (const tid of ['t-old', 't-mid', 't-new']) {
      for (let k = 1; k <= 4; k++) {
        messages.push(makeMessage(tid, `${tid}-m-${k}`, k, 'tutor', `vector space example ${k}`))
      }
    }

    expect(searchMessages(threads, messages, 'vector').map((h) => h.message_id)).toEqual([
      't-new-m-4',
      't-new-m-3',
      't-new-m-2',
      't-mid-m-4',
      't-mid-m-3',
      't-mid-m-2',
      't-old-m-4',
      't-old-m-3',
    ])
  })

  it('ignores drawing source, markdown URLs, HTML, and attachments', () => {
    const threads = [makeThread('t-1', 100)]
    const messages = [
      makeMessage(
        't-1',
        'm-1',
        1,
        'tutor',
        '## Slope\n\nThe [[1:steepness]] is **clear** in [the guide](https://secret.example/hidden).\n\n```atlas-visual\n{"kind":"svg","svg":"<svg><path id=\\"secret_svg_token\\"/></svg>"}\n```',
        {
          model_label: 'SecretModel',
          code: 'secret_error_code',
          visuals: [{ at: 10, block: { kind: 'function_plot', title: 'SecretPlotTitle', expr: 'secret_expr_token' } }],
        },
      ),
      makeMessage('t-1', 'm-2', 2, 'learner', 'My question about slope', {
        composer: { kind: 'excerpt', text: 'secret_attachment_text' },
      }),
    ]

    for (const hidden of [
      'secret_svg_token',
      'secret.example',
      'secret_expr_token',
      'SecretPlotTitle',
      'secret_error_code',
      'SecretModel',
      'secret_attachment_text',
      'atlas-visual',
    ]) {
      expect(searchMessages(threads, messages, hidden), hidden).toEqual([])
    }

    const hits = searchMessages(threads, messages, 'steepness guide')
    expect(hits).toHaveLength(1)
    expect(hits[0].snippet).toContain('steepness')
    expect(hits[0].snippet).not.toContain('[[1:')
    expect(hits[0].snippet).not.toContain('**')
    expect(hits[0].snippet).not.toContain('https://')
  })

  it('searches a reply as the screen shows it, like search.rs', () => {
    const threads = [makeThread('t-1', 100)]
    for (const [body, shown] of [
      ['Put the <script> tag last. Photosynthesis', 'Put the <script> tag last. Photosynthesis'],
      ['`<script>` then `Vec<String>`', '<script> then Vec<String>'],
      ['```html\n<style>.box { color: crimson }</style>\n```', '<style>.box { color: crimson }</style>'],
      ['`__init__` and ``a*b ` c``', '__init__ and a*b ` c'],
      ['_important_ snake_case and ____ here', 'important snake_case and ____ here'],
      ['- alpha\n- beta\n\n---\n\n1. gamma', 'alpha beta gamma'],
      ['R&amp;D &lt;b&gt; AT&T', 'R&D <b> AT&T'],
      ['see [it][1]\n\n[1]: https://secret.example', 'see [it][1]'],
      ['one `open and [half](link', 'one `open and [half](link'],
      ['![alt](https://a.example/x_(y)) **end**', 'alt end'],
    ]) {
      const [hit] = searchMessages(threads, [makeMessage('t-1', 'm-1', 1, 'tutor', body)], shown.split(' ')[0])
      expect(hit?.snippet, body).toBe(shown)
    }
  })

  it('cuts snippets safely with emoji, combining marks, and Turkish İ', () => {
    const threads = [makeThread('t-1', 100)]
    const body = `${'İstanbul '.repeat(12)}👨‍👩‍👧‍👦 café\u0301 targetword ${'завершение предложения с длинным хвостом '.repeat(4)}`
    const messages = [makeMessage('t-1', 'm-1', 1, 'tutor', body)]

    const hits = searchMessages(threads, messages, 'targetword')
    expect(hits).toHaveLength(1)
    expect(hits[0].snippet).toContain('targetword')
    expect(hits[0].snippet.startsWith('…')).toBe(true)
    expect(hits[0].snippet.endsWith('…')).toBe(true)
    expect([...hits[0].snippet].length).toBeLessThanOrEqual(96)
  })

  it('returns empty for queries shorter than 2 characters and refuses overly long queries', () => {
    const threads = [makeThread('t-1', 100)]
    const messages = [makeMessage('t-1', 'm-1', 1, 'learner', 'ab cd')]

    expect(searchMessages(threads, messages, '')).toEqual([])
    expect(searchMessages(threads, messages, 'a')).toEqual([])
    expect(searchMessages(threads, messages, ' a ')).toEqual([])
    expect(searchMessages(threads, messages, 'ab')).toHaveLength(1)
    expect(() => searchMessages(threads, messages, 'a'.repeat(201))).toThrow()
  })
})

describe('phraseOfLine', () => {
  it('takes the longest piece between formulas and table cells', () => {
    for (const [line, phrase] of [
      ['- The **lift** grows', 'The lift grows'],
      ['The force $F = ma$ grows with speed', 'grows with speed'],
      ['| Wing | Its long name |', 'Its long name'],
      ['| --- | --- |', ''],
      ['$$x^2$$', ''],
      ['Run `cat x | grep yellow` now', 'Run cat x | grep yellow now'],
      ['cost \\$5 for all the wings and \\$10', 'cost $5 for all the wings and $10'],
      ['Use `\\(x\\)` here', 'Use \\(x\\) here'],
      ['Lift \\(L\\) grows with speed', 'grows with speed'],
      ['[the link $x$ is long](https://a.example)', 'the link'],
      ['```python', ''],
    ]) {
      expect(phraseOfLine(line), line).toBe(phrase)
    }
  })
})
