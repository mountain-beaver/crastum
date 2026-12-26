// Post-render checks for inline SVG diagrams: repairs clipped shapes or labels by enlarging
// the viewBox (capped at twice the original size in each direction), and flags overlapping or
// too-small text labels. Pure geometry lives in exported helpers so unit tests run without layout.

export interface Box {
  x: number
  y: number
  width: number
  height: number
}

export interface Matrix2D {
  a: number
  b: number
  c: number
  d: number
  e: number
  f: number
}

export interface TextItem {
  text: string
  box: Box
  /** Font size in viewBox units; falls back to box height when omitted. */
  fontSize?: number
  /** Its box says little about where it is: never judged as overlapping. */
  slanted?: boolean
}

export interface LintResult {
  viewBox?: Box
  overlap: boolean
  small: boolean
}

const EMPTY: LintResult = { overlap: false, small: false }
const CLIP_EPS = 0.5
const OVERLAP_RATIO = 0.2
const DUPLICATE_EPS = 2
const MIN_CSS_PX = 9

const SHAPE_SELECTOR = 'path, circle, ellipse, rect, line, polyline, polygon'

export function isValidBox(b: Box | null | undefined): b is Box {
  return (
    !!b &&
    Number.isFinite(b.x) &&
    Number.isFinite(b.y) &&
    Number.isFinite(b.width) &&
    Number.isFinite(b.height) &&
    b.width > 0 &&
    b.height > 0
  )
}

export function parseViewBox(raw: string | null | undefined): Box | null {
  if (!raw) return null
  const parts = raw.trim().split(/[\s,]+/).map(Number)
  if (parts.length !== 4) return null
  const box: Box = { x: parts[0], y: parts[1], width: parts[2], height: parts[3] }
  return isValidBox(box) ? box : null
}

export function formatViewBox(box: Box): string {
  const r = (n: number) => Math.round(n * 100) / 100
  return `${r(box.x)} ${r(box.y)} ${r(box.width)} ${r(box.height)}`
}

export function invertMatrix(m: Matrix2D): Matrix2D | null {
  const det = m.a * m.d - m.b * m.c
  if (!Number.isFinite(det) || Math.abs(det) < 1e-12) return null
  const out: Matrix2D = {
    a: m.d / det,
    b: -m.b / det,
    c: -m.c / det,
    d: m.a / det,
    e: (m.c * m.f - m.d * m.e) / det,
    f: (m.b * m.e - m.a * m.f) / det,
  }
  return Object.values(out).every(Number.isFinite) ? out : null
}

export function multiplyMatrix(m1: Matrix2D, m2: Matrix2D): Matrix2D {
  return {
    a: m1.a * m2.a + m1.c * m2.b,
    b: m1.b * m2.a + m1.d * m2.b,
    c: m1.a * m2.c + m1.c * m2.d,
    d: m1.b * m2.c + m1.d * m2.d,
    e: m1.a * m2.e + m1.c * m2.f + m1.e,
    f: m1.b * m2.e + m1.d * m2.f + m1.f,
  }
}

/** Affine transform from an element's local coordinates into the root SVG's viewBox space. */
export function relativeMatrix(rootCtm: Matrix2D, elCtm: Matrix2D): Matrix2D | null {
  const inv = invertMatrix(rootCtm)
  if (!inv) return null
  const rel = multiplyMatrix(inv, elCtm)
  return Object.values(rel).every(Number.isFinite) ? rel : null
}

/** Transforms all four corners of a local box by an affine matrix and returns the enclosing box. */
export function transformBox(box: Box, m: Matrix2D): Box | null {
  if (!isValidBox(box)) return null
  const x0 = box.x
  const y0 = box.y
  const x1 = box.x + box.width
  const y1 = box.y + box.height
  const corners: [number, number][] = [
    [x0, y0],
    [x1, y0],
    [x0, y1],
    [x1, y1],
  ]
  let minX = Infinity
  let minY = Infinity
  let maxX = -Infinity
  let maxY = -Infinity
  for (const [cx, cy] of corners) {
    const tx = m.a * cx + m.c * cy + m.e
    const ty = m.b * cx + m.d * cy + m.f
    if (!Number.isFinite(tx) || !Number.isFinite(ty)) return null
    if (tx < minX) minX = tx
    if (ty < minY) minY = ty
    if (tx > maxX) maxX = tx
    if (ty > maxY) maxY = ty
  }
  const out: Box = { x: minX, y: minY, width: maxX - minX, height: maxY - minY }
  return isValidBox(out) ? out : null
}

