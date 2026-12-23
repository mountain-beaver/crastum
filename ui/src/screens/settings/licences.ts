// The third-party parts shipped with Crastum and their licences, as docs/dependencies.md records
// them (licences.test.ts keeps the two the same). Names and licence identifiers are not translated.

export const LIBRARIES: readonly (readonly [name: string, licence: string])[] = [
  ['tauri', 'Apache-2.0 OR MIT'],
  ['tauri-build', 'Apache-2.0 OR MIT'],
  ['serde', 'MIT OR Apache-2.0'],
  ['serde_json', 'MIT OR Apache-2.0'],
  ['sha2', 'MIT OR Apache-2.0'],
  ['thiserror', 'MIT OR Apache-2.0'],
  ['rusqlite', 'MIT (SQLite itself: public domain)'],
  ['tauri-plugin-dialog', 'Apache-2.0 OR MIT'],
  ['tauri-plugin-single-instance', 'Apache-2.0 OR MIT'],
  ['tauri-plugin-opener', 'Apache-2.0 OR MIT'],
  ['reqwest', 'MIT OR Apache-2.0'],
  ['wasm-bindgen', 'MIT OR Apache-2.0'],
  ['@tauri-apps/api', 'Apache-2.0 OR MIT'],
  ['svelte', 'MIT'],
  ['katex', 'MIT (fonts: SIL OFL 1.1)'],
  ['marked', 'MIT'],
  ['dompurify', 'MPL-2.0 OR Apache-2.0'],
  ['tokio', 'MIT'],
  ['rustls', 'Apache-2.0 OR ISC OR MIT'],
  ['futures-util', 'MIT OR Apache-2.0'],
  ['tempfile', 'MIT OR Apache-2.0'],
  ['process-wrap', 'Apache-2.0 OR MIT'],
  ['keyring', 'MIT OR Apache-2.0'],
  ['keyring-core', 'MIT OR Apache-2.0'],
  ['lopdf', 'MIT'],
  ['argon2', 'MIT OR Apache-2.0'],
  ['chacha20poly1305', 'Apache-2.0 OR MIT'],
  ['hkdf, hmac, sha2', 'MIT OR Apache-2.0'],
  ['getrandom', 'MIT OR Apache-2.0'],
  ['zeroize', 'Apache-2.0 OR MIT'],
  ['unicode-normalization', '(MIT OR Apache-2.0) AND Unicode-3.0'],
  ['quick-xml', 'MIT'],
  ['base64', 'MIT OR Apache-2.0'],
]

export const ASSETS: readonly (readonly [name: string, licence: string])[] = [
  ['Inter font', 'SIL OFL 1.1'],
  ['JetBrains Mono font', 'SIL OFL 1.1'],
  ['Lucide icons', 'ISC'],
]
