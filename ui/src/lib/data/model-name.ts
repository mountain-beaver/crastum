// The name a person reads for a model id. An id this file does not know is shown as it is.

/** Names a CLI accepts in place of a full id: always the newest model of the family. */
export const CLAUDE_ALIASES = ['opus', 'sonnet', 'haiku'] as const
/** Not in every plan: offered only when the program lists it. */
const ALIASES: readonly string[] = [...CLAUDE_ALIASES, 'fable']

export function isAlias(id: string): boolean {
  return ALIASES.includes(id)
}

const cap = (word: string) => word.charAt(0).toUpperCase() + word.slice(1)
const words = (tail: string | undefined) => (tail ? ' ' + tail.split('-').map(cap).join(' ') : '')

// A version part has at most two digits, so a release date is never read as one.
const CLAUDE = /^claude-(opus|sonnet|haiku|fable)-(\d{1,2})(?:[-.](\d{1,2}))?(?:-\d{8})?(?:-latest)?$/
const CLAUDE_OLD = /^claude-(\d)(?:[-.](\d))?-(opus|sonnet|haiku)(?:-\d{8})?(?:-latest)?$/
const GPT = /^gpt-(\d+(?:\.\d+)?o?)((?:-[a-z]+)*)(?:-\d{4}-\d{2}-\d{2})?$/
const GEMINI = /^gemini-(\d+(?:\.\d+)?)((?:-[a-z]+)*)$/

function known(id: string): string | null {
  if (isAlias(id)) return cap(id)
  let m = CLAUDE.exec(id)
  if (m) return `${cap(m[1])} ${m[2]}${m[3] ? '.' + m[3] : ''}`
  m = CLAUDE_OLD.exec(id)
  if (m) return `${cap(m[3])} ${m[1]}${m[2] ? '.' + m[2] : ''}`
  m = GPT.exec(id)
  if (m) return `GPT-${m[1]}${words(m[2].slice(1))}`
  m = GEMINI.exec(id)
  if (m) return `Gemini ${m[1]}${words(m[2].slice(1))}`
  return null
}

// The models of OpenCode, whose IDs carry no name for people: "opencode-go/deepseek-v4.1-flash".
const OPENCODE = /^opencode(?:-go)?\//
const BRANDS: Record<string, string> = {
  deepseek: 'DeepSeek', glm: 'GLM', kimi: 'Kimi', qwen: 'Qwen', minimax: 'MiniMax', mimo: 'MiMo', grok: 'Grok', longcat: 'LongCat', step: 'Step', hy: 'Hy',
}

function opencodeName(id: string): string | null {
  if (!OPENCODE.test(id)) return null
  const m = /^([a-z]+?)-?([kmv]?\d+(?:\.\d+)*)((?:-[a-z]+)*)$/.exec(id.replace(OPENCODE, ''))
  return m && BRANDS[m[1]] ? `${BRANDS[m[1]]} ${m[2].toUpperCase()}${words(m[3].slice(1))}` : null
}

/** "claude-opus-5-6" reads "Opus 5.6"; a vendor prefix ("anthropic/…") is left out of a known id. */
export function modelName(id: string): string {
  return known(id) ?? known(id.slice(id.indexOf('/') + 1)) ?? opencodeName(id) ?? id
}

/**
 * The model to name for a provider: the one its profile holds, else the one its last reply
 * named. An alias gives way to a reply of its own family, which carries the version.
 */
export function shownModel(model: string, reported: string | null | undefined): string {
  if (!model) return modelName(reported ?? '')
  const full = reported ? modelName(reported) : ''
  return isAlias(model) && full.startsWith(cap(model) + ' ') ? full : modelName(model)
}

/** A program before its first reply has named a model: "Claude Code CLI" reads "Claude". */
export function programName(label: string): string {
  return label.replace(/(?: Code)? CLI$/, '')
}
