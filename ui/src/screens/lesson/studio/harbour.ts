// The still part of the wheel's scene as one picture: sky, city, water and the legs of the wheel.
// As live SVG these 560 shapes were painted again at every step of the slider, which was most of
// its cost in WebKit (out/research/perf). They are drawn once into a canvas under the live SVG.

/** The colours the picture takes from `.room` in tokens.css. */
export const HARBOUR_COLOURS = [
  'night', 'dusk', 'twilight', 'rose', 'sunset', 'sun', 'cream', 'edge', 'isle', 'hill', 'port', 'deep', 'cable', 'spoke', 'steel', 'graph',
] as const
export type HarbourColours = Record<(typeof HARBOUR_COLOURS)[number], string>

const rnd = (i: number) => {
  const n = Math.sin(i * 127.1 + 311.7) * 43758.5453
  return n - Math.floor(n)
}
const times = (n: number, draw: (i: number) => string) => Array.from({ length: n }, (_, i) => draw(i)).join('')
const r = (n: number) => +n.toFixed(2)

function sky(c: HarbourColours): string {
  const stop = (at: number, colour: string, opacity = 1) => `<stop offset="${at}" stop-color="${colour}" stop-opacity="${opacity}"/>`
  return (
    `<defs><linearGradient id="sky" x2="0" y2="1">${stop(0, c.night)}${stop(0.31, c.dusk)}${stop(0.56, c.twilight)}${stop(0.69, c.rose)}${stop(0.76, c.sunset)}${stop(1, c.night)}</linearGradient>` +
    `<radialGradient id="glow">${stop(0, c.sun, 0.85)}${stop(1, c.rose, 0)}</radialGradient>` +
    `<linearGradient id="lake" x2="0" y2="1">${stop(0, c.twilight)}${stop(0.25, c.dusk)}${stop(1, c.deep)}</linearGradient></defs>` +
    '<rect width="360" height="300" fill="url(#sky)"/><ellipse cx="46" cy="199" rx="131" ry="80" fill="url(#glow)"/>' +
    `<circle cx="47" cy="196" r="13" fill="${c.cream}"/>` +
    times(82, (i) => `<circle cx="${r(rnd(i + 200) * 340)}" cy="${r(rnd(i + 620) * 132)}" r="${r(0.25 + rnd(i + 7) * 0.78)}" fill="${c.cream}" opacity="${r(0.28 + rnd(i) * 0.67)}"/>`) +
    [23, 248, 298, 79].map((x, i) => `<path d="M-3.5 0L-.6 -.6 0 -4 .6 -.6 3.5 0 .6 .6 0 4 -.6 .6Z" fill="${c.cream}" transform="translate(${x} ${37 + (i % 3) * 24})"/>`).join('') +
    times(12, (i) => `<path d="M${r(rnd(i + 41) * 280 - 40)} ${r(140 + rnd(i + 54) * 55)} q20 -3 28 -1 q26 -5 54 0z" fill="${c.edge}" opacity=".21"/>`)
  )
}

function city(c: HarbourColours): string {
  return times(51, (i) => {
    const x = i * 7 - 4
    const y = 214 - Math.floor(rnd(i + 5) * 27)
    const mast = i % 6 === 0 ? `<path d="M${x + 4} ${y}v-10" stroke="${c.port}" stroke-width="1"/>` : ''
    const windows = times(5, (row) =>
      rnd(i + 52 * row) > 0.46
        ? `<rect x="${x + 2}" y="${y + 3 + row * 4}" width="${i % 2 ? 1.6 : 2.8}" height="1.5" opacity=".8" fill="${i % 3 === 0 ? c.edge : c.sun}"/>`
        : '',
    )
    return `<rect x="${x}" y="${y}" width="${r(6 + rnd(i) * 8)}" height="${221 - y}" fill="${i % 3 ? c.port : c.hill}"/>${mast}${windows}`
  })
}

