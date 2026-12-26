// Presets: the services offered and which fields a saved provider's form has.
import { describe, expect, it } from 'vitest'
import { kindFor, PRESETS, shapeOf } from './presets'

describe('presets', () => {
  it('lists the services in order with their addresses and models', () => {
    expect(PRESETS.map((p) => [p.id, p.endpoint, p.model])).toEqual([
      ['gemini', 'https://generativelanguage.googleapis.com/v1beta/openai', 'gemini-3.6-flash'],
      ['anthropic', 'https://api.anthropic.com', 'claude-sonnet-5-6'],
      ['openai', 'https://api.openai.com/v1', 'gpt-6-luna'],
      ['openrouter', 'https://openrouter.ai/api/v1', ''],
      ['ollama', 'http://127.0.0.1:11434', ''],
      ['compatible', '', ''],
      ['cli', '', ''],
    ])
  })

  it('uses the kind spelling of the host', () => {
    const kinds = [{ kind: 'open_ai_compatible' as const, offered: true, needs_key: true, default_endpoint: '' }]
    expect(kindFor('openai_compatible', kinds)).toBe('open_ai_compatible')
    expect(kindFor('anthropic', kinds)).toBe('anthropic')
  })

  it('hides the address of a known service and shows any other', () => {
    expect(shapeOf('open_ai_compatible', 'https://openrouter.ai/api/v1')).toMatchObject({ endpoint: false, modelRequired: true })
    expect(shapeOf('anthropic', 'https://api.anthropic.com').endpoint).toBe(false)
    expect(shapeOf('anthropic', 'https://proxy.example.org')).toMatchObject({ endpoint: true, key: 'required' })
    expect(shapeOf('open_ai_compatible', 'http://127.0.0.1:8080/v1')).toMatchObject({ endpoint: true, key: 'optional' })
    expect(shapeOf('ollama', 'http://127.0.0.1:11434')).toMatchObject({ endpoint: false, key: 'none' })
    expect(shapeOf('ollama', 'http://127.0.0.1:9999')).toMatchObject({ endpoint: true, key: 'none' })
    expect(shapeOf('codex_cli', '/usr/bin/codex')).toMatchObject({ endpoint: false, program: false, key: 'none' })
    expect(shapeOf('custom_cli', '/usr/bin/x')).toMatchObject({ program: true, key: 'none' })
  })
})
