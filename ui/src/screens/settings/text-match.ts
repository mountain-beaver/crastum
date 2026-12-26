// Search as the learner types: every word of the query is somewhere in the text, whatever the
// case. Russian "е" also finds "ё".

const fold = (s: string, tag: string) => s.toLocaleLowerCase(tag).replaceAll('\u0451', '\u0435')

export function matches(query: string, text: string, tag = 'en-GB'): boolean {
  const hay = fold(text, tag)
  return fold(query, tag)
    .split(/\s+/)
    .every((word) => hay.includes(word))
}