/**
 * Enlarges `viewBox` when any box reaches outside it, adding a small margin on overflowing sides.
 * Capped at twice the original width and twice the original height.
 */
export function enlargeViewBox(viewBox: Box, boxes: readonly Box[]): Box | undefined {
  if (!isValidBox(viewBox)) return undefined
  const right0 = viewBox.x + viewBox.width
  const bottom0 = viewBox.y + viewBox.height
  let minX = viewBox.x
  let minY = viewBox.y
  let maxX = right0
  let maxY = bottom0
  let clipped = false

  for (const b of boxes) {
    if (!isValidBox(b)) continue
    if (b.x < viewBox.x - CLIP_EPS) clipped = true
    if (b.y < viewBox.y - CLIP_EPS) clipped = true
    if (b.x + b.width > right0 + CLIP_EPS) clipped = true
    if (b.y + b.height > bottom0 + CLIP_EPS) clipped = true
    if (b.x < minX) minX = b.x
    if (b.y < minY) minY = b.y
    if (b.x + b.width > maxX) maxX = b.x + b.width
    if (b.y + b.height > maxY) maxY = b.y + b.height
  }
  if (!clipped) return undefined

  const pad = Math.min(8, Math.max(2, Math.min(viewBox.width, viewBox.height) * 0.02))
  let extraLeft = minX < viewBox.x - CLIP_EPS ? viewBox.x - minX + pad : 0
  let extraRight = maxX > right0 + CLIP_EPS ? maxX - right0 + pad : 0
  let extraTop = minY < viewBox.y - CLIP_EPS ? viewBox.y - minY + pad : 0
  let extraBottom = maxY > bottom0 + CLIP_EPS ? maxY - bottom0 + pad : 0

  if (extraLeft + extraRight > viewBox.width) {
    const k = viewBox.width / (extraLeft + extraRight)
    extraLeft *= k
    extraRight *= k
  }
  if (extraTop + extraBottom > viewBox.height) {
    const k = viewBox.height / (extraTop + extraBottom)
    extraTop *= k
    extraBottom *= k
  }

  return {
    x: viewBox.x - extraLeft,
    y: viewBox.y - extraTop,
    width: viewBox.width + extraLeft + extraRight,
    height: viewBox.height + extraTop + extraBottom,
  }
}

function samePlace(a: Box, b: Box): boolean {
  return (
    Math.abs(a.x - b.x) <= DUPLICATE_EPS &&
    Math.abs(a.y - b.y) <= DUPLICATE_EPS &&
    Math.abs(a.width - b.width) <= DUPLICATE_EPS &&
    Math.abs(a.height - b.height) <= DUPLICATE_EPS
  )
}

/** True when two distinct non-empty text boxes intersect by more than 20% of the smaller one. */
export function hasOverlap(items: readonly TextItem[]): boolean {
  const valid = items.filter((item) => item.text.trim() !== '' && !item.slanted && isValidBox(item.box))
  for (let i = 0; i < valid.length; i++) {
    const a = valid[i]
    const areaA = a.box.width * a.box.height
    for (let j = i + 1; j < valid.length; j++) {
      const b = valid[j]
      if (a.text.trim() === b.text.trim() && samePlace(a.box, b.box)) continue
      const ix = Math.max(0, Math.min(a.box.x + a.box.width, b.box.x + b.box.width) - Math.max(a.box.x, b.box.x))
      if (ix <= 0) continue
      const iy = Math.max(0, Math.min(a.box.y + a.box.height, b.box.y + b.box.height) - Math.max(a.box.y, b.box.y))
      if (iy <= 0) continue
      const minArea = Math.min(areaA, b.box.width * b.box.height)
      if (minArea > 0 && (ix * iy) / minArea > OVERLAP_RATIO) return true
    }
  }
  return false
}

/** True when any non-empty text label renders below `minPx` CSS pixels at the current scale. */
export function hasSmallText(items: readonly TextItem[], scale: number, minPx = MIN_CSS_PX): boolean {
  if (!Number.isFinite(scale) || scale <= 0) return false
  for (const item of items) {
    if (item.text.trim() === '' || !isValidBox(item.box)) continue
    const size = typeof item.fontSize === 'number' && Number.isFinite(item.fontSize) && item.fontSize > 0 ? item.fontSize : item.box.height
    if (size * scale < minPx) return true
  }
  return false
}

