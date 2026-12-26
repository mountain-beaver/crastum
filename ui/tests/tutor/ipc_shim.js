// Test-only IPC shim: gives the desktop bundle a `window.__TAURI_INTERNALS__` in an ordinary
// browser and forwards every `invoke` to the fixture host (desktop/examples/fixture_host.rs),
// which calls the same Rust command functions the Tauri app registers. Only the transport
// differs: JSON over loopback HTTP instead of the WebView IPC. Channels (`__CHANNEL__:<id>`)
// are fed from the NDJSON lines of a streaming reply with the same `{message, index}` /
// `{end, index}` protocol as @tauri-apps/api's Channel. Injected by ui/tests/tutor/conftest.py
// with `__ATLAS_FIXTURE_HOST__` set to the fixture host's origin. Never part of a bundle.
;(() => {
  const base = window.__ATLAS_FIXTURE_HOST__
  if (!base) return
  const callbacks = new Map()
  let next = 1

  function transformCallback(cb, once = false) {
    const id = next++
    callbacks.set(id, cb)
    window[`_${id}`] = (m) => {
      cb(m)
      if (once) unregisterCallback(id)
    }
    return id
  }

  function unregisterCallback(id) {
    callbacks.delete(id)
    delete window[`_${id}`]
  }

  // Calls in flight: the tests wait for zero before a full page load, as WebKit reports a
  // fetch cut off by navigation as a page error (the app itself never reloads the page).
  window.__ATLAS_INFLIGHT__ = 0
  async function invoke(cmd, args = {}, options) {
    // The sync status is a stream that lasts as long as the page.
    if (cmd === 'sync_watch') return call(cmd, args, options)
    window.__ATLAS_INFLIGHT__ += 1
    try {
      return await call(cmd, args, options)
    } finally {
      window.__ATLAS_INFLIGHT__ -= 1
    }
  }

  async function call(cmd, args = {}, _options) {
    const body = JSON.stringify(args ?? {})
    const channels = [...body.matchAll(/"__CHANNEL__:(\d+)"/g)].map((m) => Number(m[1]))
    let res
    try {
      res = await fetch(`${base}/invoke/${encodeURIComponent(cmd)}`, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body,
      })
    } catch (e) {
      throw { code: 'internal', message: 'fixture host unreachable', retryable: true }
    }
    if (channels.length === 0) {
      const j = await res.json()
      if ('err' in j) throw j.err
      return j.ok
    }
    const cb = callbacks.get(channels[0])
    const reader = res.body.getReader()
    const dec = new TextDecoder()
    let buf = ''
    let index = 0
    let final
    const take = (line) => {
      if (!line.trim()) return
      const j = JSON.parse(line)
      if ('event' in j) {
        if (cb) cb({ message: j.event, index: index++ })
      } else {
        final = j
      }
    }
    for (;;) {
      const { value, done } = await reader.read()
      if (done) break
      buf += dec.decode(value, { stream: true })
      let nl
      while ((nl = buf.indexOf('\n')) >= 0) {
        take(buf.slice(0, nl))
        buf = buf.slice(nl + 1)
      }
    }
    take(buf)
    if (cb) cb({ end: true, index })
    if (!final) throw { code: 'internal', message: 'fixture host closed the stream', retryable: true }
    if ('err' in final) throw final.err
    return final.ok
  }

  window.isTauri = true
  window.__TAURI_INTERNALS__ = {
    invoke,
    transformCallback,
    unregisterCallback,
    convertFileSrc: (p) => p,
    metadata: {
      currentWindow: { label: 'main' },
      currentWebview: { windowLabel: 'main', label: 'main' },
    },
    plugins: {},
  }
})()
