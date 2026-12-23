// Presentation of the built-in topics (titles, the opening of each conversation, the
// explorer scenes), plan tracks, the lab and the skills catalogue. Screens reach it through
// lib/bridge/content.ts. Tasks, answers and grading are not here: they come from the packs
// through atlas-core.
export * from './types'
export { lab } from './lab'
export type { LabContent, LabRange } from './lab'
export * from './plan'
export { SKILL_GROUPS, skills, skillsInGroup, skillKind, type SkillKind } from './skills'
export { MAX_QUESTION_TITLE, MAX_TITLE, cleanTitle, titleFrom } from './learner'
export { mySubject, subjects } from './subjects'
export { lessons, sceneState, topicById, topics } from './topics'
