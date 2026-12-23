// The consent flow of a tutor exchange with a scripted tutor port: a declined request sends
// nothing, Allow sends exactly the digest the sheet showed, Stop cancels a streaming run, and
// the meter line names usd, local or an honest unknown cost (never a made-up zero).
import { describe, expect, it } from 'vitest'
import type { AskReply, MeterRecord, Preview, RunSummary, TutorEvent, TutorPort } from '../../lib/bridge/tutor'
import { meterLine, TutorFlow, type TutorReply } from './consent.svelte'

const preview: Preview = {
  request_id: 'q-1',
  skill: 'question',
  kind: { kind: 'skill' },
  provider: 'anthropic',
  destination: 'api.anthropic.com',
  endpoint: 'https://api.anthropic.com',
  model: 'claude-test',
  data_path: 'Sent to Anthropic over HTTPS.',
  limits: { first_output_ms: 20000, total_ms: 60000, max_output_tokens: 400, max_output_bytes: 65536 },
  system: 'SYSTEM',
  user: 'USER',
  digest: 'd1g3st',
}

const record = (cost: MeterRecord['cost'], input: number | null = 12, output: number | null = 7): MeterRecord => ({
  request_id: 'q-1',
  skill: 'question',
  provider: 'anthropic',
  model: 'claude-test',
  outcome: 'valid',
  duration_ms: 10,
  usage: { input_tokens: input, output_tokens: output },
  cost,
})

const output = { skill: 'question', type: 'tutor_turn', payload: { question: 'What happens at x = h?' }, references: [], verification: 'unverified_prose' as const }

interface Script {
  ask?: AskReply
  /** Events sent during the run, then the summary (or a promise the test resolves). */
  events?: TutorEvent[]
  summary?: RunSummary | Promise<RunSummary>
}

function harness(script: Script) {
  const calls: { cmd: string; arg: unknown }[] = []
  let emit: ((e: TutorEvent) => void) | null = null
  const port = {
    host: 'native',
    ask: async (r: unknown) => {
      calls.push({ cmd: 'ask', arg: r })
      return script.ask ?? { route: 'consent', preview, network: { kind: 'leaves_device', destination: 'api.anthropic.com', data_path: 'x' } }
    },
    run: async (r: unknown, onEvent: (e: TutorEvent) => void) => {
      calls.push({ cmd: 'run', arg: r })
      emit = onEvent
      for (const e of script.events ?? []) onEvent(e)
      return script.summary ?? { outcome: { outcome: 'valid', code: 'valid', output }, record: record({ kind: 'estimated', usd: 0.0012, table_date: 'x', source: 'y' }), session: {} }
    },
    cancel: async (r: unknown) => {
      calls.push({ cmd: 'cancel', arg: r })
    },
  } as unknown as TutorPort
  const finals: TutorReply[] = []
  const flow = new TutorFlow({ port: () => port, providerLabel: () => 'My Claude', onfinal: (r) => finals.push(r) })
  return { flow, calls, finals, emit: (e: TutorEvent) => emit?.(e) }
}

const ask = { request_id: 'q-1', skill: 'question', thread_id: 't-sine', session_id: null, learner_text: 'Why?' }

