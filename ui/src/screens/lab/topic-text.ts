import { t } from '../../lib/i18n'
import type { Topic } from '../../lib/demo'
import type { ModelId } from './strip'

export function topicText(id: ModelId) {
  return { title: t(`lab.name.${id}`), description: t(`lab.description.${id}`) }
}

export function localizedTopic(topic: Topic): Topic {
  return { ...topic, title: topicText(topic.id).title, sceneTitle: t(`lab.scene.${topic.id}`) }
}
