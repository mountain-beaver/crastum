import { render } from 'svelte/server'
import { describe, expect, it } from 'vitest'
import { codeTask } from '../../lib/data/task-code'
import CodeWindow from './CodeWindow.svelte'

const html = (prompt: string) => render(CodeWindow, { props: { task: codeTask(prompt)! } }).body.replace(/<!--.*?-->/g, '')

describe('CodeWindow', () => {
  it('shows the file, one row per line and the traceback', () => {
    const out = html('Ошибка в a.py:\n1 def f(x):\n2     return x\nTraceback (most recent call last):\n  File "/t/a.py", line 2, in f\nKeyError: 1')
    expect(out).toContain('>a.py<')
    expect(out.match(/<li/g)).toHaveLength(2)
    expect(out).toContain('KeyError: 1')
    expect(out).toContain('data-testid="code-copy"')
  })

  it('writes markup in a program as text, never as HTML', () => {
    const out = html('1 x = "<img src=x onerror=alert(1)>"\n2 print(x)  # <script>')
    expect(out).not.toMatch(/<img|<script/)
    expect(out).toContain('&lt;img')
  })

  it('offers no copy button without a program', () => {
    expect(html('Traceback (most recent call last):\n  File "a.py", line 1\nValueError: x')).not.toContain('code-copy')
  })
})
