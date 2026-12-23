import { t } from '../i18n'
import type { Subject } from './types'

/** Read at the moment of use, so the names follow a switch of the language. */
export const subjects: Subject[] = [
  {
    id: 'math',
    get name() {
      return t('shell.subject.math')
    },
  },
  {
    id: 'physics',
    get name() {
      return t('shell.subject.physics')
    },
  },
  {
    id: 'cs',
    get name() {
      return t('shell.subject.cs')
    },
  },
]

/** Group of the learner's own topics (D-61); not a catalogue subject. The port names it (i18n). */
export const mySubject: Subject = { id: 'mine', name: '' }
