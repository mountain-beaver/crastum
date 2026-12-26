// Web adapter of the tutor port: the offline demo has the deterministic local tutor only,
// through the atlas-web bindings `tutorLocal` and `tutorSkills` (crates/web/src/tutor.rs).
// The request context is built by the core from the stored session snapshot, never by the
// page. Every model feature (settings, runs, drafts, generated packs, PDF import)
// is refused with `unavailable`: models work in the desktop app.
import { PortError } from './port'
import { unavailable, type AskReply, type SkillInfo, type TutorPort } from './tutor'

/** The atlas-web tutor functions (JSON text in, `{ok}`/`{err}` text out). */
export interface TutorBindings {
  tutorLocal?(req: string): string
  tutorSkills?(): string
}

/** What the web store knows about a session: its pack and the core snapshot it keeps. */
export interface SessionRef {
  pack_id: string
  snapshot: string
}

export interface WebTutorOptions {
  core: TutorBindings
  /** The stored session of this ID, or null. */
  session: (id: string) => SessionRef | null
  /** Skills the learner turned off (preferences.skills_off). */
  skillsOff: () => readonly string[]
}

/** The audit skill cannot be turned off (it checks generated lessons). */
export const LOCKED_ON = ['audit']

function parse<T>(text: string): T {
  const out = JSON.parse(text) as { ok?: T; err?: { code: string; message: string; retryable: boolean; detail?: unknown } }
  if (out && typeof out === 'object' && 'err' in out && out.err) throw new PortError(out.err)
  if (out && typeof out === 'object' && 'ok' in out) return out.ok as T
  return out as T
}

export function createWebTutor(opts: WebTutorOptions): TutorPort {
  const { core } = opts
  const refuse = (what: string) => async (): Promise<never> => {
    throw unavailable(what)
  }

  async function ask(r: Parameters<TutorPort['ask']>[0]): Promise<AskReply> {
    if (opts.skillsOff().includes(r.skill) && !LOCKED_ON.includes(r.skill)) return { route: 'unavailable', code: 'skill_off' }
    if (!core.tutorLocal) return { route: 'unavailable', code: 'local_unavailable' }
    const s = r.session_id ? opts.session(r.session_id) : null
    // The web demo never sends anything: the core answers here or says why it cannot.
    return parse<AskReply>(
      core.tutorLocal(JSON.stringify({ skill: r.skill, pack_id: s?.pack_id ?? null, session: s?.snapshot ?? null, learner_text: r.learner_text })),
    )
  }

  async function skillsGet(): Promise<SkillInfo[]> {
    if (!core.tutorSkills) throw unavailable('the skill list')
    const off = opts.skillsOff()
    return parse<SkillInfo[]>(core.tutorSkills()).map((s) => {
      const locked = s.locked_on || LOCKED_ON.includes(s.id)
      return { ...s, locked_on: locked, enabled: locked || !off.includes(s.id), instruction: s.shipped_instruction ?? s.instruction, overridden: false }
    })
  }

  return {
    host: 'web',
    configGet: refuse('model settings'),
    providerSave: refuse('model settings'),
    providerRemove: refuse('model settings'),
    keySet: refuse('model settings'),
    keyClear: refuse('model settings'),
    keyringSet: refuse('model settings'),
    claudeReadySet: refuse('model settings'),
    slotsSet: refuse('model settings'),
    activeSet: refuse('model settings'),
    modelSet: refuse('model settings'),
    detectLocal: refuse('model settings'),
    connectFound: refuse('model settings'),
    subscriptions: refuse('model settings'),
    test: refuse('model settings'),
    skillsGet,
    instructionSet: refuse('editing instructions'),
    ask,
    // Nothing is ever prepared or running in the web demo: there is nothing to cancel.
    cancel: async () => undefined,
    // Free chat needs a model: the page shows how to get one.
    chatSend: async () => ({ route: 'unavailable', code: 'needs_model' }),
    chatReady: async () => undefined,
    chatRedraw: async () => ({ status: 'failed', code: 'needs_model' }),
    chatCancel: async () => undefined,
    practiceFromThread: async () => ({ route: 'unavailable', code: 'needs_model' }),
    practiceGrade: async () => ({ route: 'unavailable', code: 'needs_model' }),
    practiceBegin: refuse('a practice'),
    programPick: refuse('model settings'),
    openLink: refuse('opening a link'),
    meterGet: refuse('the cost meter'),
    draftAsk: async () => ({ route: 'unavailable', code: 'needs_model' }),
    generatedSave: refuse('a generated lesson'),
    generatedDiscard: refuse('a generated lesson'),
    generatedList: async () => [],
    generatedClear: refuse('a generated lesson'),
    pdfImport: refuse('PDF import'),
  }
}
