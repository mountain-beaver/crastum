import { describe, expect, it } from 'vitest'
import { modelName, shownModel, programName } from './model-name'

describe('modelName', () => {
  it.each([
    ['claude-opus-5-6', 'Opus 5.6'],
    ['claude-haiku-5-5-20260901', 'Haiku 5.5'],
    ['claude-sonnet-5', 'Sonnet 5'],
    ['claude-sonnet-4-20250514', 'Sonnet 4'],
    ['claude-3-5-sonnet-20241022', 'Sonnet 3.5'],
    ['claude-fable-5-1', 'Fable 5.1'],
    ['opus', 'Opus'],
    ['sonnet', 'Sonnet'],
    ['haiku', 'Haiku'],
    ['gpt-6.3-astra', 'GPT-6.3 Astra'],
    ['gpt-4o-mini', 'GPT-4o Mini'],
    ['gpt-5-2025-08-07', 'GPT-5'],
    ['gemini-3.1-pro', 'Gemini 3.1 Pro'],
    ['gemini-2.5-flash-lite', 'Gemini 2.5 Flash Lite'],
    ['anthropic/claude-sonnet-4.5', 'Sonnet 4.5'],
    ['opencode-go/deepseek-v4.1-flash', 'DeepSeek V4.1 Flash'],
    ['opencode-go/glm-5.4', 'GLM 5.4'],
    ['opencode-go/kimi-k3.1-pro', 'Kimi K3.1 Pro'],
    ['opencode-go/qwen3.7-plus', 'Qwen 3.7 Plus'],
    ['opencode-go/gpt-6-luna', 'GPT-6 Luna'],
    ['opencode-go/unknown-model', 'opencode-go/unknown-model'],
    ['openrouter/glm-5.4', 'openrouter/glm-5.4'],
    ['openai/gpt-5.1-codex', 'GPT-5.1 Codex'],
    ['google/gemini-2.5-pro', 'Gemini 2.5 Pro'],
  ])('%s reads %s', (id, name) => expect(modelName(id)).toBe(name))

  it.each(['llama3.1:8b', 'meta-llama/llama-3.3-70b', 'claude-opus-5-6[1m]', 'gpt-oss:20b', 'qwen3', ''])(
    'shows the unknown id "%s" as it is',
    (id) => expect(modelName(id)).toBe(id),
  )
})

describe('shownModel', () => {
  it('takes the profile, else what the last reply named, else nothing', () => {
    expect(shownModel('claude-opus-5-6', 'claude-sonnet-5-6')).toBe('Opus 5.6')
    expect(shownModel('', 'claude-sonnet-5-6')).toBe('Sonnet 5.6')
    expect(shownModel('', null)).toBe('')
    expect(shownModel('', undefined)).toBe('')
  })
  it('lets a reply of the same family give an alias its version', () => {
    expect(shownModel('opus', 'claude-opus-5-6')).toBe('Opus 5.6')
    expect(shownModel('opus', 'claude-sonnet-5-6')).toBe('Opus')
  })
})

describe('programName', () => {
  it('leaves out what only says that it is a program', () => {
    expect(['Claude Code CLI', 'Codex CLI', 'Gemini CLI', 'My CLI tool', 'Work account'].map(programName)).toEqual([
      'Claude', 'Codex', 'Gemini', 'My CLI tool', 'Work account',
    ])
  })
})
