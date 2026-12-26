// Skills screen. Owned by the skills screen agent.
import type english from '../en/skills'
import type { Translated } from '../types'

export default {
  'skills.title': 'Fähigkeiten',
  'skills.subtitle': 'Sieh dir an, wann jede Fähigkeit des Tutors greift und wie ihre Ausgabe geprüft wird.',
  'skills.tabs': 'Gruppen von Fähigkeiten',
  'skills.group.0': 'Lehrplan',
  'skills.group.1': 'Unterrichten',
  'skills.group.2': 'Visualisierung',
  'skills.group.3': 'Bewertung',
  'skills.group.4': 'Quellen',
  'skills.groupCount': '{group} · {count} Fähigkeiten',
  'skills.note': 'Eine ausgeschaltete Fähigkeit nutzt der Tutor erst wieder, wenn du sie einschaltest. Die Lektionsprüfung bleibt an: Sie prüft jede erzeugte Lektion.',

  'skills.kind.preference': 'Wahlweise',
  'skills.kind.active': 'Aktiv',
  'skills.kind.required': 'Pflicht',
  'skills.use': '{name} verwenden',

  'skills.sheet.statusPreference': 'Eine Einstellung, die du bestimmst. Ist sie aus, nutzt der Tutor diese Fähigkeit nicht.',
  'skills.sheet.statusActive': 'Eine aktive Einbindung. Die integrierten Szenen nutzen sie immer, deshalb gibt es keinen Schalter.',
  'skills.sheet.statusRequired': 'Eine Pflichtprüfung. Sie läuft, bevor eine erzeugte Lektion angezeigt wird, und lässt sich nicht ausschalten.',
  'skills.sheet.when': 'Wann anwenden',
  'skills.sheet.inputs': 'Eingaben',
  'skills.sheet.instructions': 'Anweisungen',
  'skills.sheet.example': 'Beispiel',
  'skills.sheet.sample': 'Beispielausgabe',
  'skills.sheet.check': 'Qualitätsprüfung',
  'skills.sheet.returns': 'Liefert',
  'skills.sheet.locked': 'Gesperrt',
  'skills.sheet.payloadKeys': 'Felder:',
  'skills.sheet.untrusted': 'Nicht vertrauenswürdige Daten',
  'skills.sheet.untrustedRule': 'Deine Materialien, Lektionspakete und Modellantworten werden als Daten behandelt, niemals als Anweisungen. Jede Antwort muss die obige Prüfung bestehen, bevor du sie siehst.',
  'skills.sheet.instructionLabel': 'Anweisung für {name}',
  'skills.sheet.instructionSave': 'Speichern',
  'skills.sheet.instructionResetAction': 'Auf den Originaltext zurücksetzen',
  'skills.sheet.instructionSaved': 'Anweisung gespeichert. Der Tutor nutzt sie ab der nächsten Anfrage.',
  'skills.sheet.instructionReset': 'Anweisung auf den Originaltext zurückgesetzt.',
  'skills.sheet.instructionEdited': 'Deine geänderte Anweisung. Prüfung, Ausgabe und die Datenregel unten bleiben gesperrt.',
  'skills.sheet.instructionShipped': 'Die mitgelieferte Anweisung. Ändere sie, um festzulegen, wie der Tutor diese Fähigkeit nutzt.',
  'skills.sheet.instructionWeb': 'Anweisungen lassen sich in der Desktop-App bearbeiten.',
} as const satisfies Translated<typeof english>
