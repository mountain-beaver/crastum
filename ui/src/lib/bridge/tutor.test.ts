// Tutor port: the native adapter with a recorded `invoke` and a fake Channel (command names,
// argument shapes, error mapping), the web adapter with an injected fake core (local route,
// switches, refusals), and the view-side event gate.
import { describe, expect, it } from 'vitest'
import type { ChatEvent, ChatRequest } from './chat'
import type { Invoke } from './native'
import { PortError } from './port'
import { EventGate, newRequestId, reasonOf, type TutorEvent } from './tutor'
import { createNativeTutor } from './tutor-native'
import { createWebTutor, type TutorBindings } from './tutor-web'

class FakeChannel<T> {
  constructor(readonly onmessage: (m: T) => void) {}
}

function recorder(reply: (cmd: string, args?: Record<string, unknown>) => unknown = () => null) {
  const calls: { cmd: string; args?: Record<string, unknown> }[] = []
  const invoke: Invoke = async <T>(cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args })
    const out = reply(cmd, args)
    if (out && typeof out === 'object' && 'reject' in out) throw (out as { reject: unknown }).reject
    return out as T
  }
  const port = createNativeTutor(invoke, (onmessage) => new FakeChannel(onmessage))
  return { calls, port }
}

const ev = (request_id: string, seq: number, body: TutorEvent['body']): TutorEvent => ({ request_id, seq, body })

