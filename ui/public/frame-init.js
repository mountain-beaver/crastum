// The frame of the window (index.html) has no sidebar when the learner hid it. Kept in sync with
// shell/layout.svelte.ts and lib/demo/storage.ts.
;(function () {
  try {
    if (window.localStorage.getItem('atlas.demo.sidebar') === 'collapsed') document.documentElement.dataset.sidebar = 'collapsed'
  } catch (e) {
    // Storage unavailable: the sidebar starts expanded, as the app's own.
  }
})()
