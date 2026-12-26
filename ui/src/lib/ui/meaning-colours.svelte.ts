// "Colours of meaning" (D-117): an appearance preference of this device, on unless turned off. Kept
// in browser storage beside the theme.
import { demoStorage } from '../demo/storage'

const KEY = 'meaningColours'

class MeaningColours {
  on: boolean = $state(demoStorage.get(KEY) !== 'off')

  constructor() {
    if (typeof window === 'undefined') return
    // Another window changed the setting.
    window.addEventListener('storage', (e) => {
      if (e.key === `atlas.demo.${KEY}`) this.on = e.newValue !== 'off'
    })
  }

  /** Sets and saves the preference. Returns false when it could not be saved. */
  set(on: boolean): boolean {
    this.on = on
    return demoStorage.set(KEY, on ? 'on' : 'off')
  }
}

export const meaningColours = new MeaningColours()
