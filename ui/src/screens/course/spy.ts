// Which part of the lesson is being read: the one that crosses a line in the reading area. On a
// phone the model covers the top, so the line is lower there.
const LINE_WIDE = 42
const LINE_NARROW = 68

export function watchParts(root: HTMLElement, narrow: boolean, onpart: (id: string) => void): () => void {
  const line = narrow ? LINE_NARROW : LINE_WIDE
  const seen = new IntersectionObserver(
    (entries) => {
      for (const e of entries) if (e.isIntersecting) onpart((e.target as HTMLElement).dataset.part!)
    },
    { root: root.closest('main'), rootMargin: `-${line}% 0px -${99 - line}% 0px` },
  )
  for (const part of root.querySelectorAll('[data-part]')) seen.observe(part)
  return () => seen.disconnect()
}
