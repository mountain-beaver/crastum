// Library screen. Owned by the library screen agent.
import type english from '../en/library'
import type { Translated } from '../types'

export default {
  'library.title': 'Bibliothek',
  'library.subtitle': 'Integrierte Lektionen, importierter Text und deine Notizen.',
  'library.tabs': 'Ansichten der Bibliothek',
  'library.tab.sources': 'Quellen',
  'library.tab.notes': 'Notizen',
  'library.tab.imported': 'Importiert',
  'library.import': 'Text importieren',
  'library.importPdf': 'PDF importieren',
  'library.pdfWeb': 'PDF-Import geht in der Desktop-App. Hier kannst du TXT- und MD-Dateien importieren.',
  'library.preview.pdf': 'PDF · {pages} · {size} · nur Text, keine Bilder',
  'library.preview.pages.one': '{count} Seite',
  'library.preview.pages.other': '{count} Seiten',
  'library.preview.pdfTruncated': 'Die PDF enthält mehr Text, als die Bibliothek speichert: Nur der erste Teil wurde importiert.',
  'library.import.fileLabel': 'TXT- oder MD-Datei zum Importieren',

  'library.notes.empty.title': 'Noch keine Notizen',
  'library.notes.empty.line': 'Notizen, die du in einer Lektion schreibst, werden hier nach Themen gesammelt.',
  'library.notes.empty.action': 'Notiz in der Lektion schreiben',

  'library.imported.empty.title': 'Noch nichts importiert',
  'library.imported.empty.line': 'Hänge eine TXT- oder MD-Datei bis 256 KiB an. Sie bleibt auf diesem Gerät.',
  'library.imported.empty.action': 'Datei wählen',
  'library.imported.fact': '{characters} Zeichen · hinzugefügt {when}',
  'library.imported.privacy': 'Importierter Text liegt als Klartext auf diesem Gerät. Ohne deine Zustimmung wird er nie an ein Modell gesendet.',

  'library.preview.attachTitle': '{name} anhängen?',
  'library.preview.attachLine': 'Vorschau der Datei. Nichts wird gespeichert, bevor du sie anhängst.',
  'library.preview.attach': 'Zur Bibliothek hinzufügen',
  'library.preview.stats': '{characters} Zeichen · {lines} Zeilen',
  'library.preview.truncated': 'Die ersten {shown} Zeichen werden angezeigt.',
  'library.preview.remove': 'Aus der Bibliothek entfernen',
  'library.preview.added': 'Hinzugefügt {when}.',

  'library.error.type': '{name} ist keine TXT- oder MD-Datei. Wähle eine Datei mit der Endung .txt oder .md.',
  'library.error.size': '{name} ist größer als 256 KiB. Wähle eine kleinere Datei.',
  'library.error.unreadable': '{name} ließ sich nicht lesen. Die Datei ist leer oder kein UTF-8-Text.',
  'library.error.duplicate': 'Dieser Text ist schon in deiner Bibliothek. Nichts wurde hinzugefügt.',
  'library.error.full': 'Die Bibliothek fasst bis zu 50 importierte Dateien. Entferne eine, um eine weitere hinzuzufügen.',
  'library.status.attachedUnsaved': '{name} ist nur für diesen Besuch angehängt. Die Datei konnte nicht gespeichert werden.',
  'library.status.attached': '{name} wurde zu deiner Bibliothek hinzugefügt.',
  'library.status.removed': '{name} wurde aus deiner Bibliothek entfernt.',
} as const satisfies Translated<typeof english>
