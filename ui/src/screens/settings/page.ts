// Moving inside the Settings page: to another section, and to one row of it.
import { tick } from 'svelte'
import { router } from '../../lib/router/router.svelte'

const heading = () => document.querySelector<HTMLElement>('#settings-main h1[data-page-heading]')

/** A control that leaves with the change hands its focus to the new heading. */
export async function openSection(tab: string) {
  router.setSection(tab)
  await tick()
  heading()?.focus({ preventScroll: true })
}

const later = (ms: number) => new Promise((done) => setTimeout(done, ms))

const FLASH_MS = 1600
/** A row can arrive with the settings of the host. */
const WAIT_MS = 2000
const STEP_MS = 50

/** Scrolls to the row marked `id`, opens what folds it away, focuses and highlights it. */
export async function reveal(id: string) {
  await tick()
  let row: HTMLElement | null = null
  for (let waited = 0; !row && waited <= WAIT_MS; waited += STEP_MS) {
    row = document.querySelector<HTMLElement>(`#settings-main [data-setting="${id}"]`)
    if (!row) await later(STEP_MS)
  }
  const main = document.getElementById('settings-main')
  if (!row || !main) return heading()?.focus({ preventScroll: true })
  const folded = row.closest('details:not([open])')
  if (folded) {
    folded.setAttribute('open', '')
    await later(300)
  }
  row.tabIndex = -1
  row.focus({ preventScroll: true })
  // Only the page scrolls: scrollIntoView would also move the clipped frame around it.
  const box = row.getBoundingClientRect()
  const view = main.getBoundingClientRect()
  main.scrollTop += box.top - view.top - Math.max(16, (view.height - box.height) / 3)
  row.dataset.flash = ''
  setTimeout(() => delete row.dataset.flash, FLASH_MS)
}
