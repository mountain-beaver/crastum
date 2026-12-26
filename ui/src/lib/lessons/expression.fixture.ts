// Values of a pack expression for the lesson checks: numbers, one variable, + - * / ^, brackets and
// implicit multiplication. A small parser of its own, so the check does not lean on the core.
export function evaluate(text: string, name: string, value: number): number {
  const tokens = text.match(/\d+(?:\.\d+)?|[a-z]+|[-+*/^()]/g) ?? []
  let i = 0
  const sum = (): number => {
    let v = product()
    while (tokens[i] === '+' || tokens[i] === '-') v = tokens[i++] === '+' ? v + product() : v - product()
    return v
  }
  const product = (): number => {
    let v = signed()
    for (;;) {
      if (tokens[i] === '*') i++, (v *= signed())
      else if (tokens[i] === '/') i++, (v /= signed())
      else if (tokens[i] !== undefined && /[\da-z(]/.test(tokens[i])) v *= power()
      else return v
    }
  }
  const signed = (): number => (tokens[i] === '-' ? (i++, -signed()) : power())
  const power = (): number => {
    const base = atom()
    return tokens[i] === '^' ? (i++, base ** signed()) : base
  }
  const atom = (): number => {
    const token = tokens[i++]
    if (token === '(') {
      const v = sum()
      if (tokens[i++] !== ')') throw new Error(`${text}: a bracket is open`)
      return v
    }
    if (token === name) return value
    if (/^\d/.test(token ?? '')) return Number(token)
    throw new Error(`${text}: cannot read "${token}"`)
  }
  const v = sum()
  if (i !== tokens.length) throw new Error(`${text}: "${tokens[i]}" is left over`)
  return v
}