describe('native tutor adapter', () => {
  it('is the native host', () => {
    expect(recorder().port.host).toBe('native')
  })

  it('calls the commands without a request with no arguments', async () => {
    const { calls, port } = recorder()
    await port.configGet()
    await port.skillsGet()
    await port.meterGet()
    await port.detectLocal()
    await port.generatedList()
    await port.pdfImport()
    expect(calls.map((c) => c.cmd)).toEqual(['tutor_config_get', 'tutor_skills_get', 'tutor_meter_get', 'tutor_detect_local', 'generated_list', 'pdf_import'])
    expect(calls.every((c) => c.args === undefined)).toBe(true)
  })

  it('wraps every other request as {request} under the contract names', async () => {
    const { calls, port } = recorder()
    await port.providerSave({ id: 'p1', kind: 'ollama', label: 'Local', endpoint: 'http://127.0.0.1:11434', model: 'm' })
    await port.providerRemove({ id: 'p1' })
    await port.keySet({ id: 'p1', key: 'k' })
    await port.keyClear({ id: 'p1' })
    await port.keyringSet({ enabled: true, consent: true })
    await port.slotsSet({ strong: 'p1', cheap: null })
    await port.test({ id: 'p1' })
    await port.instructionSet({ skill: 'hint', text: null })
    await port.ask({ request_id: 'q-1', skill: 'question', thread_id: 't-sine', session_id: null, learner_text: 'why?' })
    await port.cancel({ request_id: 'q-1' })
    await port.draftAsk({ request_id: 'd-1', topic: 'Knots', goal: 'tie', level: 'beginner' })
    await port.generatedSave({ pack_id: 'gen.a' })
    await port.generatedDiscard({ pack_id: 'gen.a' })
    await port.generatedClear({ pack_id: 'gen.a', run_id: 'r-1' })
    await port.activeSet({ provider_id: 'p1' })
    expect(calls.map((c) => c.cmd)).toEqual([
      'tutor_provider_save',
      'tutor_provider_remove',
      'tutor_key_set',
      'tutor_key_clear',
      'tutor_keyring_set',
      'tutor_slots_set',
      'tutor_test',
      'tutor_instruction_set',
      'tutor_ask',
      'tutor_cancel',
      'draft_ask',
      'generated_save',
      'generated_discard',
      'generated_clear',
      'tutor_active_set',
    ])
    for (const c of calls) expect(Object.keys(c.args ?? {})).toEqual(['request'])
    expect(calls[8].args).toEqual({ request: { request_id: 'q-1', skill: 'question', thread_id: 't-sine', session_id: null, learner_text: 'why?' } })
    expect(calls[7].args).toEqual({ request: { skill: 'hint', text: null } })
  })

  it('streams tutor_run and draft_run through a Channel passed as onEvent', async () => {
    const got: unknown[] = []
    const { calls, port } = recorder((cmd, args) => {
      const ch = args?.onEvent as FakeChannel<unknown>
      ch.onmessage({ request_id: 'q-1', seq: 1, body: { kind: 'delta', text: 'Wh' } })
      return cmd === 'tutor_run' ? { outcome: { outcome: 'cancelled', code: 'cancelled' } } : { outcome: 'stopped', code: 'cancelled', attempts: [], max_attempts: 3 }
    })
    await port.run({ request_id: 'q-1', digest: 'abc' }, (e) => got.push(e))
    await port.draftRun({ request_id: 'd-1', digest: 'def' }, (e) => got.push(e))
    expect(calls.map((c) => c.cmd)).toEqual(['tutor_run', 'draft_run'])
    expect(calls[0].args?.request).toEqual({ request_id: 'q-1', digest: 'abc' })
    expect(calls[1].args?.request).toEqual({ request_id: 'd-1', digest: 'def' })
    expect(calls[0].args?.onEvent).toBeInstanceOf(FakeChannel)
    expect(Object.keys(calls[0].args ?? {})).toEqual(['request', 'onEvent'])
    expect(got).toHaveLength(2)
  })

  it('streams a chat message, its approval and names the cancel command', async () => {
    const request: ChatRequest = {
      request_id: 'c-1',
      thread_id: 't-1',
      topic_title: 'Арифметика',
      mode: 'explain',
      ui_locale: 'ru',
      message: 'Почему 2+2=4?',
      history: [{ role: 'learner', text: 'Привет' }],
      scene_state: { kind: 'unit_circle', values: [30], lens: 'compare' },
    }
    const events: ChatEvent[] = [
      { kind: 'delta', seq: 1, text: 'По' },
      { kind: 'visual', seq: 2, at: 2, block: { kind: 'scene_update', scene: 'unit_circle', params: [150], marks: [] } },
      { kind: 'error', seq: 3, code: 'cancelled', detail_key: 'chat.error.cancelled', partial_text: 'По' },
    ]
    const { calls, port } = recorder((cmd, args) => {
      if (cmd === 'chat_cancel') return null
      for (const e of events) (args?.onEvent as FakeChannel<ChatEvent>).onmessage(e)
      return { route: 'finished', code: 'cancelled', messages: [], stored: true }
    })
    const got: ChatEvent[] = []
    expect(await port.chatSend(request, (e) => got.push(e))).toMatchObject({ route: 'finished', code: 'cancelled' })
    expect(got).toEqual(events)
    await port.chatApproveAndSend({ request_id: 'c-1', digest: 'abc' }, (e) => got.push(e))
    expect(await port.chatCancel({ request_id: 'c-1' })).toBeUndefined()
    expect(calls.map((c) => c.cmd)).toEqual(['chat_send', 'chat_approve_and_send', 'chat_cancel'])
    expect(calls[0].args?.request).toEqual(request)
    expect(calls[1].args?.request).toEqual({ request_id: 'c-1', digest: 'abc' })
    expect(calls[1].args?.onEvent).toBeInstanceOf(FakeChannel)
    expect(calls[2].args).toEqual({ request: { request_id: 'c-1' } })
    expect(got).toHaveLength(6)
  })

  describe('a provider with an address the app does not know', () => {
    const profile = { id: 'p', kind: 'openai_compatible' as const, label: 'X', endpoint: 'https://llm.example.test/v1', model: 'm' }
    const refusal = { reject: { code: 'tutor', message: '', retryable: false, detail: { reason: 'address_not_confirmed' } } }
    const host = (answer: boolean) => {
      let confirmed = false
      return recorder((cmd) => {
        if (cmd === 'tutor_address_confirm') return (confirmed = answer)
        return confirmed ? { saved: true } : refusal
      })
    }

    it('is saved after the learner confirmed it in the dialog of the host', async () => {
      const { calls, port } = host(true)
      expect(await port.providerSave(profile)).toEqual({ saved: true })
      expect(calls.map((c) => c.cmd)).toEqual(['tutor_provider_save', 'tutor_address_confirm', 'tutor_provider_save'])
      expect(calls[1]?.args).toEqual({ request: { endpoint: profile.endpoint } })
    })

    it('is not saved when the learner declines, and nothing else asks', async () => {
      const { calls, port } = host(false)
      const e = await port.providerSave(profile).catch((x: unknown) => x)
      expect(reasonOf(e)).toBe('address_not_confirmed')
      expect(calls.map((c) => c.cmd)).toEqual(['tutor_provider_save', 'tutor_address_confirm'])
      const other = recorder(() => ({ reject: { code: 'tutor', message: '', retryable: false, detail: { reason: 'storage' } } }))
      await expect(other.port.providerSave(profile)).rejects.toBeInstanceOf(PortError)
      expect(other.calls).toHaveLength(1)
    })
  })

  it('maps a host refusal to a PortError and reads the tutor reason code', async () => {
    const { port } = recorder(() => ({
      reject: { code: 'tutor', message: 'skill is off', retryable: false, detail: { reason: 'skill_off' } },
    }))
    const err = await port.ask({ request_id: 'q-2', skill: 'hint', learner_text: '' }).catch((e: unknown) => e)
    expect(err).toBeInstanceOf(PortError)
    expect((err as PortError).code).toBe('tutor')
    expect(reasonOf(err)).toBe('skill_off')
    expect(reasonOf(new PortError({ code: 'unavailable', message: '', retryable: false }))).toBe('unavailable')
    const plain = await recorder(() => ({ reject: new Error('boom') })).port.meterGet().catch((e: unknown) => e)
    expect((plain as PortError).code).toBe('internal')
  })
})

