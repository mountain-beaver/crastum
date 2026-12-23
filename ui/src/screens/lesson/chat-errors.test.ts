// Chat error plans: every reason code gets a tone and one to three helpful actions.
import { describe, expect, it } from 'vitest'
import { TUTOR_REASONS, reasonLine } from '../../lib/data/tutor-text'
import { errorPlan, type ErrorAction } from './chat-errors'

const OPTS = [
  { canSwitch: false, canOffline: false, command: null },
  { canSwitch: true, canOffline: false, command: null },
  { canSwitch: false, canOffline: true, command: 'claude' },
  { canSwitch: true, canOffline: true, command: 'claude' },
]

describe('errorPlan', () => {
  it('gives every known reason code a valid plan', () => {
    for (const code of TUTOR_REASONS) {
      for (const opts of OPTS) {
        const plan = errorPlan(code, opts)
        expect(plan.actions.length, `${code}: at least one action`).toBeGreaterThanOrEqual(1)
        expect(plan.actions.length, `${code}: at most three actions`).toBeLessThanOrEqual(3)
        expect(new Set(plan.actions).size, `${code}: no duplicate actions`).toBe(plan.actions.length)
        if (!opts.canSwitch) expect(plan.actions, `${code}: switch needs canSwitch`).not.toContain('switch')
        if (!opts.canOffline) expect(plan.actions, `${code}: offline needs canOffline`).not.toContain('offline')
      }
    }
  })

  it('treats cancelled, closed and unanswered as quiet stops with retry only', () => {
    for (const code of ['cancelled', 'closed', 'unanswered']) {
      expect(errorPlan(code, { canSwitch: true, canOffline: true, command: 'claude' })).toEqual({
        tone: 'quiet',
        actions: ['retry'],
        command: false,
      })
    }
  })

  it('offers switch first for rate limits when another provider exists', () => {
    for (const code of ['http_rate_limited', 'cli_rate_limited']) {
      expect(errorPlan(code, { canSwitch: true }).actions).toEqual(['switch', 'retry'])
      expect(errorPlan(code, { canSwitch: false }).actions).toEqual(['retry'])
    }
  })

  it('sends key and settings problems to Models first, then switch, then retry', () => {
    const codes = [
      'http_unauthorized',
      'missing_key',
      'http_not_found',
      'destination_bad_url',
      'destination_insecure_remote',
      'destination_not_loopback',
      'destination_relative_binary',
      'destination_bad_model',
      'destination_shell',
      'destination_bad_args',
      'cli_not_installed',
      'cli_bad_args',
      'not_installed',
    ]
    for (const code of codes) {
      const plan = errorPlan(code, { canSwitch: true })
      expect(plan.tone, code).toBe('danger')
      expect(plan.actions, code).toEqual(['models', 'switch', 'retry'])
      expect(errorPlan(code, { canSwitch: false }).actions, code).toEqual(['models', 'retry'])
    }
  })

  it('shows the sign-in command only for CLI sign-in problems', () => {
    for (const code of ['cli_not_authenticated', 'not_signed_in']) {
      const withCommand = errorPlan(code, { command: 'claude', canOffline: true })
      expect(withCommand.command).toBe(true)
      expect(withCommand.actions[0]).toBe('retry')
      expect(withCommand.actions).toContain('models')
      expect(errorPlan(code, { command: null }).command).toBe(false)
      expect(errorPlan(code, { command: '  ' }).command).toBe(false)
    }
    expect(errorPlan('http_unauthorized', { command: 'claude' }).command).toBe(false)
    expect(errorPlan('cli_failed', { command: 'claude' }).command).toBe(false)
  })

  it('keeps needs_model, skill_off and the blocked codes free of useless retry', () => {
    expect(errorPlan('needs_model', { canOffline: true }).actions).toEqual(['models', 'offline'])
    expect(errorPlan('skill_off').actions).toEqual(['skills'])
    expect(errorPlan('blocked_mode_tutor', { canOffline: true }).actions).toEqual(['guided', 'finish'])
    expect(errorPlan('blocked_mode_hints', { canOffline: true }).actions).toEqual(['guided'])
    expect(errorPlan('blocked_assessment', { canOffline: true }).actions).toEqual(['review'])
    for (const plan of [
      errorPlan('needs_model'),
      errorPlan('skill_off'),
      errorPlan('blocked_mode_tutor'),
      errorPlan('blocked_mode_hints'),
      errorPlan('blocked_assessment'),
    ]) {
      expect(plan.actions).not.toContain('retry')
      expect(plan.actions).not.toContain('offline')
    }
  })

  it('handles refused, consent and generic failures', () => {
    expect(errorPlan('refused', { canSwitch: true }).actions).toEqual(['retry', 'switch'])
    expect(errorPlan('refused').actions).toEqual(['retry'])
    for (const code of TUTOR_REASONS.filter((c) => c.startsWith('consent_'))) {
      expect(errorPlan(code, { canSwitch: true, canOffline: true }).actions, code).toEqual(['retry', 'offline'])
    }
    for (const code of [
      'network_unreachable',
      'network',
      'timed_out_first_output',
      'timed_out_total',
      'cli_timeout',
      'http_server_error',
      'malformed',
      'provider_error',
      'cli_failed',
    ]) {
      expect(errorPlan(code, { canSwitch: true }).actions, code).toEqual(['retry', 'switch'])
      expect(errorPlan(code).actions, code).toEqual(['retry'])
    }
  })

  it('adds offline last only when there is room and the code is not quiet or blocked', () => {
    const full = errorPlan('http_unauthorized', { canSwitch: true, canOffline: true })
    expect(full.actions).toEqual(['models', 'switch', 'retry'])
    expect(full.actions).not.toContain('offline')
    expect(errorPlan('http_unauthorized', { canOffline: true }).actions).toEqual(['models', 'retry', 'offline'])
    expect(errorPlan('cli_failed', { canSwitch: true, canOffline: true }).actions).toEqual(['retry', 'switch', 'offline'])
    expect(errorPlan('cli_failed', { canOffline: true }).actions).toEqual(['retry', 'offline'])
    expect(errorPlan('consent_wrong_kind', { canOffline: true }).actions).toEqual(['retry', 'offline'])
    expect(errorPlan('https_new_code', { canOffline: true }).actions).toEqual(['retry', 'offline'])
  })

  it('explains unknown codes through reasonLine without crashing', () => {
    const plan = errorPlan('some_future_code', { canSwitch: true })
    const actions: ErrorAction[] = plan.actions
    expect(actions).toEqual(['retry', 'switch'])
    expect(plan.tone).toBe('danger')
    expect(reasonLine('some_future_code')).toContain('some_future_code')
  })
})
