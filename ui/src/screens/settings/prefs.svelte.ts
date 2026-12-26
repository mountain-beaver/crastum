// Interface preferences: graph grid and lesson mode, stored with the learner's data through
// the content port (preferences_update). The theme has its own store (first paint reads it), and
// so do the colours of meaning, which belong to this device.
import { data } from '../../lib/data/app.svelte'
import { meaningColours } from '../../lib/ui/meaning-colours.svelte'

export type LessonMode = 'guided' | 'solo'

class Prefs {
  readonly grid: boolean = $derived(data.prefs.grid)
  readonly mode: LessonMode = $derived(data.prefs.mode)
  readonly meaningColours: boolean = $derived(meaningColours.on)

  /** Returns false when the choice could not be saved. */
  setMeaningColours(on: boolean): boolean {
    return meaningColours.set(on)
  }

  setGrid(on: boolean) {
    void data.setPrefs({ grid: on })
  }

  setMode(mode: LessonMode) {
    void data.setPrefs({ mode })
  }
}

export const prefs = new Prefs()
