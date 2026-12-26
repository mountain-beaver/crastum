// "Move to…": every subject and every folder a topic can go to, without the place it is in.
import { SUBJECTS, type Subject } from '../lib/bridge/places'
import { places } from '../lib/data/places.svelte'
import { t } from '../lib/i18n'

export function moveTargets(move: (subject: Subject, folder: string | null) => void, current?: { subject: string; folder_id?: string | null }) {
  const here = (subject: Subject, folder: string | null) => current?.subject === subject && (current.folder_id ?? null) === folder
  return SUBJECTS.flatMap((subject) => {
    const name = t(`shell.place.${subject}`)
    return [{ id: null as string | null, name }, ...places.folders.filter((f) => f.subject === subject).map((f) => ({ id: f.id, name: `${name} / ${f.name}` }))]
      .filter((target) => !here(subject, target.id))
      .map((target) => ({
        id: target.id ? `move-folder-${target.id}` : `move-${subject}`,
        label: target.name,
        run: () => move(subject, target.id),
      }))
  })
}
