/// <reference types="svelte" />
/// <reference types="vite/client" />

/** Build-time host flavour, set by vite.config.ts from the Vite mode. */
declare const __ATLAS_HOST__: 'web' | 'desktop'

/** True only in the test build (`vite build --mode e2e`): enables `?atlas_fault=` (lib/bridge/fault.ts). */
declare const __ATLAS_FAULT_HOOK__: boolean