describe('reasonOf', () => {
  it('reads detail.reason only from a tutor refusal; other errors give their own code', () => {
    const tutorRefusal = new PortError({ code: 'tutor', message: '', retryable: false, detail: { reason: 'blocked_mode_tutor' } })
    expect(reasonOf(tutorRefusal)).toBe('blocked_mode_tutor')
    // Store validation carries a sentence in detail.reason: never a reason code.
    const invalid = new PortError({ code: 'invalid', message: '', retryable: false, detail: { field: 'title', reason: 'must be 1-64 characters of A-Z a-z 0-9 . _ -' } })
    expect(reasonOf(invalid)).toBe('invalid')
    // The web demo's own refusal of a model feature says it works in the desktop app.
    const web = new PortError({ code: 'unavailable', message: '', retryable: false, detail: { reason: 'needs_model' } })
    expect(reasonOf(web)).toBe('unavailable')
    expect(reasonOf(new PortError({ code: 'tutor', message: '', retryable: false }))).toBe('tutor')
  })
})

describe('web tutor adapter', () => {
  const output = { skill: 'question', type: 'tutor_turn', payload: { question: 'What do you predict?' }, references: [], verification: 'unverified_prose' }

  function web(off: string[] = [], bindings?: TutorBindings) {
    const requests: unknown[] = []
    const core: TutorBindings = bindings ?? {
      tutorLocal: (req) => {
        requests.push(JSON.parse(req))
        return JSON.stringify({ ok: { route: 'local', skill: 'question', output } })
      },
      tutorSkills: () =>
        JSON.stringify({
          ok: [
            { id: 'hint', name: 'Hints', enabled: true, locked_on: false, instruction: 'x', shipped_instruction: 'x', overridden: false },
            { id: 'audit', name: 'Audit', enabled: true, locked_on: true, instruction: 'y', shipped_instruction: 'y', overridden: false },
          ],
        }),
    }
    const port = createWebTutor({
      core,
      session: (id) => (id === 's-sine.t1.guided' ? { pack_id: 'atlas.sine', snapshot: '{"opaque":1}' } : null),
      skillsOff: () => off,
    })
    return { port, requests }
  }

  it('answers through the local tutor with the stored session snapshot as context', async () => {
    const { port, requests } = web()
    const reply = await port.ask({ request_id: 'q-1', skill: 'question', thread_id: 't-sine', session_id: 's-sine.t1.guided', learner_text: 'why?' })
    expect(reply).toEqual({ route: 'local', skill: 'question', output })
    expect(requests).toEqual([{ skill: 'question', pack_id: 'atlas.sine', session: '{"opaque":1}', learner_text: 'why?' }])
    await port.ask({ request_id: 'q-2', skill: 'question', learner_text: 'hi' })
    expect(requests[1]).toEqual({ skill: 'question', pack_id: null, session: null, learner_text: 'hi' })
  })

  it('refuses a skill the learner turned off, but never the locked audit skill', async () => {
    const { port, requests } = web(['hint', 'audit'])
    expect(await port.ask({ request_id: 'q-1', skill: 'hint', learner_text: '' })).toEqual({ route: 'unavailable', code: 'skill_off' })
    expect(requests).toHaveLength(0)
    const skills = await port.skillsGet()
    expect(skills.find((s) => s.id === 'hint')?.enabled).toBe(false)
    expect(skills.find((s) => s.id === 'audit')?.enabled).toBe(true)
  })

  it('says the local tutor is unavailable when the build has no tutor binding', async () => {
    const { port } = web([], {})
    expect(await port.ask({ request_id: 'q-1', skill: 'question', learner_text: 'x' })).toEqual({ route: 'unavailable', code: 'local_unavailable' })
  })

  it('passes a core refusal on with its code, and never offers a model route', async () => {
    const refusing = web([], { tutorLocal: () => JSON.stringify({ ok: { route: 'unavailable', code: 'blocked_mode_tutor' } }) })
    expect(await refusing.port.ask({ request_id: 'q', skill: 'question', learner_text: 'x' })).toEqual({ route: 'unavailable', code: 'blocked_mode_tutor' })
    const consent = web([], { tutorLocal: () => JSON.stringify({ ok: { route: 'consent', preview: {}, network: {} } }) })
    expect(await consent.port.ask({ request_id: 'q', skill: 'question', learner_text: 'x' })).toEqual({ route: 'unavailable', code: 'needs_model' })
    const failing = web([], { tutorLocal: () => JSON.stringify({ err: { code: 'invalid', message: 'bad', retryable: false } }) })
    await expect(failing.port.ask({ request_id: 'q', skill: 'question', learner_text: 'x' })).rejects.toBeInstanceOf(PortError)
  })

  it('refuses every model feature with unavailable', async () => {
    const { port } = web()
    expect(port.host).toBe('web')
    const refused = [
      port.configGet(),
      port.providerSave({ id: 'p', kind: 'anthropic', label: 'A', endpoint: 'https://api.anthropic.com', model: 'm' }),
      port.keySet({ id: 'p', key: 'k' }),
      port.keyringSet({ enabled: true, consent: true }),
      port.slotsSet({ strong: 'p' }),
      port.test({ id: 'p' }),
      port.instructionSet({ skill: 'hint', text: 'x' }),
      port.run({ request_id: 'q', digest: 'd' }, () => undefined),
      port.meterGet(),
      port.draftRun({ request_id: 'd', digest: 'd' }, () => undefined),
      port.generatedSave({ pack_id: 'g' }),
      port.generatedClear({ pack_id: 'g', run_id: 'r' }),
      port.pdfImport(),
    ]
    for (const p of refused) {
      const e = await p.catch((x: unknown) => x)
      expect(e).toBeInstanceOf(PortError)
      expect((e as PortError).code).toBe('unavailable')
    }
    expect(await port.draftAsk({ request_id: 'd', topic: 'x' })).toEqual({ route: 'unavailable', code: 'needs_model' })
    expect(await port.generatedList()).toEqual([])
    const message: ChatRequest = { request_id: 'c', thread_id: 't', topic_title: 'T', mode: 'solo', ui_locale: 'en', message: 'Hi' }
    const events: ChatEvent[] = []
    expect(await port.chatSend(message, (e) => events.push(e))).toEqual({ route: 'unavailable', code: 'needs_model' })
    expect(events).toEqual([])
    expect(await port.chatCancel({ request_id: 'c' })).toBeUndefined()
    await expect(port.chatApproveAndSend({ request_id: 'c', digest: 'd' }, () => undefined)).rejects.toBeInstanceOf(PortError)
  })
})

