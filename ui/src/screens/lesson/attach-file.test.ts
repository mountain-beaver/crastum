// Composer file excerpts: refused binary or empty files, CRLF, the code-point clip and the label.
import { describe, expect, it } from 'vitest'
import { excerptOf, labelOf, readExcerpt, FILE_READ_MAX } from './attach-file'
import { MAX_ATTACHMENT } from './chat.svelte'

describe('attach-file', () => {
  it('makes an excerpt with the file name as label', () => {
    expect(excerptOf('notes.txt', 'Hello\r\nworld')).toEqual({
      attachment: { kind: 'excerpt', text: 'Hello\nworld', label: 'notes.txt' },
      cut: false,
    })
  })

  it('strips folders from the label and caps it at 80 characters', () => {
    expect(labelOf('C:\\Users\\me\\docs/lesson.md')).toBe('lesson.md')
    expect([...labelOf('/a/b/' + 'x'.repeat(100))].length).toBe(80)
    expect(labelOf('dir/файл.txt')).toBe('файл.txt')
  })

  it('refuses empty text and binary content', () => {
    expect(excerptOf('a.txt', '   \n\t')).toEqual({ attachment: null, cut: false })
    expect(excerptOf('a.bin', 'abc\u0000def')).toEqual({ attachment: null, cut: false })
    // More than 5 % replacement characters means a failed decode.
    expect(excerptOf('a.bin', 'abc\uFFFD\uFFFDdef').attachment).toBeNull()
    // Exactly 5 % is still text.
    expect(excerptOf('a.txt', 'abcdefghijklmnopqrs\uFFFD').attachment?.text).toContain('abcdef')
  })

  it('clips by code points, never splitting a surrogate pair', () => {
    const long = '😀'.repeat(MAX_ATTACHMENT + 2)
    const r = excerptOf('emoji.txt', long)
    expect(r.cut).toBe(true)
    expect([...(r.attachment?.text ?? '')].length).toBe(MAX_ATTACHMENT)
    expect(r.attachment?.text).toBe('😀'.repeat(MAX_ATTACHMENT))
  })

  it('reads a file through File.slice and TextDecoder', async () => {
    const file = new File(['column,value\n1,2\n'], 'table.csv')
    expect(await readExcerpt(file)).toEqual({
      attachment: { kind: 'excerpt', text: 'column,value\n1,2\n', label: 'table.csv' },
      cut: false,
    })
  })

  it('reads at most the first MiB and clips long readable text', async () => {
    const big = new File(['a'.repeat(FILE_READ_MAX + 100)], 'big.txt')
    const r = await readExcerpt(big)
    expect(r.cut).toBe(true)
    expect(r.attachment?.text.length).toBe(MAX_ATTACHMENT)
    const binary = new File(['ok\u0000no'], 'binary.dat')
    expect((await readExcerpt(binary)).attachment).toBeNull()
  })
})
