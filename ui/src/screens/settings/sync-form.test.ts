import { describe, expect, it } from 'vitest'
import { PortError } from '../../lib/bridge/port'
import { momentText } from '../../lib/format'
import type { SyncConfig, SyncStatus } from '../../lib/bridge/sync'
import { accessProblem, afterTest, codeLine, passphraseProblem, refusalLine, saveProblem, statusView } from './sync-form'

const NOW = Date.UTC(2026, 11, 22, 12, 0)

const config: SyncConfig = {
  configured: true,
  endpoint: 'https://x.r2.cloudflarestorage.com',
  bucket: 'notes',
  region: 'auto',
  remembered: false,
  keyring_available: true,
}

const status = (over: Partial<SyncStatus> = {}): SyncStatus => ({
  state: 'idle',
  code: null,
  last_synced_utc: null,
  waiting_out: 0,
  waiting_in: 0,
  stopped: [],
  ...over,
})

const refused = (reason: string) => new PortError({ code: 'sync', message: 'refused', retryable: false, detail: { reason } })

describe('the sync status row', () => {
  it('offers only a connection while off', () => {
    const v = statusView(status({ state: 'off' }), null, NOW)
    expect(v).toMatchObject({ title: 'Sync is off', run: null, access: 'connect', disconnect: false, primary: 'access' })
  })

  it('keeps Disconnect while the keyring still holds the access of a closed connection', () => {
    const v = statusView(status({ state: 'off' }), { ...config, configured: false, remembered: true }, NOW)
    expect(v).toMatchObject({ tone: 'warning', access: 'connect', disconnect: true })
    expect(v.messages).toEqual([codeLine('keyring_failed')])
  })

  it('says connected before the first run and in sync after it', () => {
    expect(statusView(status(), config, NOW)).toMatchObject({ title: 'Connected', details: ['Bucket notes'] })
    const v = statusView(status({ last_synced_utc: NOW - 120_000, waiting_out: 1, waiting_in: 2 }), config, NOW)
    expect(v).toMatchObject({ title: 'In sync with your bucket', tone: 'good', run: 'now', access: 'edit', disconnect: true })
    expect(v.details).toEqual([
      `Last synced: ${momentText(new Date(NOW - 120_000), new Date(NOW))}`,
      'Bucket notes',
      '1 change to send.',
      '2 received changes wait for a newer Crastum or another computer.',
    ])
  })

  it('names the computers it stopped reading, with the reason of the first', () => {
    const stopped = [
      { device: 'a', code: 'missing_object' },
      { device: 'b', code: 'newer_format' },
    ]
    const v = statusView(status({ stopped }), config, NOW)
    expect(v.tone).toBe('warning')
    expect(v.messages).toEqual(['The changes of 2 computers cannot be read further: A part of the data is missing in the bucket.'])
  })

  it('states the reason of waiting and of attention', () => {
    expect(statusView(status({ state: 'waiting', code: 'offline' }), config, NOW)).toMatchObject({ run: 'now', access: 'edit', messages: [codeLine('offline')] })
    expect(statusView(status({ state: 'attention', code: 'access_denied' }), config, NOW)).toMatchObject({ run: 'now', access: 'reconnect', primary: null })
    expect(statusView(status({ state: 'attention', code: 'needs_credentials' }), config, NOW)).toMatchObject({ run: null, access: 'reconnect', primary: 'access' })
  })

  it('continues or disconnects after a restore', () => {
    const v = statusView(status({ state: 'paused_restore' }), config, NOW)
    expect(v).toMatchObject({ run: 'continue', access: null, disconnect: true, primary: 'run' })
  })

  it('asks for the access before it continues after a restore', () => {
    const v = statusView(status({ state: 'paused_restore', code: 'needs_credentials' }), config, NOW)
    expect(v).toMatchObject({ run: null, access: 'reconnect', disconnect: true, primary: 'access' })
    expect(v.messages).toContain(codeLine('needs_credentials'))
  })

  it('does not say in sync while a computer cannot be read', () => {
    const stopped = [{ device: 'a', code: 'corrupt_object' }]
    expect(statusView(status({ stopped, last_synced_utc: NOW }), config, NOW).title).toBe('Partly in sync')
  })

  it('never shows a code it has no words for', () => {
    expect(codeLine('brand_new_code')).toBe(codeLine('unexpected'))
    expect(codeLine(null)).toBe(codeLine('unexpected'))
    expect(codeLine('toString')).toBe(codeLine('unexpected'))
  })
})

describe('the sync form', () => {
  it('points at the first empty field, and lets the region be empty', () => {
    const full = { endpoint: 'https://e.example', bucket: 'b', region: '', access_key_id: 'id', secret_access_key: 's' }
    expect(accessProblem(full)).toBeNull()
    expect(accessProblem({ ...full, secret_access_key: ' ' })).toEqual({ field: 'secret_access_key', line: 'Fill in this field.' })
    expect(accessProblem({ ...full, bucket: '', access_key_id: '' })?.field).toBe('bucket')
  })

  it('goes to the passphrase only with a usable bucket', () => {
    expect(afterTest({ code: null, vault: 'present' })).toEqual({ step: 'passphrase', vault: 'present' })
    for (const [code, field] of [
      ['invalid_endpoint', 'endpoint'],
      ['bucket_missing', 'bucket'],
      ['invalid_region', 'region'],
      ['access_denied', 'access_key_id'],
      ['offline', null],
    ] as const)
      expect(afterTest({ code, vault: 'none' })).toEqual({ step: 'access', problem: { field, line: codeLine(code) } })
  })

  it('asks a new passphrase of ten characters, twice', () => {
    expect(passphraseProblem('none', '', '')?.field).toBe('passphrase')
    expect(passphraseProblem('none', ' '.repeat(12), ' '.repeat(12))?.field).toBe('passphrase')
    expect(passphraseProblem('none', 'ninechars', 'ninechars')?.line).toBe('Use at least 10 characters.')
    // Nine characters of two UTF-16 units each are nine, as on the host.
    expect(passphraseProblem('none', '\u{1F600}'.repeat(9), '\u{1F600}'.repeat(9))?.field).toBe('passphrase')
    expect(passphraseProblem('none', 'ten chars!', 'ten chars?')?.field).toBe('repeat')
    expect(passphraseProblem('none', 'ten chars!', 'ten chars!')).toBeNull()
  })

  it('leaves an existing passphrase to the vault, but sends nothing empty', () => {
    expect(passphraseProblem('present', '   ', '')).toEqual({ field: 'passphrase', line: 'Enter the passphrase' })
    expect(passphraseProblem('present', 'short', '')).toBeNull()
  })

  it('puts a refused connection where it can be fixed', () => {
    expect(saveProblem(refused('wrong_passphrase'))).toEqual({ field: 'passphrase', line: codeLine('wrong_passphrase') })
    expect(saveProblem(refused('short_passphrase')).line).toBe('Use at least 10 characters.')
    expect(saveProblem(refused('empty_passphrase')).field).toBe('passphrase')
    expect(saveProblem(refused('offline'))).toEqual({ field: null, line: codeLine('offline') })
  })

  it('speaks for a failure that is not a sync refusal', () => {
    const line = refusalLine(new PortError({ code: 'busy', message: 'db', retryable: true }))
    expect(line).not.toBe(codeLine('unexpected'))
    expect(line).not.toContain('db')
  })
})
