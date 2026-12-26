// Claude Code and Codex connect themselves when they are installed and signed in (D-130). The host
// decides and saves; the window asks it at the start, when the learner comes back from another
// window (perhaps from a terminal with a sign-in) and every few minutes while it is seen.
import type { ConnectFound, ProgramState, ProviderKind, ProviderView, TutorPort } from '../bridge/tutor'
import { locale, t } from '../i18n'
import { toast } from '../ui/toast.svelte'
import { subscriptions } from './subscriptions.svelte'
import { tutor, type ModelStatus } from './tutor.svelte'
import { kindName } from './tutor-text'

/** How old an answer may get while the window is seen. */
export const EVERY_MS = 5 * 60_000
/** Coming back while a program waits for its sign-in: asked again at once, but not in a row. */
export const SOON_MS = 3_000

export interface AutoDeps {
  port(): Pick<TutorPort, 'connectFound'> | null
  providers(): readonly ProviderView[]
  statusOf(p: ProviderView): ModelStatus
  refresh(): Promise<unknown>
  tested(id: string, code: string): void
  /** Says which programs were connected. */
  say(kinds: ProviderKind[]): void
  now(): number
}

export class AutoConnect {
  /** What the host found out about each program; empty before the first answer. */
  programs: readonly ProgramState[] = $state.raw([])
  /** The first look is over (or failed): nothing more connects itself for now. */
  looked = $state(false)
  #asked = -Infinity
  #running: Promise<void> | null = null

  constructor(private deps: AutoDeps) {}

  /** Asks now and from here on. Returns the end of it. */
  start(target: Window = window): () => void {
    const back = () => {
      if (target.document.visibilityState !== 'visible') return
      const waits = this.programs.some((p) => p.code === 'cli_not_authenticated')
      if (this.deps.now() - this.#asked >= (waits ? SOON_MS : EVERY_MS)) void this.look()
    }
    target.addEventListener('focus', back)
    target.document.addEventListener('visibilitychange', back)
    const timer = setInterval(back, EVERY_MS)
    void this.look()
    return () => {
      target.removeEventListener('focus', back)
      target.document.removeEventListener('visibilitychange', back)
      clearInterval(timer)
    }
  }

  /** One look at the programs; calls that come meanwhile wait for the same one. */
  look(): Promise<void> {
    this.#running ??= this.#look().finally(() => (this.#running = null))
    return this.#running
  }

  program(kind: ProviderKind): ProgramState | undefined {
    return this.programs.find((p) => p.kind === kind)
  }

  async #look() {
    this.#asked = this.deps.now()
    let found: ConnectFound | null = null
    try {
      found = (await this.deps.port()?.connectFound()) ?? null
      if (found?.connected.length) await this.deps.refresh()
    } catch {
      // Not an error of the learner's: connecting by hand in AI & Tutor says what is wrong.
    }
    if (found) {
      this.programs = found.programs
      this.#mark(found.programs)
      const made = found.connected
      if (made.length) this.deps.say(this.deps.providers().filter((p) => made.includes(p.id)).map((p) => p.kind))
    }
    this.looked = true
  }

  /** A connected program that is signed out says so before the first question, and stops saying
      so after the sign-in. A failure of another kind stays: this look does not disprove it. */
  #mark(programs: readonly ProgramState[]) {
    for (const p of this.deps.providers()) {
      const code = programs.find((x) => x.kind === p.kind)?.code
      if (p.has_key) continue // The key replaces the program's own sign-in.
      const out = this.deps.statusOf(p) === 'signIn'
      if ((code === 'cli_not_authenticated' && !out) || (code === 'ok' && out)) this.deps.tested(p.id, code)
    }
  }
}

export const auto = new AutoConnect({
  port: () => tutor.port,
  providers: () => tutor.config?.providers ?? [],
  statusOf: (p) => tutor.statusOf(p),
  refresh: () => tutor.refreshConfig(),
  tested: (id, code) => tutor.noteTest(id, code),
  say: (kinds) => {
    toast.show(t('tutor.auto.connected', { names: new Intl.ListFormat(locale.tag, { type: 'conjunction' }).format(kinds.map(kindName)) }))
    void subscriptions.refresh(true)
  },
  now: () => Date.now(),
})
