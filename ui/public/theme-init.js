// Applies the saved theme before first paint (loaded as a blocking script in <head>).
// Kept in sync with ui/src/lib/theme/theme.svelte.ts and lib/demo/storage.ts.
;(function () {
  var theme = 'dark'
  try {
    var saved = window.localStorage.getItem('atlas.demo.theme')
    if (saved === 'dark' || saved === 'light' || saved === 'auto') theme = saved
  } catch (e) {
    // Storage unavailable (private mode): keep the default.
  }
  document.documentElement.setAttribute('data-theme', theme)
  var meta = document.querySelector('meta[name="color-scheme"]')
  if (meta) meta.setAttribute('content', theme === 'auto' ? 'dark light' : theme)
})()
