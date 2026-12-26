// Library screen. Owned by the library screen agent.
import type english from '../en/library'
import type { Translated } from '../types'

export default {
  'library.title': 'Biblioteca',
  'library.subtitle': 'Lecciones integradas, texto importado y tus notas.',
  'library.tabs': 'Vistas de la biblioteca',
  'library.tab.sources': 'Fuentes',
  'library.tab.notes': 'Notas',
  'library.tab.imported': 'Importado',
  'library.import': 'Importar texto',
  'library.importPdf': 'Importar PDF',
  'library.pdfWeb': 'La importación de PDF funciona en la app de escritorio. Aquí puedes importar archivos TXT y MD.',
  'library.preview.pdf': 'PDF · {pages} · {size} · solo texto, sin imágenes',
  'library.preview.pages.one': '{count} página',
  'library.preview.pages.other': '{count} páginas',
  'library.preview.pdfTruncated': 'El PDF tiene más texto del que guarda la biblioteca: solo se importó la primera parte.',
  'library.import.fileLabel': 'Archivo TXT o MD para importar',

  'library.notes.empty.title': 'Aún no hay notas',
  'library.notes.empty.line': 'Las notas que escribes en una lección se reúnen aquí por tema.',
  'library.notes.empty.action': 'Escribir una nota en la lección',

  'library.imported.empty.title': 'Aún no has importado nada',
  'library.imported.empty.line': 'Adjunta un archivo TXT o MD de hasta 256 KiB. Se queda en este dispositivo.',
  'library.imported.empty.action': 'Elegir un archivo',
  'library.imported.fact': '{characters} caracteres · añadido {when}',
  'library.imported.privacy': 'El texto importado es texto plano en este dispositivo. Nunca se envía a un modelo sin tu consentimiento.',

  'library.preview.attachTitle': '¿Adjuntar {name}?',
  'library.preview.attachLine': 'Vista previa del archivo. No se guarda nada hasta que lo adjuntes.',
  'library.preview.attach': 'Adjuntar a la biblioteca',
  'library.preview.stats': '{characters} caracteres · {lines} líneas',
  'library.preview.truncated': 'Se muestran los primeros {shown} caracteres.',
  'library.preview.remove': 'Quitar de la biblioteca',
  'library.preview.added': 'Añadido {when}.',

  'library.error.type': '{name} no es un archivo TXT ni MD. Elige un archivo que termine en .txt o .md.',
  'library.error.size': '{name} supera los 256 KiB. Elige un archivo más pequeño.',
  'library.error.unreadable': 'No se pudo leer {name}. El archivo está vacío o no es texto UTF-8.',
  'library.error.duplicate': 'Ese texto ya está en tu biblioteca. No se añadió nada.',
  'library.error.full': 'La biblioteca admite hasta 50 archivos importados. Quita uno para añadir otro.',
  'library.status.attachedUnsaved': '{name} está adjunto solo para esta visita. No se pudo guardar.',
  'library.status.attached': '{name} se adjuntó a tu biblioteca.',
  'library.status.removed': '{name} se quitó de tu biblioteca.',
} satisfies Translated<typeof english>