function water(c: HarbourColours): string {
  return (
    `<path d="M0 218H360V225H0Z" fill="${c.port}"/>` +
    times(145, (i) => `<path d="M${r(rnd(i + 400) * 340)} ${r(226 + rnd(i + 305) ** 2 * 69)}h${r(1 + rnd(i + 35) * 15)}" stroke="${i % 3 ? c.edge : c.cable}" stroke-width="${r(rnd(i + 778) * 1.6 + 0.3)}" opacity="${r(rnd(i) * 0.41)}"/>`) +
    [40, 51, 200, 260].map((x) => times(18, (i) => `<path d="M${r(x + rnd(i + x) * 10 - 8)} ${r(227 + i * 2.7)}h${r(3 + rnd(i + x) * 7)}" stroke="${c.sun}" opacity="${r(0.45 - i * 0.023)}"/>`)).join('')
  )
}

function shore(c: HarbourColours): string {
  return (
    '<g transform="translate(149 138)">' +
    `<path d="M-56 120L-3 -2H3L56 120H44L0 12 -44 120Z" fill="${c.port}" stroke="${c.spoke}" stroke-width="1.3"/>` +
    `<path d="M-48 114 L0 0 48 114 M-30 72H30M-36 87L31 72M36 87L-31 72" fill="none" stroke="${c.steel}" stroke-width="3"/></g>` +
    `<path d="M0 300V275l6 -3 2 -12 7 -2 6 4 5 -25 6 18 7 -5 7 16 3 2 7 -9 15 16 14 -1 8 9 9 -2 4 10 28 9Z" fill="${c.deep}"/>` +
    `<path d="M22 254V231M75 254V231M22 231Q48 252 75 231" stroke="${c.port}" stroke-width="1.6" fill="none"/>` +
    times(9, (i) => `<circle cx="${r(22 + i * 6.6)}" cy="${r(232 + 10.5 * (1 - ((i - 4) / 4) ** 2))}" r="1.6" fill="${c.cream}"/>`)
  )
}

/** The picture for a scene `width` units wide whose graph starts at `graph`; without `ride` only
 * the night and its grid. */
export function harbourSvg(o: { width: number; graph: number; ride: boolean; colours: HarbourColours }): string {
  const { width, ride, colours: c } = o
  const from = ride ? o.graph + 4 : 0
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} 300">` +
    `<defs><pattern id="grid" width="17" height="17" patternUnits="userSpaceOnUse"><circle cx="8" cy="8" r=".8" fill="${c.graph}" opacity=".18"/></pattern></defs>` +
    `<rect width="${width}" height="300" fill="${c.night}"/>` +
    (ride
      ? sky(c) +
        `<path d="M0 191l28 9 23 7 28 -13 13 3 35 -17 29 9 22 -6 22 8 34 -13 10 4 20 -10 15 2 50 -26 30 4V238H0Z" fill="${c.isle}" opacity=".75"/>` +
        `<path d="M0 204l24 -4 40 14 57 -13 27 3 23 -4 21 9 24 -6 21 -10 11 2 30 -9 36 -20 40 4V232H0Z" fill="${c.hill}"/>` +
        '<path d="M0 218H350V300H0Z" fill="url(#lake)"/>' +
        city(c) + water(c) + shore(c) +
        `<rect x="${from}" width="${width - from}" height="300" fill="${c.night}"/>`
      : '') +
    `<rect x="${from}" width="${width - from}" height="300" fill="url(#grid)"/></svg>`
  )
}

/** Draws the picture into `canvas` at the size it is shown in. The last picture stays until the
 * next one is ready, and a late one never replaces a newer one. */
export function paintHarbour(canvas: HTMLCanvasElement, o: { width: number; graph: number; ride: boolean; shown: number }): () => void {
  const style = getComputedStyle(canvas)
  const colours = Object.fromEntries(HARBOUR_COLOURS.map((name) => [name, style.getPropertyValue(`--${name}`).trim()])) as HarbourColours
  const scale = Math.min(3, window.devicePixelRatio || 1)
  const w = Math.max(1, Math.round(o.shown * scale))
  const h = Math.max(1, Math.round((o.shown * scale * 300) / o.width))
  let stale = false
  const picture = new Image(w, h)
  picture.onload = () => {
    if (stale) return
    canvas.width = w
    canvas.height = h
    canvas.getContext('2d')?.drawImage(picture, 0, 0, w, h)
    canvas.dataset.painted = o.ride ? 'ride' : 'circle'
  }
  const svg = harbourSvg({ ...o, colours }).replace('<svg ', `<svg width="${w}" height="${h}" `)
  picture.src = `data:image/svg+xml,${encodeURIComponent(svg)}`
  return () => (stale = true)
}