describe('consent flow', () => {
  it('shows the preview and sends nothing when declined', async () => {
    const h = harness({})
    await h.flow.ask(ask, 't-sine')
    expect(h.flow.phase).toBe('consent')
    expect(h.flow.preview?.digest).toBe('d1g3st')
    expect(await h.flow.decline()).toBe(true)
    expect(h.calls.map((c) => c.cmd)).toEqual(['ask', 'cancel'])
    expect(h.calls[1].arg).toEqual({ request_id: 'q-1' })
    expect(h.flow.phase).toBe('idle')
    // Allow after the decline does nothing.
    await h.flow.allow()
    expect(h.calls.some((c) => c.cmd === 'run')).toBe(false)
    expect(h.finals).toEqual([])
  })

  it('runs exactly the digest the sheet showed and ends with the validated output', async () => {
    const h = harness({ events: [{ request_id: 'q-1', seq: 1, body: { kind: 'delta', text: 'What ' } }] })
    await h.flow.ask(ask, 't-sine')
    await h.flow.allow()
    const run = h.calls.find((c) => c.cmd === 'run')
    expect(run?.arg).toEqual({ request_id: 'q-1', digest: 'd1g3st' })
    expect(h.finals).toHaveLength(1)
    const r = h.finals[0]
    expect(r).toMatchObject({ source: 'model', state: 'done', code: null, provider: 'My Claude', model: 'claude-test' })
    expect(r.output?.payload).toEqual({ question: 'What happens at x = h?' })
    expect(r.meter?.cost).toBe('usd')
    expect(h.flow.phase).toBe('idle')
  })

  it('streams draft text through the event gate while running', async () => {
    let finish: (s: RunSummary) => void = () => undefined
    const summary = new Promise<RunSummary>((res) => (finish = res))
    const h = harness({ summary })
    await h.flow.ask(ask, 't-sine')
    const running = h.flow.allow()
    await Promise.resolve()
    h.emit({ request_id: 'q-1', seq: 1, body: { kind: 'delta', text: 'Wh' } })
    h.emit({ request_id: 'q-0', seq: 2, body: { kind: 'delta', text: 'XX' } })
    h.emit({ request_id: 'q-1', seq: 1, body: { kind: 'delta', text: 'YY' } })
    h.emit({ request_id: 'q-1', seq: 2, body: { kind: 'delta', text: 'at' } })
    expect(h.flow.phase).toBe('streaming')
    expect(h.flow.reply?.state).toBe('streaming')
    expect(h.flow.reply?.text).toBe('What')
    finish({ outcome: { outcome: 'valid', code: 'valid', output }, record: record({ kind: 'local' }), session: {} as RunSummary['session'] })
    await running
    expect(h.finals[0].state).toBe('done')
  })

  it('cancels a streaming run with tutor_cancel and keeps it as interrupted', async () => {
    let finish: (s: RunSummary) => void = () => undefined
    const summary = new Promise<RunSummary>((res) => (finish = res))
    const h = harness({ summary })
    await h.flow.ask(ask, 't-sine')
    const running = h.flow.allow()
    await Promise.resolve()
    await h.flow.stop()
    expect(h.calls.filter((c) => c.cmd === 'cancel').map((c) => c.arg)).toEqual([{ request_id: 'q-1' }])
    finish({ outcome: { outcome: 'cancelled', code: 'cancelled' }, record: record({ kind: 'unknown', reason: 'no_usage' }, null, null), session: {} as RunSummary['session'] })
    await running
    expect(h.finals[0]).toMatchObject({ state: 'interrupted', code: 'cancelled', source: 'model' })
    expect(h.finals[0].meter?.cost).toBe('unknown')
  })

  it('shows a failed run with its reason code', async () => {
    const h = harness({ summary: { outcome: { outcome: 'failed', code: 'http_unauthorized' }, record: record({ kind: 'none' }), session: {} as RunSummary['session'] } })
    await h.flow.ask(ask, 't-sine')
    await h.flow.allow()
    expect(h.finals[0]).toMatchObject({ state: 'failed', code: 'http_unauthorized' })
  })

  it('answers locally at once, without consent, and refusals carry their code', async () => {
    const local = harness({ ask: { route: 'local', skill: 'question', output } })
    await local.flow.ask(ask, 't-sine')
    expect(local.calls.map((c) => c.cmd)).toEqual(['ask'])
    expect(local.finals[0]).toMatchObject({ source: 'local', state: 'done', meter: null })
    const off = harness({ ask: { route: 'unavailable', code: 'skill_off' } })
    await off.flow.ask(ask, 't-sine')
    expect(off.finals[0]).toMatchObject({ source: 'local', state: 'failed', code: 'skill_off' })
  })
})

describe('meter line', () => {
  it('names tokens and the cost: usd, local, or unknown (never zero)', () => {
    expect(meterLine(record({ kind: 'estimated', usd: 0.0012, table_date: '2026-12-16', source: 'x' }))).toEqual({ cost: 'usd', text: '12 in · 7 out · $0.0012' })
    expect(meterLine(record({ kind: 'estimated', usd: 0.25, table_date: '2026-12-16', source: 'x' })).text).toBe('12 in · 7 out · $0.25')
    expect(meterLine(record({ kind: 'local' }))).toEqual({ cost: 'local', text: '12 in · 7 out · local, no charge' })
    const unknown = meterLine(record({ kind: 'unknown', reason: 'cli_subscription' }))
    expect(unknown).toEqual({ cost: 'unknown', text: '12 in · 7 out · cost unknown' })
    expect(meterLine(record({ kind: 'unknown', reason: 'custom_endpoint' }, null, null))).toEqual({ cost: 'unknown', text: 'tokens not reported · cost unknown' })
    expect(unknown.text).not.toMatch(/\$0(\.0+)?\b/)
  })
})
