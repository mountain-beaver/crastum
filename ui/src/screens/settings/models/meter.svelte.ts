// The cost meter: reading it (with a reason when that fails) and the text of one request.
import { reasonOf, type MeterRecord, type MeterView, type TutorPort } from '../../../lib/bridge/tutor'
import { usdText } from '../../../lib/data/tutor-text'
import { t } from '../../../lib/i18n'

export function costKind(r: MeterRecord): 'usd' | 'local' | 'unknown' {
  return r.cost?.kind === 'estimated' ? 'usd' : r.cost?.kind === 'local' ? 'local' : 'unknown'
}

export function costText(r: MeterRecord): string {
  if (r.cost?.kind === 'estimated') return `$${usdText(r.cost.usd)}`
  if (r.cost?.kind === 'local') return t('tutor.meter.local')
  return t('tutor.meter.unknown')
}

export function tokensText(r: MeterRecord): string {
  const i = r.usage?.input_tokens
  const o = r.usage?.output_tokens
  return typeof i === 'number' && typeof o === 'number'
    ? t('tutor.meter.tokens', { input: i, output: o })
    : t('tutor.meter.tokensUnknown')
}

export class Meter {
  view: MeterView | null = $state.raw(null)
  /** The reason code of a failed read. */
  failed: string | null = $state(null)

  async read(port: TutorPort | null): Promise<void> {
    if (port?.host !== 'native') return
    try {
      this.view = await port.meterGet()
      this.failed = null
    } catch (e) {
      this.failed = reasonOf(e)
    }
  }
}
