// One tutor exchange at a time (docs/tutor.md, "Consent"): ask the host, and then either
//   - local: the validated output of the local tutor is the reply at once (nothing leaves);
//   - consent: the preview waits for the learner. Cancel drops the prepared request
//     (`tutor_cancel`, nothing is sent); Allow runs exactly the digest that was shown;
//   - unavailable: a failure line from the reason code.
// While a model replies, the draft text streams in through the event gate (only this request,
// increasing seq, nothing after done) and is marked unverified; the final reply is the
// validated output or a failure line. Stop cancels the run. The view renders `reply` and
// stores it through the content port when it is final (`onfinal`).
import { EventGate, reasonOf, type MeterRecord, type NetworkLabel, type Preview, type TutorAsk, type TutorPort, type ValidatedOutput } from '../../lib/bridge/tutor'
import { t } from '../../lib/i18n'

export type ReplyState = 'pending' | 'streaming' | 'done' | 'interrupted' | 'failed'

export interface MeterLine {
  cost: 'usd' | 'local' | 'unknown'
  text: string
}

export interface TutorReply {
  requestId: string
  skill: string
  source: 'local' | 'model'
  state: ReplyState
  /** Reason code when failed or interrupted. */
  code: string | null
  /** Draft text streamed so far (never shown as the final reply). */
  text: string
  output: ValidatedOutput | null
  /** Who answered: the provider's label (model) or null for the local tutor. */
  provider: string | null
  model: string | null
  meter: MeterLine | null
}

export type Phase = 'idle' | 'asking' | 'consent' | 'streaming'

const usd = (n: number) => (n >= 0.01 ? n.toFixed(2) : n > 0 ? n.toPrecision(2) : '0.00')

/** The meter line of a model reply: tokens in and out, and the cost; never a made-up zero. */
export function meterLine(r: MeterRecord): MeterLine {
  const i = r.usage?.input_tokens
  const o = r.usage?.output_tokens
  const tokens = typeof i === 'number' && typeof o === 'number' ? t('tutor.meter.tokens', { input: i, output: o }) : t('tutor.meter.tokensUnknown')
  const c = r.cost
  if (c?.kind === 'estimated' && typeof c.usd === 'number') return { cost: 'usd', text: `${tokens} · ${t('tutor.meter.usd', { usd: usd(c.usd) })}` }
  if (c?.kind === 'local') return { cost: 'local', text: `${tokens} · ${t('tutor.meter.local')}` }
  return { cost: 'unknown', text: `${tokens} · ${t('tutor.meter.unknown')}` }
}

export interface FlowOptions {
  port: () => TutorPort | null
  /** The label of the provider a preview names (Settings > Models), for the reply's source line. */
  providerLabel: (p: Preview) => string
  /** A reply became final (done, interrupted or failed): the view shows and stores it. */
  onfinal: (reply: TutorReply, threadId: string | null) => void
}

export class TutorFlow {
  phase: Phase = $state('idle')
  preview: Preview | null = $state.raw(null)
  network: NetworkLabel | null = $state.raw(null)
  /** The reply in flight (streaming); null otherwise. */
  reply: TutorReply | null = $state(null)
  /** The thread the exchange belongs to. */
  threadId: string | null = $state(null)
  readonly gate = new EventGate()
  readonly #o: FlowOptions

  constructor(o: FlowOptions) {
    this.#o = o
  }

  #final(r: TutorReply) {
    const thread = this.threadId
    this.reply = null
    this.preview = null
    this.network = null
    this.phase = 'idle'
    this.threadId = null
    this.gate.close()
    this.#o.onfinal(r, thread)
  }

  #failed(requestId: string, skill: string, source: 'local' | 'model', code: string, extra: Partial<TutorReply> = {}): TutorReply {
    return { requestId, skill, source, state: code === 'cancelled' ? 'interrupted' : 'failed', code, text: '', output: null, provider: null, model: null, meter: null, ...extra }
  }

  /** Asks the host. Local and unavailable replies are final at once; consent waits for allow/decline. */
  async ask(req: TutorAsk, threadId: string | null): Promise<void> {
    const port = this.#o.port()
    if (this.phase !== 'idle') return
    this.phase = 'asking'
    this.threadId = threadId
    if (!port) return this.#final(this.#failed(req.request_id, req.skill, 'local', 'local_unavailable'))
    try {
      const reply = await port.ask(req)
      if (reply.route === 'local') {
        return this.#final({ requestId: req.request_id, skill: req.skill, source: 'local', state: 'done', code: null, text: '', output: reply.output, provider: null, model: null, meter: null })
      }
      if (reply.route === 'unavailable') return this.#final(this.#failed(req.request_id, req.skill, 'local', reply.code))
      this.preview = reply.preview
      this.network = reply.network
      this.phase = 'consent'
    } catch (e) {
      this.#final(this.#failed(req.request_id, req.skill, 'local', reasonOf(e)))
    }
  }

  /** Consent declined: the prepared request is dropped on the host and nothing is sent. */
  async decline(): Promise<boolean> {
    const p = this.preview
    if (this.phase !== 'consent' || !p) return false
    this.preview = null
    this.network = null
    this.phase = 'idle'
    this.threadId = null
    await this.#o.port()?.cancel({ request_id: p.request_id }).catch(() => undefined)
    return true
  }

  /** Consent given: runs exactly the digest the sheet showed and streams the reply. */
  async allow(): Promise<void> {
    const p = this.preview
    const port = this.#o.port()
    if (this.phase !== 'consent' || !p || !port) return
    const label = this.#o.providerLabel(p)
    this.phase = 'streaming'
    this.gate.open(p.request_id)
    this.reply = { requestId: p.request_id, skill: p.skill, source: 'model', state: 'streaming', code: null, text: '', output: null, provider: label, model: p.model || null, meter: null }
    const extra = { provider: label, model: p.model || null }
    try {
      const summary = await port.run({ request_id: p.request_id, digest: p.digest }, (e) => {
        if (!this.gate.accept(e)) return
        if (e.body.kind === 'delta' && this.reply) this.reply.text += e.body.text
      })
      const meter = summary.record ? meterLine(summary.record) : null
      const out = summary.outcome
      const text = this.reply?.text ?? ''
      if (out.outcome === 'valid' && out.output) {
        this.#final({ requestId: p.request_id, skill: p.skill, source: 'model', state: 'done', code: null, text: '', output: out.output, meter, ...extra })
      } else {
        this.#final(this.#failed(p.request_id, p.skill, 'model', out.code || out.outcome, { meter, text: out.outcome === 'cancelled' ? text : '', ...extra }))
      }
    } catch (e) {
      this.#final(this.#failed(p.request_id, p.skill, 'model', reasonOf(e), extra))
    }
  }

  /** Stops a streaming reply (`tutor_cancel`); the run ends as interrupted. */
  async stop(): Promise<void> {
    const r = this.reply
    if (this.phase !== 'streaming' || !r) return
    await this.#o.port()?.cancel({ request_id: r.requestId }).catch(() => undefined)
  }
}
