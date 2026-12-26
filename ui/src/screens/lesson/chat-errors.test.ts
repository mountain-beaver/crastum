// Chat error plans: every reason code gets a tone and one to three helpful actions.
import { render } from 'svelte/server'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { ChatEvent, ChatReply, ChatRequest } from '../../lib/bridge/chat'
import type { ProgramSubscription, TutorPort } from '../../lib/bridge/tutor'
import { Subscriptions } from '../../lib/data/subscriptions.svelte'
import { TUTOR_REASONS, reasonLine } from '../../lib/data/tutor-text'
import { LANGUAGES, locale, t } from '../../lib/i18n'
import { ChatFlow } from './chat.svelte'
import ChatError from './ChatError.svelte'
import { afterReset, errorPlan, rateLimitLine, rateLimitProvider, type ErrorAction } from './chat-errors'
import { refreshRateLimit } from './lesson-talk.svelte'
import { LessonThread } from './state.svelte'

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
        if (!opts.canSwitch && code !== 'cli_model_unavailable' && code !== 'http_not_found') {
          expect(plan.actions, `${code}: switch needs canSwitch`).not.toContain('switch')
        }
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

  it('always offers switch for cli_model_unavailable and http_not_found', () => {
    for (const canSwitch of [false, true]) {
      const unavailable = errorPlan('cli_model_unavailable', { canSwitch })
      expect(unavailable).toEqual({ tone: 'danger', actions: ['switch', 'models'], command: false })
      expect(unavailable.actions).not.toContain('retry')
      expect(errorPlan('cli_model_unavailable', { canSwitch, canOffline: true }).actions).toEqual(['switch', 'models', 'offline'])

      const notFound = errorPlan('http_not_found', { canSwitch, canOffline: true })
      expect(notFound).toEqual({ tone: 'danger', actions: ['models', 'switch', 'retry'], command: false })
    }
    expect(reasonLine('cli_model_unavailable')).toBe('This model no longer answers. Choose another one.')
    expect(reasonLine('http_not_found')).toBe('The endpoint or model was not found. Check the provider settings.')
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

  it('handles refused and generic failures', () => {
    expect(errorPlan('refused', { canSwitch: true }).actions).toEqual(['retry', 'switch'])
    expect(errorPlan('refused').actions).toEqual(['retry'])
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

describe('ChatError proxy notice', () => {
  const noop = () => undefined
  const base = {
    code: 'network_unreachable',
    onretry: noop,
    onswitch: noop,
    onmodels: noop,
    onskills: noop,
    onguided: noop,
    onfinish: noop,
    onoffline: noop,
  }

  it('shows the proxy sentence below the error text when proxyIgnored is true', () => {
    const html = render(ChatError, { props: { ...base, proxyIgnored: true } }).body
    const reason = reasonLine('network_unreachable')
    const proxy = 'A proxy is set on this computer. Crastum does not use it.'
    expect(html).toContain(reason)
    expect(html).toContain(proxy)
    expect(html.indexOf(reason)).toBeLessThan(html.indexOf(proxy))
    expect(html).toContain('data-testid="chat-error-proxy"')
  })

  it('omits the proxy sentence when proxyIgnored is false or absent', () => {
    for (const extra of [{}, { proxyIgnored: false }]) {
      const html = render(ChatError, { props: { ...base, ...extra } }).body
      expect(html).not.toContain('chat-error-proxy')
      expect(html).not.toContain('Crastum does not use it')
    }
  })
})

describe('cli_rate_limited reset time', () => {
  const noop = () => undefined
  const base = {
    code: 'cli_rate_limited',
    onretry: noop,
    onswitch: noop,
    onmodels: noop,
    onskills: noop,
    onguided: noop,
    onfinish: noop,
    onoffline: noop,
  }

  afterEach(() => {
    locale.set('en')
    vi.useRealTimers()
  })

  it('formats program name and reset time with a fake clock, and exists in all five languages', () => {
    vi.useFakeTimers()
    const now = Date.UTC(2026, 11, 25, 12, 0)
    vi.setSystemTime(now)
    const inTwoHours = now + 2 * 3600_000
    const inTwoDays = now + 48 * 3600_000

    expect(rateLimitLine('cli_rate_limited', 'claude_cli', inTwoHours, now)).toMatch(/^Claude's limit is reached, back at \d/)
    expect(rateLimitLine('cli_rate_limited', 'codex_cli', inTwoHours, now)).toMatch(/^Codex's limit is reached, back at \d/)
    expect(rateLimitLine('cli_rate_limited', 'opencode_cli', inTwoDays, now)).toMatch(/^OpenCode's limit is reached, back on .*Dec/)
    // Non-CLI code, missing reset, or past reset keeps the default text.
    expect(rateLimitLine('http_rate_limited', 'claude_cli', inTwoHours, now)).toBeNull()
    expect(rateLimitLine('cli_rate_limited', 'claude_cli', null, now)).toBeNull()
    expect(rateLimitLine('cli_rate_limited', 'claude_cli', now, now)).toBeNull()
    expect(rateLimitLine('cli_rate_limited', 'claude_cli', now - 1000, now)).toBeNull()

    for (const { code } of LANGUAGES) {
      locale.set(code)
      const line = rateLimitLine('cli_rate_limited', 'claude_cli', inTwoHours, now)
      expect(line, code).toBeTruthy()
      expect(line, code).toContain('Claude')
      expect(line, code).not.toContain('—')
      const unavailable = t('tutor.reason.cli_model_unavailable')
      expect(unavailable, code).toBeTruthy()
      expect(unavailable, code).not.toContain('—')
    }

    locale.set('ru')
    expect(rateLimitLine('cli_rate_limited', 'claude_cli', inTwoHours, now)).toMatch(/^Лимит Claude исчерпан, вернётся в \d/)
  })

  it('picks the failed subscription CLI and drops the time after switching without a recorded provider', () => {
    const claude = { kind: 'claude_cli' as const, label: 'Claude Code CLI', has_key: false }
    const claudeKey = { kind: 'claude_cli' as const, label: 'Claude API', has_key: true }
    const codex = { kind: 'codex_cli' as const, label: 'Codex CLI', has_key: false }
    const http = { kind: 'anthropic' as const, label: 'Anthropic', has_key: true }
    const summary = { provider: 'claude_cli' as const, provider_label: 'Claude Code CLI' } as never

    // The provider that was asked, not the one chosen since.
    expect(rateLimitProvider({ summary }, [claude, codex])).toBe('claude_cli')
    // Provider with its own key never shows subscription reset time.
    expect(rateLimitProvider({ summary: { provider: 'claude_cli', provider_label: 'Claude API' } as never }, [claude, claudeKey])).toBeNull()
    expect(rateLimitProvider({ summary: null, provider: 'claude_cli', providerHasKey: true }, [claudeKey])).toBeNull()
    // Non-CLI provider never shows subscription reset time.
    expect(rateLimitProvider({ summary: { provider: 'anthropic', provider_label: 'Anthropic' } as never }, [http])).toBeNull()
    // A stored turn whose label was changed since: with a key among its kind nothing is claimed.
    expect(rateLimitProvider({ summary: { provider: 'claude_cli', provider_label: 'Old name' } as never }, [claude, claudeKey])).toBeNull()
    // A turn that does not say who was asked gets no time.
    expect(rateLimitProvider({ summary: null }, [claude, codex])).toBeNull()
  })

  it('reads subscriptions once on a live cli_rate_limited and skips providers with a key or http_rate_limited', async () => {
    let reads = 0
    const sub: ProgramSubscription = { kind: 'claude_cli', plan: 'max', models: [], limits: [{ minutes: 300, used: 100, resets_utc: 9999 }] }
    const subs = new Subscriptions({
      now: () => 0,
      port: () => ({
        subscriptions: async () => {
          reads += 1
          return [sub]
        },
      }),
    })
    // Seed a fresh read within the 60 s window; a live cli_rate_limited must bypass it.
    await subs.refresh()
    expect(reads).toBe(1)

    const runFailure = async (code: string, provider: { kind: 'claude_cli' | 'anthropic'; has_key: boolean }) => {
      const port = {
        chatSend: async (_r: ChatRequest, _e: (e: ChatEvent) => void): Promise<ChatReply> => ({ route: 'unavailable', code }),
        chatCancel: async () => undefined,
        chatReady: async () => undefined,
      } as unknown as TutorPort
      const flow = new ChatFlow({
        port: () => port,
        locale: () => 'en',
        title: () => 'T',
        scene: () => null,
        onended: (_th, reply) => {
          refreshRateLimit(reply.chat?.code, provider, subs)
        },
      })
      await flow.send(new LessonThread('t', null), 'hi')
      await Promise.resolve()
    }

    await runFailure('cli_rate_limited', { kind: 'claude_cli', has_key: false })
    expect(reads).toBe(2)

    // Own API key and http_rate_limited must not trigger a read.
    await runFailure('cli_rate_limited', { kind: 'claude_cli', has_key: true })
    await runFailure('http_rate_limited', { kind: 'claude_cli', has_key: false })
    await runFailure('cli_rate_limited', { kind: 'anthropic', has_key: false })
    expect(reads).toBe(2)
  })

  it('drops the reset time once the reset moment passes', () => {
    vi.useFakeTimers()
    const start = Date.UTC(2026, 11, 25, 12, 0)
    const resetAt = start + 60_000
    vi.setSystemTime(start)

    const before = render(ChatError, { props: { ...base, limitKind: 'claude_cli', resetAt } }).body
    expect(before).toContain("Claude's limit is reached, back at")

    const onPass = vi.fn()
    const stop = afterReset(resetAt, onPass)
    vi.advanceTimersByTime(59_999)
    expect(onPass).not.toHaveBeenCalled()
    vi.advanceTimersByTime(1)
    expect(onPass).toHaveBeenCalledTimes(1)
    stop()

    const after = render(ChatError, { props: { ...base, limitKind: 'claude_cli', resetAt } }).body
    expect(after).toContain(reasonLine('cli_rate_limited'))
    expect(after).not.toContain('back at')

    // Cleanup cancels the timer before the moment arrives.
    const cancelled = vi.fn()
    const cleanup = afterReset(Date.now() + 10_000, cancelled)
    cleanup()
    vi.advanceTimersByTime(10_000)
    expect(cancelled).not.toHaveBeenCalled()
  })
})
