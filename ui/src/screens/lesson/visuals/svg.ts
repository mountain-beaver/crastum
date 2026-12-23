// Second, independent check of an SVG before it is put into the page. The host already
// sanitized it once, but a diagram reaches the page as text from a model and a stored lesson:
// this module parses it, runs DOMPurify, and then rebuilds the drawing from its own allowlist,
// the same allowlist as crates/tutor/src/chat/svg.rs. Anything not named there is dropped.
import DOMPurify from 'dompurify'

const SVG_NS = 'http://www.w3.org/2000/svg'
const MAX_BYTES = 64 * 1024
const MAX_COORD = 1e6
/** Deepest nesting kept, as in the host; it also bounds the recursion below. */
const MAX_DEPTH = 24

/** Elements kept below the root, and which of them draw something. */
const TAGS = new Set(['g', 'defs', 'marker', 'path', 'circle', 'ellipse', 'rect', 'line', 'polyline', 'polygon', 'text', 'tspan'])
const DRAWING = new Set(['path', 'circle', 'ellipse', 'rect', 'line', 'polyline', 'polygon', 'text'])

/** The host's names: up to 40 characters after its own prefix of 11. */
const ID_RE = /^[A-Za-z][\w-]{0,60}$/
const MARKER_REF_RE = /^url\(#([A-Za-z][\w-]{0,60})\)$/

type Form = 'length' | 'lengths' | 'path' | 'transform' | 'color' | 'font' | 'id' | 'markerRef' | readonly string[]

const TRANSFORMS = ['translate', 'scale', 'rotate', 'skewX', 'skewY', 'matrix'] as const
const COLORS_FUNCS = ['rgb', 'rgba', 'hsl', 'hsla'] as const

const ATTRIBUTES: ReadonlyArray<readonly [string, Form]> = [
  ['x', 'lengths'],
  ['y', 'lengths'],
  ['dx', 'lengths'],
  ['dy', 'lengths'],
  ['x1', 'length'],
  ['y1', 'length'],
  ['x2', 'length'],
  ['y2', 'length'],
  ['cx', 'length'],
  ['cy', 'length'],
  ['r', 'length'],
  ['rx', 'length'],
  ['ry', 'length'],
  ['width', 'length'],
  ['height', 'length'],
  ['d', 'path'],
  ['points', 'lengths'],
  ['transform', 'transform'],
  ['fill', 'color'],
  ['stroke', 'color'],
  ['fill-opacity', 'length'],
  ['stroke-opacity', 'length'],
  ['opacity', 'length'],
  ['fill-rule', ['nonzero', 'evenodd']],
  ['stroke-width', 'length'],
  ['stroke-dasharray', 'lengths'],
  ['stroke-dashoffset', 'length'],
  ['stroke-linecap', ['butt', 'round', 'square']],
  ['stroke-linejoin', ['miter', 'round', 'bevel']],
  ['font-size', 'length'],
  ['font-family', 'font'],
  ['font-weight', ['normal', 'bold', 'bolder', 'lighter', '100', '200', '300', '400', '500', '600', '700', '800', '900']],
  ['font-style', ['normal', 'italic', 'oblique']],
  ['text-anchor', ['start', 'middle', 'end']],
  [
    'dominant-baseline',
    ['auto', 'middle', 'central', 'hanging', 'alphabetic', 'mathematical', 'text-before-edge', 'text-after-edge'],
  ],
  ['marker-start', 'markerRef'],
  ['marker-end', 'markerRef'],
]

/** Attributes of a marker in addition to the common ones. */
const MARKER_ATTRIBUTES: ReadonlyArray<readonly [string, Form]> = [
  ['id', 'id'],
  ['viewBox', 'lengths'],
  ['refX', 'length'],
  ['refY', 'length'],
  ['markerWidth', 'length'],
  ['markerHeight', 'length'],
  ['markerUnits', ['strokeWidth', 'userSpaceOnUse']],
  ['orient', ['auto', 'auto-start-reverse']],
]

interface Entry {
  name: string
  form: Form
}

const commonAttrs = new Map<string, Entry>()
for (const [name, form] of ATTRIBUTES) commonAttrs.set(name.toLowerCase(), { name, form })
const markerAttrs = new Map<string, Entry>()
for (const [name, form] of MARKER_ATTRIBUTES) markerAttrs.set(name.toLowerCase(), { name, form })

/** One number with an optional unit, as in svg.rs. */
function length(s: string): number | null {
  let digits = s
  for (const unit of ['px', 'em', 'pt', '%']) {
    if (digits.endsWith(unit)) {
      digits = digits.slice(0, -unit.length)
      break
    }
  }
  if (!digits || !/^[0-9+\-.eE]+$/.test(digits)) return null
  const n = Number(digits)
  return Number.isFinite(n) ? n : null
}

/** Numbers with units, separated by white space or commas. */
function lengths(s: string): number[] | null {
  const parts = s.split(/[ \n\t\r,]+/).filter((p) => p.length > 0)
  if (parts.length === 0) return null
  const out: number[] = []
  for (const p of parts) {
    const n = length(p)
    if (n === null) return null
    out.push(n)
  }
  return out
}

function isPath(s: string): boolean {
  const t = s.trimStart()
  if (!t.startsWith('M') && !t.startsWith('m')) return false
  return /^[0-9MmLlHhVvCcSsQqTtAaZz+\-.,eE \n\t\r]*$/.test(s)
}

/** `name(args)` with one of names; returns what follows it, or null. */
function call(s: string, names: readonly string[]): string | null {
  const open = s.indexOf('(')
  if (open < 0) return null
  const close = s.indexOf(')', open + 1)
  if (close < 0) return null
  if (!names.includes(s.slice(0, open).trim())) return null
  if (lengths(s.slice(open + 1, close)) === null) return null
  return s.slice(close + 1)
}

function isTransform(s: string): boolean {
  let rest = s.trim()
  if (!rest) return false
  while (rest) {
    const after = call(rest, TRANSFORMS)
    if (after === null) return false
    rest = after.replace(/^[ ,\n\t\r]+/, '')
  }
  return true
}

function isColor(s: string): boolean {
  if (s.startsWith('#')) {
    const hex = s.slice(1)
    return (hex.length === 3 || hex.length === 4 || hex.length === 6 || hex.length === 8) && /^[0-9a-fA-F]+$/.test(hex)
  }
  if (s.length > 0 && s.length <= 24 && /^[A-Za-z]+$/.test(s)) return true
  const after = call(s, COLORS_FUNCS)
  return after === ''
}

function isFont(s: string): boolean {
  return s.length > 0 && s.length <= 100 && /^[A-Za-z0-9 ,-]+$/.test(s)
}

function checkForm(form: Form, raw: string, prefix: string, markers: Set<string>): string | null {
  const v = raw.trim()
  if (typeof form !== 'string') return form.includes(v) ? v : null
  switch (form) {
    case 'length':
      return length(v) === null ? null : v
    case 'lengths':
      return lengths(v) === null ? null : v
    case 'path':
      return isPath(v) ? v : null
    case 'transform':
      return isTransform(v) ? v : null
    case 'color':
      return isColor(v) ? v : null
    case 'font':
      return isFont(v) ? v : null
    case 'id':
      return ID_RE.test(v) ? prefix + v : null
    case 'markerRef': {
      const m = MARKER_REF_RE.exec(v)
      return m && markers.has(m[1]) ? `url(#${prefix}${m[1]})` : null
    }
  }
}

function attrValue(el: Element, name: string): string | null {
  const lower = name.toLowerCase()
  for (const a of Array.from(el.attributes)) if (a.name.toLowerCase() === lower) return a.value
  return null
}

/** The root's viewBox, or one built from its width and height; both removed from the output. */
function readViewBox(root: Element): [number, number, number, number] | null {
  const raw = attrValue(root, 'viewBox')
  let box: number[] | null
  if (raw !== null) {
    box = lengths(raw.trim())
    if (!box || box.length !== 4) return null
  } else {
    const w = attrValue(root, 'width')
    const h = attrValue(root, 'height')
    if (w === null || h === null) return null
    const wn = length(w.trim())
    const hn = length(h.trim())
    if (wn === null || hn === null) return null
    box = [0, 0, wn, hn]
  }
  const [x, y, w, h] = box
  if (!box.every(Number.isFinite) || !box.every((v) => Math.abs(v) <= MAX_COORD)) return null
  if (!(w > 0) || !(h > 0)) return null
  return [x, y, w, h]
}

/** Marker names in kept subtrees, before the prefix is put on them. */
function collectMarkers(el: Element, out: Set<string>, depth = 1): void {
  if (depth >= MAX_DEPTH) return
  for (const child of Array.from(el.children)) {
    if (child.namespaceURI !== SVG_NS) continue
    const tag = child.localName.toLowerCase()
    if (!TAGS.has(tag)) continue
    if (tag === 'marker') {
      const raw = attrValue(child, 'id')?.trim()
      if (raw && ID_RE.test(raw)) out.add(raw)
    }
    collectMarkers(child, out, depth + 1)
  }
}

function copyAttributes(source: Element, target: Element, tag: string, prefix: string, markers: Set<string>, root: boolean, inMarker = false): void {
  for (const attr of Array.from(source.attributes)) {
    const lower = attr.name.toLowerCase()
    if (root) {
      if (lower === 'width' || lower === 'height' || lower === 'x' || lower === 'y' || lower === 'viewbox') continue
    }
    const entry = tag === 'marker' ? (markerAttrs.get(lower) ?? commonAttrs.get(lower)) : commonAttrs.get(lower)
    if (!entry || (inMarker && entry.form === 'markerRef')) continue
    const value = checkForm(entry.form, attr.value, prefix, markers)
    if (value !== null) target.setAttribute(entry.name, value)
  }
  if (tag === 'marker') {
    // Ends what the marker would inherit from around it.
    target.setAttribute('marker-start', 'none')
    target.setAttribute('marker-end', 'none')
  }
}

interface BuildState {
  drawn: boolean
}

/** Markers do not use markers (`inMarker`): each level multiplies the drawing, and a few stop the window. */
function buildChild(source: Element, tag: string, prefix: string, markers: Set<string>, state: BuildState, depth = 1, inMarker = tag === 'marker'): Element {
  const out = document.createElementNS(SVG_NS, tag)
  copyAttributes(source, out, tag, prefix, markers, false, inMarker)
  for (const child of Array.from(source.childNodes)) {
    if (child.nodeType === Node.TEXT_NODE) {
      // Only text and tspan carry text; anything else would be invisible noise.
      if (tag === 'text' || tag === 'tspan') {
        const data = child.nodeValue ?? ''
        if (data) out.appendChild(document.createTextNode(data))
      }
    } else if (child.nodeType === Node.ELEMENT_NODE) {
      const el = child as Element
      if (depth >= MAX_DEPTH || el.namespaceURI !== SVG_NS) continue
      const childTag = el.localName.toLowerCase()
      if (!TAGS.has(childTag)) continue
      if (DRAWING.has(childTag)) state.drawn = true
      out.appendChild(buildChild(el, childTag, prefix, markers, state, depth + 1, inMarker || childTag === 'marker'))
    }
  }
  return out
}

/**
 * Rebuilds one SVG from an explicit allowlist: the same tags, attributes, value forms and
 * prefixed marker names as the host's sanitizer. Returns null when nothing safe is left.
 */
export function cleanSvg(text: string, prefix: string): SVGSVGElement | null {
  if (new TextEncoder().encode(text).length > MAX_BYTES) return null
  const trimmed = text.trim()
  if (!trimmed.startsWith('<svg')) return null
  // DOCTYPE, entities, CDATA and processing instructions have no place in a diagram.
  if (/<!doctype\b|<!entity\b|<!\[CDATA\[|<\?/i.test(trimmed)) return null

  let fragment: DocumentFragment | null
  try {
    fragment = DOMPurify.sanitize(text, {
      USE_PROFILES: { svg: true },
      RETURN_DOM_FRAGMENT: true,
      ALLOW_DATA_ATTR: false,
      ALLOW_ARIA_ATTR: false,
      FORBID_TAGS: [
        'script',
        'style',
        'foreignObject',
        'title',
        'desc',
        'animate',
        'animateMotion',
        'animateTransform',
        'set',
        'use',
        'image',
        'a',
        'filter',
        'feImage',
        'iframe',
        'object',
        'embed',
        'video',
        'audio',
        'link',
        'meta',
        'noscript',
        'template',
        'form',
        'input',
        'button',
        'select',
        'textarea',
      ],
    })
  } catch {
    return null
  }
  if (!fragment) return null

  const elements = Array.from(fragment.children)
  if (elements.length !== 1) return null
  for (const node of Array.from(fragment.childNodes)) {
    if (node.nodeType === Node.TEXT_NODE && (node.nodeValue ?? '').trim() !== '') return null
  }
  const root = elements[0]
  if (root.localName.toLowerCase() !== 'svg' || root.namespaceURI !== SVG_NS) return null

  const box = readViewBox(root)
  if (!box) return null

  const markers = new Set<string>()
  collectMarkers(root, markers)

  const out = document.createElementNS(SVG_NS, 'svg')
  copyAttributes(root, out, 'svg', prefix, markers, true)
  out.setAttribute('viewBox', box.join(' '))

  const state: BuildState = { drawn: false }
  for (const child of Array.from(root.childNodes)) {
    if (child.nodeType === Node.ELEMENT_NODE) {
      const el = child as Element
      if (el.namespaceURI !== SVG_NS) continue
      const tag = el.localName.toLowerCase()
      if (!TAGS.has(tag)) continue
      if (DRAWING.has(tag)) state.drawn = true
      out.appendChild(buildChild(el, tag, prefix, markers, state))
    }
  }
  return state.drawn ? out : null
}
