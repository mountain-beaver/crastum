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

/** Input is everything the model read: new, from the cache and written to it (as the total line counts). */
export function tokensText(r: MeterRecord): string {
  const u = r.usage
  const read = [u?.input_tokens, u?.cache_read_tokens, u?.cache_write_tokens].filter((n) => typeof n === 'number')
  const o = u?.output_tokens
  if (!read.length) return t('tutor.meter.tokensUnknown')
  const input = read.reduce((a, b) => a + b, 0)
  return typeof o === 'number' ? t('tutor.meter.tokens', { input, output: o }) : t('tutor.meter.tokensInput', { input })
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
