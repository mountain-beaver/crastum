/**
 * Reports an element's inner width now and after every resize. Unlike `bind:clientWidth` the
 * report waits for the next frame: a picture whose height follows its width would otherwise
 * resize its container inside the observer's own delivery ("ResizeObserver loop" error).
 */
export function measureWidth(node: HTMLElement, report: (width: number) => void) {
  let last = node.clientWidth
  let frame = 0
  report(last)
  if (typeof ResizeObserver === 'undefined') return
  const observer = new ResizeObserver(() => {
    if (frame || node.clientWidth === last) return
    frame = requestAnimationFrame(() => {
      frame = 0
      if (node.clientWidth === last) return
      last = node.clientWidth
      report(last)
    })
  })
  observer.observe(node)
  return {
    destroy() {
      cancelAnimationFrame(frame)
      observer.disconnect()
    },
  }
}
