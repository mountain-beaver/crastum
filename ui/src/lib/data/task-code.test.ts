import { describe, expect, it } from 'vitest'
import { codeTask, splitTask, tokenizePython } from './task-code'

// Prompts as they were saved (a Python lesson, night of 2026-12-24).
const MARKS = `Программа marks.py должна удалить из списка оценки ниже 50, проходя его с конца. Слева номера строк:

1  def drop_low(values, limit):
2      for i in range(len(values), 0, -1):
3          if values[i] < limit:
4              del values[i]
5      return values
6
7  marks = [72, 35, 38]
8  print(drop_low(marks, 50))

Она падает с таким трейсбеком:

Traceback (most recent call last):
  File "/home/user/marks.py", line 8, in module
    print(drop_low(marks, 50))
  File "/home/user/marks.py", line 3, in drop_low
    if values[i] < limit:
IndexError: list index out of range

В какой строке кода заданы неверные границы индексов? Напиши её номер.`

describe('a task with a program', () => {
  it('splits into the words, the code without its numbers, the traceback and the question', () => {
    const task = codeTask(MARKS)!
    expect(task.file).toBe('marks.py')
    expect(task.blocks.map((b) => b.type)).toEqual(['code', 'trace'])
    const [code, trace] = task.blocks
    expect(code.lines).toHaveLength(8)
    expect(code.lines.slice(0, 3)).toEqual(['def drop_low(values, limit):', '    for i in range(len(values), 0, -1):', '        if values[i] < limit:'])
    expect(code.lines[5]).toBe('')
    expect(trace.lines.at(-1)).toBe('IndexError: list index out of range')
    expect(task.lead).toContain('Программа marks.py')
    expect(task.lead).toContain('Она падает')
    expect(task.question).toBe('В какой строке кода заданы неверные границы индексов? Напиши её номер.')
  })

  it('keeps one piece of text as the question and reads two-digit numbering', () => {
    const src = `Что напечатает программа?\n\n${Array.from({ length: 10 }, (_, i) => `${i + 1} x${i} = ${i}`).join('\n')}\n11 print(x9)`
    const task = codeTask(src)!
    expect(task.question).toBe('Что напечатает программа?')
    expect(task.lead).toBe('')
    expect(task.blocks[0].lines[9]).toBe('x9 = 9')
  })

  it('takes a fenced block as code', () => {
    expect(codeTask('Что здесь?\n```python\ny = 1\n```')!.blocks).toEqual([{ type: 'code', lines: ['y = 1'] }])
    expect(codeTask('a ``` b\nc')).toBeNull()
    expect(codeTask('What prints?\n```python\n1 x = [1]\n2 print(x)\n```')!.blocks[0].lines).toEqual(['x = [1]', 'print(x)'])
  })

  it.each([
    'Вставь определённый артикль (der Tisch, мужской род): Ich lege das Buch auf ___ Tisch.',
    'Впиши вспомогательный глагол в Perfekt: Ich ___ gestern nach Berlin gefahren.',
    'Ordne zu:\n1 der Tisch\n2 die Wand\n3 das Bett',
    '1 Ich gehe (heute) ins Kino.\n2 Wir fahren morgen.',
    '1 x = 5\n2 y = x + 1\n3 z = y * 2',
    'Реши уравнение по шагам:\n1) 2x + 3 = 7\n2) x = 2',
    '1 f(x) = x^2\n2 f(3) = 9',
    '1 5\n2 7\n3 9',
    '1 z.B. mit dem Bus\n2 d.h. (zu Fuß)',
    'Что напечатает print([1, 2][1])?',
  ])('stays text: %s', (prompt) => {
    expect(codeTask(prompt)).toBeNull()
    expect(splitTask(prompt)).toEqual([{ type: 'text', text: prompt }])
  })

  it('leaves two programs in the text that tells them apart', () => {
    expect(codeTask('Program A:\n```\nx = 1\n```\nProgram B:\n```\nx = 2\n```\nWhich one prints 2?')).toBeNull()
  })

  it('colours Python without changing it', () => {
    const src = codeTask(MARKS)!.blocks[0].lines.join('\n')
    const rows = tokenizePython(src)
    expect(rows.map((r) => r.map((x) => x[1]).join('')).join('\n')).toBe(src)
    expect(rows[0].slice(0, 3)).toEqual([['kw', 'def'], ['', ' '], ['def', 'drop_low']])
    expect(tokenizePython('a = """x\n# y"""')[1]).toEqual([['lit', '# y"""']])
  })
})
