// English catalog, split per area (D-07). Each area file belongs to the agent that owns the
// area; keys carry the area prefix (common.ts also holds app., action., error. and time.).
// src/lint/catalog.test.ts fails on collisions, missing prefixes and empty messages.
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

export const areaCatalogs = { common, shell, lesson, course, plan, practice, lab, library, skills, settings, tutor } as const

export type Area = keyof typeof areaCatalogs
export const AREAS = Object.keys(areaCatalogs) as Area[]

export const en = {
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
} as const

export type Catalog = typeof en
