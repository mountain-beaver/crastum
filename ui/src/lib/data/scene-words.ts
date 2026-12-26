// The words of a built-in scene in the interface language: the name of the slider, the names of the
// axes and the units. The numbers and the symbols stay as they are.
import type { SceneSpec, TopicId, TopicLesson } from '../demo/types'
import { locale, t } from '../i18n'

function paramName(topic: TopicId): string {
  return topic === 'sine' ? t('lesson.studio.stage.slider') : t(`lesson.scene.param.${topic}`)
}

function words(topic: TopicId, spec: SceneSpec): SceneSpec {
  const named = { ...spec, param: { ...spec.param, name: paramName(topic) } }
  if (topic === 'ohm') {
    const [volt, amp] = [t('lesson.scene.unit.volt'), t('lesson.scene.unit.amp')]
    const axes = { x: `U (${volt})`, y: `I (${amp})` }
    return {
      ...named,
      param: { ...named.param, unit: ` ${volt}` },
      output: { ...spec.output, unit: ` ${amp}` },
      axisNames: axes,
      table: { ...spec.table, columns: [axes.x, axes.y] },
    }
  }
  if (topic === 'binary-search') return { ...named, axisNames: { x: t('lesson.scene.axis.steps'), y: t('lesson.scene.axis.items') } }
  if (topic === 'powers-of-two') return { ...named, axisNames: { x: t('lesson.scene.axis.bits'), y: t('lesson.scene.axis.combinations') } }
  return named
}

export function sceneLesson(topic: TopicId, lesson: TopicLesson): TopicLesson {
  return locale.current === 'en' ? lesson : { ...lesson, scene: words(topic, lesson.scene) }
}
