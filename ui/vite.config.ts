/// <reference types="vitest/config" />
import { fileURLToPath } from 'node:url'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig, type Plugin } from 'vite'
import { katexWoff2 } from './src/lib/design/woff2-only.ts'

// Set by `tauri dev` when the dev server must be reachable from another device.
const tauriDevHost = process.env.TAURI_DEV_HOST

// Content Security Policy for the static web build. The desktop build gets its CSP
// from desktop/tauri.conf.json, where Tauri adds hashes for its own scripts.
const WEB_CSP = [
  "default-src 'self'",
  "script-src 'self' 'wasm-unsafe-eval'",
  "style-src 'self'",
  "img-src 'self' data:",
  "font-src 'self'",
  "connect-src 'self'",
  "object-src 'none'",
  "base-uri 'none'",
  "form-action 'none'",
].join('; ')

function webCsp(): Plugin {
  return {
    name: 'atlas-web-csp',
    apply: 'build',
    transformIndexHtml: () => [
      { tag: 'meta', attrs: { 'http-equiv': 'Content-Security-Policy', content: WEB_CSP }, injectTo: 'head-prepend' },
    ],
  }
}

// https://vite.dev/config/
export default defineConfig(({ mode }) => {
  // Explicit host flavour: `--mode app` (the bundle the program embeds, ui/dist-app) and
  // `--mode desktop` (the same bundle for the browser suites) for the Tauri app, anything
  // else is the web demo. The desktop host computes in Rust, so only the web demo has WebAssembly.
  const app = mode === 'app'
  const host = mode === 'desktop' || app ? 'desktop' : 'web'
  const bridge = fileURLToPath(new URL(`./src/lib/bridge/${host}.ts`, import.meta.url))

  return {
    plugins: [svelte(), katexWoff2(), ...(host === 'web' ? [webCsp()] : [])],
    // Relative asset URLs: the web demo works from any folder, the desktop app from tauri://.
    base: './',
    define: {
      __ATLAS_HOST__: JSON.stringify(host),
      // Test build only: `vite build --mode e2e` (a web build with `?atlas_fault=`, lib/bridge/fault.ts).
      __ATLAS_FAULT_HOOK__: JSON.stringify(mode === 'e2e'),
    },
    resolve: {
      alias: [
        { find: '$host-bridge', replacement: bridge },
      ],
    },
    // Keep Rust errors from `tauri dev` visible.
    clearScreen: false,
    server: {
      port: app ? 5183 : 5173,
      strictPort: true,
      host: tauriDevHost || false,
      hmr: tauriDevHost ? { protocol: 'ws', host: tauriDevHost, port: 5174 } : undefined,
    },
    envPrefix: ['VITE_', 'TAURI_ENV_*'],
    build: {
      // One style sheet: a screen read ahead would otherwise bring its own into the open page, and
      // WebKit then lays that page out again (seen as "ResizeObserver loop" in a lesson).
      cssCodeSplit: false,
      // WebKitGTK/WKWebView (Linux, macOS) and WebView2 (Windows) for desktop; modern browsers for web.
      target: host === 'desktop' ? ['safari15', 'chrome105'] : 'baseline-widely-available',
      sourcemap: false,
      // Fonts stay files: `font-src 'self'` refuses the data: URL Vite makes of a small one (KaTeX).
      assetsInlineLimit: (file) => (/\.(woff2?|ttf)$/.test(file) ? false : undefined),
      emptyOutDir: true,
      outDir: app ? 'dist-app' : 'dist',
    },
    test: {
      environment: 'node',
      include: ['src/**/*.test.ts'],
      setupFiles: ['src/lib/i18n/catalogs.setup.ts'],
    },
  }
})
