// Native adapter with a recorded `invoke`: command names, argument shapes and error mapping
// as desktop/src/commands.rs expects them (no Tauri needed).
import { describe, expect, it } from 'vitest'
import { SubmitGate } from '../data/submit'
import { createNativePort, type Invoke } from './native'
import { PortError } from './port'

function recorder(reply: (cmd: string, args?: Record<string, unknown>) => unknown = () => null) {
  const calls: { cmd: string; args?: Record<string, unknown> }[] = []
  const invoke: Invoke = async <T>(cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args })
    const out = reply(cmd, args)
    if (out instanceof Error || (out && typeof out === 'object' && 'reject' in out)) throw (out as { reject: unknown }).reject ?? out
    return out as T
  }
  return { calls, port: createNativePort(invoke) }
}

describe('native adapter: stage 04', () => {
  it('sends evidence through the evidence commands and keeps the stage 03 ones without it', async () => {
    const { calls, port } = recorder()
    const answer = { kind: 'numeric' as const, value: 0.5 }
    await port.attemptSubmit({ session_id: 's-1', client_event: 'e-1', answer, evidence: { confidence: 3 } })
    await port.attemptSubmit({ session_id: 's-1', client_event: 'e-2', answer, evidence: { reasoning: '   ' } })
    await port.runAnswer({ run_id: 'r-1', answer, evidence: { reasoning: 'half' } })
    await port.runAnswer({ run_id: 'r-1', answer })
    expect(calls.map((c) => c.cmd)).toEqual(['attempt_submit_with_evidence', 'attempt_submit', 'run_answer_with_evidence', 'run_answer'])
    expect(calls[0].args).toEqual({ request: { session_id: 's-1', client_event: 'e-1', answer, evidence: { confidence: 3 } } })
    // Blank evidence is left out of the stage 03 command (it refuses unknown fields).
    expect(calls[1].args).toEqual({ request: { session_id: 's-1', client_event: 'e-2', answer } })
  })

  it('names the learning commands as desktop/src/commands_learning.rs registers them', async () => {
    const { calls, port } = recorder()
    const answer = { kind: 'numeric' as const, value: 0.5 }
    await port.reviewQueue({ day_start_utc: 5 })
    await port.reviewAnswer({ pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sine-30', kind: 'review', variant: 0, client_event: 'rv-1', answer, evidence: {} })
    await port.calibration()
    await port.knowledgeMap({ pack_id: 'atlas.sine', pack_rev: 1 })
    await port.planGraph({ done: ['n-1'] })
    await port.mixedCheckStart({ run_id: 'r-m', kind: 'exam', packs: [{ pack_id: 'atlas.sine', pack_rev: 1 }] })
    await port.labPack()
    await port.labReading({ shape: 'cone', radius_cm: 3, height_cm: 6, slice_percent: 50 })
    expect(calls.map((c) => c.cmd)).toEqual(['review_queue', 'review_answer', 'calibration', 'knowledge_map', 'plan_graph', 'mixed_check_start', 'lab_pack', 'lab_reading'])
    expect(calls[1].args).toEqual({ request: { pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sine-30', variant: 0, kind: 'review', client_event: 'rv-1', answer } })
    expect(calls[2].args).toBeUndefined()
    expect(calls[6].args).toBeUndefined()
  })
})

describe('native adapter', () => {
  it('is the native host', () => {
    expect(recorder().port.host).toBe('native')
  })

  it('calls commands without a request with no arguments', async () => {
    const { calls, port } = recorder()
    await port.storeStatus()
    await port.noteList()
    await port.planGet()
    await port.planUndo()
    await port.runsOpen()
    await port.preferencesGet()
    await port.packList()
    await port.backupExport()
    await port.backupDiscard()
    expect(calls.map((c) => c.cmd)).toEqual([
      'store_status',
      'note_list',
      'plan_get',
      'plan_undo',
      'runs_open',
      'preferences_get',
      'pack_list',
      'backup_export',
      'backup_discard',
    ])
    expect(calls.every((c) => c.args === undefined)).toBe(true)
  })

  it('wraps every other request as {request}', async () => {
    const { calls, port } = recorder((cmd) => (cmd === 'thread_open' ? { thread: { id: 't-sine' } } : null))
    await port.threadOpen({ thread_id: 't-sine' })
    await port.noteSave({ id: 'n-1', body: 'x' })
    await port.attemptSubmit({ session_id: 's-1', client_event: 'e-1', answer: { kind: 'numeric', value: 0.5 } })
    await port.planApply({})
    await port.backupRestore({ token: 'tok', mode: 'merge' })
    expect(calls).toEqual([
      { cmd: 'thread_open', args: { request: { thread_id: 't-sine' } } },
      { cmd: 'note_save', args: { request: { id: 'n-1', body: 'x' } } },
      { cmd: 'attempt_submit', args: { request: { session_id: 's-1', client_event: 'e-1', answer: { kind: 'numeric', value: 0.5 } } } },
      { cmd: 'plan_apply', args: { request: {} } },
      { cmd: 'backup_restore', args: { request: { token: 'tok', mode: 'merge' } } },
    ])
  })

  it('lists all threads unless asked otherwise, and the preview asks the host for the file', async () => {
    const { calls, port } = recorder((cmd) => (cmd === 'thread_list' ? [] : null))
    await port.threadList()
    await port.backupPreview({ text: 'ignored', bytes: 7 })
    expect(calls).toEqual([
      { cmd: 'thread_list', args: { request: {} } },
      { cmd: 'backup_preview', args: undefined },
    ])
  })

  it('names the thread commands of the sidebar and fills the defaults the host leaves out', async () => {
    const t = { id: 't-1', title: 'A' }
    const { calls, port } = recorder((cmd) =>
      cmd === 'thread_list' ? [t, { ...t, pinned: true, chat_mode: 'solo' }] : cmd === 'thread_open' ? { thread: t, messages: [] } : cmd === 'thread_delete' ? null : t,
    )
    const defaults = { ...t, pinned: false, chat_mode: 'explain' }
    expect(await port.threadList()).toEqual([defaults, { ...t, pinned: true, chat_mode: 'solo' }])
    expect((await port.threadOpen({ thread_id: 't-1' })).thread).toEqual(defaults)
    expect(await port.threadRename({ thread_id: 't-1', title: 'A' })).toEqual(defaults)
    expect(await port.threadPin({ thread_id: 't-1', pinned: false })).toEqual(defaults)
    expect(await port.threadSetMode({ thread_id: 't-1', mode: 'explain' })).toEqual(defaults)
    expect(await port.threadDelete({ thread_id: 't-1' })).toBeUndefined()
    expect(calls.slice(2)).toEqual([
      { cmd: 'thread_rename', args: { request: { thread_id: 't-1', title: 'A' } } },
      { cmd: 'thread_pin', args: { request: { thread_id: 't-1', pinned: false } } },
      { cmd: 'thread_set_mode', args: { request: { thread_id: 't-1', mode: 'explain' } } },
      { cmd: 'thread_delete', args: { request: { thread_id: 't-1' } } },
    ])
  })

  it('keeps the code, retryable flag, detail and expression detail of a refusal', async () => {
    const { port } = recorder(() => ({
      reject: {
        code: 'session',
        message: 'answer could not be read',
        retryable: false,
        detail: { cause: { reason: 'answer' } },
        answer: { kind: 'expression', code: 'expr_syntax', at: 11 },
      },
    }))
    const e = await port.attemptSubmit({ session_id: 's', client_event: 'e', answer: { kind: 'expression', text: '(x - 2)^2 -' } }).catch((x) => x)
    expect(e).toBeInstanceOf(PortError)
    expect(e).toMatchObject({ code: 'session', retryable: false, reason: 'answer', answer: { code: 'expr_syntax', at: 11 } })
  })

  it('maps busy and write_failed as retryable store errors', async () => {
    for (const code of ['busy', 'write_failed']) {
      const { port } = recorder(() => ({ reject: { code, message: code, retryable: true, detail: { error: code } } }))
      const e = (await port.noteSave({ id: 'n', body: 'x' }).catch((x) => x)) as PortError
      expect(e.code).toBe(code)
      expect(e.retryable).toBe(true)
    }
  })

  it('turns anything else a host throws into a retryable internal error', async () => {
    const { port } = recorder(() => ({ reject: 'command attempt_submit not allowed' }))
    const e = (await port.storeStatus().catch((x) => x)) as PortError
    expect(e).toBeInstanceOf(PortError)
    expect(e.code).toBe('internal')
    expect(e.message).toContain('not allowed')
  })

  it('idempotent: a retry after an error sends the same client event, a double click sends once', async () => {
    let fail = true
    const { calls, port } = recorder((cmd) => {
      if (cmd !== 'attempt_submit') return null
      if (fail) {
        fail = false
        return { reject: { code: 'busy', message: 'busy', retryable: true } }
      }
      return { receipt: { attempt_id: 'a-1' }, replayed: false, next: null }
    })
    const gate = new SubmitGate()
    const answer = { kind: 'numeric', value: 0.5 } as const
    const key = JSON.stringify(answer)
    const send = (event: string) => port.attemptSubmit({ session_id: 's-1', client_event: event, answer })
    await expect(gate.run(key, send)).rejects.toMatchObject({ code: 'busy' })
    const [first, second] = await Promise.all([gate.run(key, send), gate.run(key, send)])
    expect(first).not.toBeNull()
    expect(second).toBeNull()
    const events = calls.filter((c) => c.cmd === 'attempt_submit').map((c) => (c.args?.request as { client_event: string }).client_event)
    expect(events).toHaveLength(2)
    expect(events[0]).toBe(events[1])
    expect(events[0]).toMatch(/^e-[0-9a-f]{24}$/)
  })

  it('idempotent: a changed answer after an error gets a new client event', async () => {
    const gate = new SubmitGate()
    const seen: string[] = []
    const failing = async (event: string) => {
      seen.push(event)
      throw new PortError({ code: 'busy', message: 'busy', retryable: true })
    }
    await gate.run('a', failing).catch(() => undefined)
    await gate.run('a', failing).catch(() => undefined)
    await gate.run('b', failing).catch(() => undefined)
    expect(seen[0]).toBe(seen[1])
    expect(seen[2]).not.toBe(seen[0])
  })
})

describe('native adapter: solution', () => {
  it('invokes the three solution commands with their requests', async () => {
    const { calls, port } = recorder()
    await port.solutionOffer({ session_id: 's-1' })
    await port.solutionDecline({ session_id: 's-1' })
    await port.solutionConfirm({ session_id: 's-1', client_event: 'c-1' })
    expect(calls).toEqual([
      { cmd: 'solution_offer', args: { request: { session_id: 's-1' } } },
      { cmd: 'solution_decline', args: { request: { session_id: 's-1' } } },
      { cmd: 'solution_confirm', args: { request: { session_id: 's-1', client_event: 'c-1' } } },
    ])
  })
})

describe('native adapter: task versions', () => {
  it('sends the version the answer was asked in, with evidence and without', async () => {
    const { calls, port } = recorder()
    const request = { pack_id: 'p', pack_rev: 1, task_id: 't', kind: 'review' as const, variant: 2, answer: { kind: 'integer' as const, value: 4 } }
    await port.reviewAnswer({ ...request, client_event: 'e-1' })
    await port.reviewAnswer({ ...request, client_event: 'e-2', evidence: { confidence: 3 } })
    expect(calls.map((c) => [c.cmd, (c.args?.request as { variant: number }).variant])).toEqual([
      ['review_answer', 2],
      ['review_answer', 2],
    ])
  })
})
