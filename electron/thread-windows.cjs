// Main-process ownership: renderers request a session ID, never a URL or window options.
function threadWindows({ BrowserWindow, origin, options, configure }) {
  const windows = new Set(), threads = new Map(), viewing = new Map()
  const register = window => {
    windows.add(window)
    window.webContents.on('did-start-loading', () => viewing.delete(window))
    window.on('closed', () => { windows.delete(window); viewing.delete(window) })
    return window
  }
  const sender = event => [...windows].find(window => !window.isDestroyed()
    && event.sender === window.webContents && event.senderFrame === window.webContents.mainFrame)
  const dashboard = event => {
    const window = sender(event)
    if (!window) return null
    try { return new URL(event.senderFrame.url).origin === origin ? window : null } catch { return null }
  }
  return {
    register, sender, dashboard,
    viewing: (window, id) => viewing.set(window, typeof id === 'string' ? id : null),
    focusedSession: () => {
      const window = [...windows].find(window => !window.isDestroyed() && window.isFocused() && window.isVisible())
      return viewing.get(window) ?? null
    },
    broadcast: (channel, value) => { for (const window of windows) if (!window.isDestroyed()) window.webContents.send(channel, value) },
    open: async (event, id) => {
      if (!dashboard(event) || typeof id !== 'string' || !id.trim() || id.length > 256) return false
      const existing = threads.get(id)
      if (existing && !existing.isDestroyed()) {
        if (existing.isMinimized()) existing.restore()
        existing.show(); existing.focus(); return true
      }
      const window = register(new BrowserWindow({ ...options(), width: 960, height: 800, show: false }))
      threads.set(id, window)
      window.on('closed', () => { if (threads.get(id) === window) threads.delete(id) })
      const url = new URL(origin); url.searchParams.set('thread-window', id)
      try {
        configure(window, url.href)
        await window.loadURL(url.href)
        if (window.isDestroyed()) return false
        window.show(); return true
      } catch (error) {
        if (!window.isDestroyed()) window.destroy()
        console.error('Could not open thread window:', error.message)
        return false
      }
    },
    close: () => { for (const window of threads.values()) if (!window.isDestroyed()) window.destroy() },
  }
}
module.exports = { threadWindows }
