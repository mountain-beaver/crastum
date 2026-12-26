// Platform details for keyboard hints.
import { t } from '../i18n'
export const isApple =
  typeof navigator !== 'undefined' && /Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent)

/** True for Ctrl on Windows/Linux and Cmd on Apple platforms. */
export function isMod(e: KeyboardEvent): boolean {
  return isApple ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey
}

/** Visible label of a Ctrl/Cmd shortcut, for tooltips: "Ctrl B" or "⌘ B". */
export function modShortcut(key: string): string {
  return `${t(isApple ? 'common.key.cmd' : 'common.key.ctrl')} ${key}`
}
