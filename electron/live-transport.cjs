// Long-lived reads use Node networking, not Chromium's six shared HTTP/1.1
// connections. One dashboard stream fans out to every registered app window.
function desktopLive({ ipcMain, windows, origin, request = fetch, retryMs = 1000 }) {
  const clients = new Map()
  let stream, latest, stopped = false
  const send = (sender, message) => { if (!sender.isDestroyed()) sender.send('live-snapshot', message) }
  const publish = message => {
    latest = message
    for (const [sender, client] of clients) if (client.subscribed) send(sender, message)
  }
  const idle = () => {
    if (![...clients.values()].some(client => client.subscribed)) {
      stream?.abort(); stream = undefined; latest = undefined
    }
  }
  function clientFor(sender) {
    if (clients.has(sender)) return clients.get(sender)
    const client = { subscribed: false, requests: new Map() }
    const cleanup = () => {
      for (const controller of client.requests.values()) controller.abort()
      clients.delete(sender)
      sender.removeListener('destroyed', cleanup)
      sender.removeListener('did-start-navigation', navigate)
      idle()
    }
    const navigate = (_event, _url, _inPlace, mainFrame) => { if (mainFrame) cleanup() }
    client.cleanup = cleanup
    clients.set(sender, client)
    sender.on('destroyed', cleanup)
    sender.on('did-start-navigation', navigate)
    return client
  }
  async function snapshots(controller) {
    const { signal } = controller
    while (!signal.aborted) {
      let reader
      try {
        const response = await request(`${origin}/api/events`, { signal, redirect: 'error' })
        if (!response.ok || !response.body) {
          await response.body?.cancel()
          throw new Error('Snapshot stream unavailable')
        }
        reader = response.body.getReader()
        const cancel = () => { void reader.cancel().catch(() => {}) }
        signal.addEventListener('abort', cancel, { once: true })
        try {
          const decoder = new TextDecoder()
          let buffer = ''
          while (!signal.aborted) {
            const { value, done } = await reader.read()
            if (done) throw new Error('Snapshot stream closed')
            buffer += decoder.decode(value, { stream: true })
            let match
            while ((match = /\r?\n\r?\n/.exec(buffer))) {
              const frame = buffer.slice(0, match.index); buffer = buffer.slice(match.index + match[0].length)
              if (!/^event: snapshot\r?$/m.test(frame)) continue
              const data = frame.split(/\r?\n/).filter(line => line.startsWith('data:')).map(line => line.slice(5).trimStart()).join('\n')
              if (!signal.aborted) publish({ snapshot: JSON.parse(data) })
            }
          }
        } finally { signal.removeEventListener('abort', cancel) }
      } catch {
        if (signal.aborted) return
        publish({ error: true })
        // Preserve the renderer's HTTP reconciliation fallback, but perform it
        // once for the whole desktop and outside Chromium's connection pool.
        try {
          const fallback = await request(`${origin}/api/snapshot`, {
            redirect: 'error', signal: AbortSignal.any([signal, AbortSignal.timeout(8000)]),
          })
          if (fallback.ok) {
            const snapshot = await fallback.json()
            if (!signal.aborted) publish({ snapshot })
          } else await fallback.body?.cancel()
        } catch { /* Keep the last snapshot and error state until reconnect. */ }
      } finally {
        if (reader) { try { await reader.cancel() } catch {} reader.releaseLock() }
      }
      await new Promise(resolve => {
        const finish = () => { clearTimeout(timer); signal.removeEventListener('abort', finish); resolve() }
        const timer = setTimeout(finish, retryMs)
        signal.addEventListener('abort', finish, { once: true })
        if (signal.aborted) finish()
      })
    }
  }
  ipcMain.on('live-snapshot-subscribe', event => {
    if (stopped || !windows.dashboard(event)) return
    const client = clientFor(event.sender)
    client.subscribed = true
    if (latest) send(event.sender, latest)
    if (!stream) { stream = new AbortController(); void snapshots(stream) }
  })
  ipcMain.on('live-snapshot-unsubscribe', event => {
    if (!windows.dashboard(event)) return
    const client = clients.get(event.sender)
    if (client) { client.subscribed = false; if (!client.requests.size) client.cleanup() }
    idle()
  })
  ipcMain.handle('live-changes', async (event, id, threadId, cursor) => {
    if (stopped || !windows.dashboard(event) || !Number.isSafeInteger(id) || id < 0
      || typeof threadId !== 'string' || !/^\d{17,20}$/.test(threadId)
      || typeof cursor !== 'string' || cursor.length > 200) throw new Error('Invalid live request')
    const client = clientFor(event.sender)
    if (client.requests.has(id) || client.requests.size >= 16) throw new Error('Invalid live request limit')
    const controller = new AbortController()
    client.requests.set(id, controller)
    try {
      const response = await request(`${origin}/api/chat/threads/${threadId}/changes?cursor=${encodeURIComponent(cursor)}`, {
        redirect: 'error', signal: AbortSignal.any([controller.signal, AbortSignal.timeout(35_000)]),
      })
      return { status: response.status, body: await response.json() }
    } catch {
      // Routine focus/reconciliation cancellation must not become an Electron
      // "Error occurred in handler" log on every window's polling cycle.
      return controller.signal.aborted
        ? { status: 499, body: { code: 'cancelled', error: 'Live request cancelled' } }
        : { status: 503, body: { code: 'unavailable', error: 'Conversation updates unavailable' } }
    } finally {
      client.requests.delete(id)
      if (!client.subscribed && !client.requests.size && clients.get(event.sender) === client) client.cleanup()
    }
  })
  ipcMain.on('live-changes-cancel', (event, id) => {
    if (windows.dashboard(event)) clients.get(event.sender)?.requests.get(id)?.abort()
  })
  return { stop() {
    stopped = true
    for (const client of [...clients.values()]) client.cleanup()
    stream?.abort(); stream = undefined
  } }
}
module.exports = { desktopLive }
