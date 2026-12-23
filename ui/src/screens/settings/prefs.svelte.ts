// Interface preferences: graph grid and lesson mode, stored with the learner's data through
// the content port (preferences_update). The theme has its own store (first paint reads it).
import { data } from '../../lib/data/app.svelte'

export type LessonMode = 'guided' | 'solo'

class Prefs {
  readonly grid: boolean = $derived(data.prefs.grid)
  readonly mode: LessonMode = $derived(data.prefs.mode)

  setGrid(on: boolean) {
    void data.setPrefs({ grid: on })
  }

  setMode(mode: LessonMode) {
    void data.setPrefs({ mode })
  }
}

export const prefs = new Prefs()
