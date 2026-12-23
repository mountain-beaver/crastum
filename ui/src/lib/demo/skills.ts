// The twenty tutor skills. skills.json is an unchanged copy of reference/skills/registry.json
// (Atlas content, not instructions). Owned by the skills agent.
import data from './skills.json'
import type { Skill } from './types'

export const skills = data as Skill[]

export const SKILL_GROUPS = ['0', '1', '2', '3', '4'] as const

export function skillsInGroup(group: Skill['group']): Skill[] {
  return skills.filter((s) => s.group === group)
}

/**
 * How a skill takes part in the product (D-54), as in the reference: preference = a switch the
 * learner controls; active = a built-in integration that is always in use (the Visuals group
 * renders the built-in scenes); required = an audit that cannot be turned off (the lesson review
 * runs before a generated lesson is shown).
 */
export type SkillKind = 'preference' | 'active' | 'required'

export function skillKind(skill: Skill): SkillKind {
  if (skill.id === 'audit') return 'required'
  if (skill.group === '2') return 'active'
  return 'preference'
}
