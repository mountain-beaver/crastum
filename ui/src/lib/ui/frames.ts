// More than 60 frames a second in the Linux window. Without
// acceleration WebKitGTK 2.54 times requestAnimationFrame with a sleep of 16 ms where the graphics
// driver reports no refresh of the monitor (NVIDIA). But it draws at once when a page changes
// something between two frames, and the window then sets the pace. So while something moves, a
// pixel that shows nothing changes its width after every frame. The host sets the flag for the one
// engine this was measured on: an older one would answer with more updates than the monitor shows.
declare global {
  interface Window {
    __CRASTUM_DRIVE_FRAMES__?: boolean
  }
}

/** Frames go on for this long after the last sign of movement, so a drag has no gaps. */
export const HOLD_MS = 150
/** Without a pointer or a key for this long nothing is driven, whatever still moves. */
export const LIMIT_MS = 30_000
/** A frame that takes longer than this is slower than the window's own pace. */
export const SLOW_MS = 20
/** After this many slow frames in a row nothing is driven for `REST_MS`: where a frame costs that
 * much, driving gains nothing and only takes time from the page. */
export const SLOW_FRAMES = 6
export const REST_MS = 2_000

let plain = (draw: FrameRequestCallback) => requestAnimationFrame(draw)

/** A frame of an endless ornament: it moves at the window's own pace and never asks for more. */
export const ornamentFrame = (draw: FrameRequestCallback) => plain(draw)

/** A transition or an animation that has an end; a pulse without one does not count. */
const moving = () =>
  document.getAnimations().some((a) => a.playState === 'running' && Number.isFinite(Number(a.effect?.getComputedTiming().endTime)))

/** Watches the page for movement and drives the frames while it lasts. Called once, at the start. */
export function driveFrames(): void {
  if (window.__CRASTUM_DRIVE_FRAMES__ !== true) return
  const pixel = document.createElement('div')
  pixel.ariaHidden = 'true'
  // In the middle, not in a corner: the engine may paint one rectangle around everything that
  // changed, and a corner makes that nearly the whole window. The wheel lesson then lost its gain.
  pixel.style.cssText = 'position:fixed;top:50%;left:50%;width:1px;height:1px;contain:strict;pointer-events:none'
  document.body.append(pixel)

  const still = matchMedia('(prefers-reduced-motion: reduce)')
  const after = new MessageChannel()
  let running = false
  let until = 0
  let touched = performance.now()
  let last = 0
  let slow = 0
  let resting = 0

  const goOn = () => {
    const now = performance.now()
    if (document.hidden || still.matches || now < resting || now - touched > LIMIT_MS) return false
    if (now >= until && moving()) until = now + HOLD_MS
    return now < until
  }
  const start = () => {
    until = performance.now() + HOLD_MS
    if (running || !goOn()) return
    running = true
    last = slow = 0
    after.port2.postMessage(0)
  }
  after.port1.onmessage = () => {
    const now = performance.now()
    slow = last && now - last > SLOW_MS ? slow + 1 : 0
    last = now
    if (slow >= SLOW_FRAMES) resting = now + REST_MS
    running = goOn()
    if (!running) return
    pixel.style.width = pixel.style.width === '1px' ? '2px' : '1px'
    void pixel.offsetWidth // The change must reach the engine now, not in the next frame.
    plain(() => after.port2.postMessage(0))
  }

  // A frame that asks for the next one is a loop: a scene that plays, a number that counts up.
  plain = window.requestAnimationFrame.bind(window)
  let inFrame = false
  window.requestAnimationFrame = (draw) => {
    if (inFrame) start()
    return plain((now) => {
      inFrame = true
      try {
        draw(now)
      } finally {
        inFrame = false
      }
    })
  }

  const on = { capture: true, passive: true }
  for (const type of ['transitionrun', 'animationstart', 'scroll']) document.addEventListener(type, start, on)
  for (const type of ['pointerdown', 'pointermove', 'wheel', 'keydown'])
    document.addEventListener(type, (e) => {
      touched = performance.now()
      if (type === 'pointermove' && (e as PointerEvent).buttons) start()
    }, on)
}
