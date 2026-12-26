// Brazilian Portuguese catalog, file for file with en/. `../parity.test.ts` checks keys and
// placeholders; the types check the keys at build time.
import common from './common'
import course from './course'
import lab from './lab'
import lesson from './lesson'
import library from './library'
import plan from './plan'
import practice from './practice'
import settings from './settings'
import shell from './shell'
import skills from './skills'
import tutor from './tutor'

export const ptBR: Readonly<Record<string, string>> = {
  ...common,
  ...shell,
  ...lesson,
  ...course,
  ...plan,
  ...practice,
  ...lab,
  ...library,
  ...skills,
  ...settings,
  ...tutor,
}