export function analyzeDiagram(
  viewBox: Box,
  texts: readonly TextItem[],
  shapes: readonly Box[],
  renderedWidth: number,
  renderedHeight?: number,
): LintResult {
  if (!isValidBox(viewBox)) return EMPTY
  const validTexts = texts.filter((item) => item.text.trim() !== '' && isValidBox(item.box))
  const validShapes = shapes.filter(isValidBox)
  const enlarged = enlargeViewBox(viewBox, [...validTexts.map((t) => t.box), ...validShapes])
  const finalBox = enlarged ?? viewBox

  let scale = 0
  if (Number.isFinite(renderedWidth) && renderedWidth > 0) {
    const sx = renderedWidth / finalBox.width
    const sy =
      typeof renderedHeight === 'number' && Number.isFinite(renderedHeight) && renderedHeight > 0 ? renderedHeight / finalBox.height : sx
    scale = Math.min(sx, sy)
  }

  return {
    ...(enlarged ? { viewBox: enlarged } : {}),
    overlap: hasOverlap(validTexts),
    small: hasSmallText(validTexts, scale),
  }
}

/** A straight line has a side of zero: a hair of width keeps it in the reckoning. */
export function solid(b: Box): Box {
  const line = (b.width > 0) !== (b.height > 0)
  return line ? { x: b.x, y: b.y, width: Math.max(b.width, 0.001), height: Math.max(b.height, 0.001) } : b
}

/** Turned by anything but quarter turns: its enclosing box is larger than the text. */
export function isSlanted(m: Matrix2D): boolean {
  const near = (n: number) => Math.abs(n) < 0.02 * Math.hypot(m.a, m.b)
  return !(near(m.b) || near(m.a))
}

function nextFrame(signal?: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    if (signal?.aborted) return resolve()
    const id = requestAnimationFrame(() => {
      signal?.removeEventListener('abort', onAbort)
      resolve()
    })
    const onAbort = () => {
      cancelAnimationFrame(id)
      resolve()
    }
    signal?.addEventListener('abort', onAbort, { once: true })
  })
}

/** Waits for fonts and one animation frame, then measures an attached SVG in viewBox units. */
export async function lintSvg(svg: SVGSVGElement, signal?: AbortSignal): Promise<LintResult> {
  if (signal?.aborted || !svg.isConnected) return EMPTY
  try {
    if (document.fonts?.ready) await document.fonts.ready
  } catch {
    // Font loading API is absent or rejected; continue with current metrics.
  }
  if (signal?.aborted || !svg.isConnected) return EMPTY
  await nextFrame(signal)
  if (signal?.aborted || !svg.isConnected) return EMPTY

  const viewBox = parseViewBox(svg.getAttribute('viewBox'))
  if (!viewBox) return EMPTY

  // The screen matrices of both: getCTM of an outermost svg differs between browsers (null in some).
  let rootCtm: DOMMatrix | null = null
  try {
    rootCtm = svg.getScreenCTM()
  } catch {
    return EMPTY
  }
  if (!rootCtm) return EMPTY

  const rect = svg.getBoundingClientRect()
  const shapes: Box[] = []
  for (const el of svg.querySelectorAll<SVGGraphicsElement>(SHAPE_SELECTOR)) {
    if (el.closest('defs, marker')) continue
    try {
      const bb = el.getBBox()
      const ctm = el.getScreenCTM()
      if (!ctm) continue
      const rel = relativeMatrix(rootCtm, ctm)
      const box = rel ? transformBox(solid(bb), rel) : null
      if (box) shapes.push(box)
    } catch {
      // Ignore elements that cannot report a bounding box.
    }
  }

  const texts: TextItem[] = []
  for (const el of svg.querySelectorAll<SVGTextElement>('text')) {
    if (el.closest('defs, marker')) continue
    const text = el.textContent ?? ''
    if (!text.trim()) continue
    try {
      const bb = el.getBBox()
      const ctm = el.getScreenCTM()
      if (!ctm) continue
      const rel = relativeMatrix(rootCtm, ctm)
      const box = rel ? transformBox(bb, rel) : null
      if (!box || !rel) continue
      const fs = parseFloat(getComputedStyle(el).fontSize)
      const scaleY = Math.hypot(rel.c, rel.d)
      const fontSize = Number.isFinite(fs) && fs > 0 && Number.isFinite(scaleY) && scaleY > 0 ? fs * scaleY : undefined
      texts.push({ text, box, fontSize, slanted: isSlanted(rel) })
    } catch {
      // Ignore text elements that cannot report a bounding box.
    }
  }

  return analyzeDiagram(viewBox, texts, shapes, rect.width, rect.height)
}
