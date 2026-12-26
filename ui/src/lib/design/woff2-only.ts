// KaTeX lists every font as WOFF2, WOFF and TTF. Every engine we ship to reads WOFF2, so the
// other two would only make the bundle larger.
import type { Plugin } from 'vite'

/** Removes the WOFF and TTF fallbacks that follow a WOFF2 source. */
export function woff2Only(css: string): string {
  return css.replace(/,url\([^)]*\.(?:woff|ttf)\) format\(["'](?:woff|truetype)["']\)/g, '')
}

/** Runs before Vite reads the url() of a font: what is dropped here is never copied into the bundle. */
export function katexWoff2(): Plugin {
  return {
    name: 'atlas-woff2-only',
    enforce: 'pre',
    transform: (code, id) => (/[\\/]katex[\\/]dist[\\/]katex(\.min)?\.css/.test(id) ? { code: woff2Only(code), map: null } : null),
  }
}
