import type { Subject } from '../lib/bridge/places'
import type { IconName } from '../lib/icons/icons'

export const PLACE_ICON: Record<Subject, IconName> = {
  languages: 'messages-square', mathematics: 'sigma', physics: 'orbit', computing: 'code-xml', ai: 'brain',
  chemistry: 'flask-conical', biology: 'activity', history: 'book-open', economics: 'chart-spline', other: 'shapes',
}