describe('event gate', () => {
  it('passes only the active request, with increasing seq, and nothing after done', () => {
    const g = new EventGate()
    expect(g.accept(ev('q-1', 1, { kind: 'delta', text: 'a' }))).toBe(false)
    g.open('q-1')
    expect(g.accept(ev('q-1', 1, { kind: 'delta', text: 'a' }))).toBe(true)
    expect(g.accept(ev('q-0', 2, { kind: 'delta', text: 'old request' }))).toBe(false)
    expect(g.accept(ev('q-1', 1, { kind: 'delta', text: 'repeat' }))).toBe(false)
    expect(g.accept(ev('q-1', 3, { kind: 'delta', text: 'b' }))).toBe(true)
    expect(g.accept(ev('q-1', 2, { kind: 'delta', text: 'late' }))).toBe(false)
    expect(g.accept(ev('q-1', 4, { kind: 'done', outcome: { outcome: 'valid', code: 'valid' } }))).toBe(true)
    expect(g.accept(ev('q-1', 5, { kind: 'delta', text: 'after done' }))).toBe(false)
    g.open('q-2')
    expect(g.accept(ev('q-1', 9, { kind: 'delta', text: 'previous' }))).toBe(false)
    expect(g.accept(ev('q-2', 1, { kind: 'delta', text: 'new' }))).toBe(true)
    g.close()
    expect(g.accept(ev('q-2', 2, { kind: 'delta', text: 'closed' }))).toBe(false)
  })

  it('makes request IDs the store accepts', () => {
    const a = newRequestId()
    expect(a).toMatch(/^[A-Za-z0-9._-]{1,64}$/)
    expect(newRequestId()).not.toBe(a)
  })
})
