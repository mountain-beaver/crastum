// Which preference skills the learner turned off, stored with the learner's preferences
// (`skills_off`); everything is on by default. The tutor honours it: the desktop host and the
// web demo's local tutor both refuse a skill that is off (`skill_off`). The audit skill is
// locked on and has no switch.
import { data } from '../../lib/data/app.svelte'

class SkillPrefs {
  readonly off: string[] = $derived(data.prefs.skills_off)

  enabled(id: string): boolean {
    return !this.off.includes(id)
  }

  set(id: string, on: boolean) {
    if (id === 'audit') return
    const off = on ? this.off.filter((x) => x !== id) : [...this.off.filter((x) => x !== id), id]
    void data.setPrefs({ skills_off: off })
  }
}

export const skillPrefs = new SkillPrefs()
