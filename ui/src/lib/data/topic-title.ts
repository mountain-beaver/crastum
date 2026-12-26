// The name of a topic as the interface shows it: a built-in lesson in the interface language
// (the same names as the lab), a topic of the learner in their own words.
import { topicById, topics } from '../demo'
import { t } from '../i18n'

export function topicTitle(topic: string | null | undefined, title = ''): string {
  const builtin = topic ? topicById(topic) : undefined
  return builtin ? t(`lab.name.${builtin.id}`) : title
}

/** For a title that comes without its topic id (a skill row): a built-in lesson's name is translated. */
export function knownTitle(title: string): string {
  return topicTitle(topics.find((tp) => tp.title === title)?.id, title)
}
