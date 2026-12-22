const path = require('node:path')
const { pathToFileURL } = require('node:url')
const { appIcon } = require('./app-icon.cjs')
const { existsSync } = require('node:fs')
const { previewHistory } = require('./preview-history.cjs')

// Each round covers all four scenes. Exclude the last draw across the boundary too.
function hushRotation() {
  const remaining = new Set()
  let last
  return () => {
    if (!remaining.size) {
      for (const scene of ['sleep', 'watch', 'lofi', 'fishing']) remaining.add(scene)
    }
    const choices = [...remaining].filter(scene => scene !== last)
    last = choices[Math.floor(Math.random() * choices.length)]
    remaining.delete(last)
    return last
  }
}

function previewURL(value, dashboardPort) {
  if (typeof value !== 'string' || value.length > 4096) throw new Error('Enter a local port or HTTP(S) URL.')
  let input = value.trim()
  if (/^\d+$/.test(input)) input = `http://127.0.0.1:${input}`
  else if (/^(localhost|127\.0\.0\.1|\[::1\]):\d+(\/|$)/.test(input)) input = `http://${input}`
  let url
  try { url = new URL(input) } catch { throw new Error('Enter a local port, such as 5173, or a loopback HTTP(S) URL.') }
  if (!['http:', 'https:'].includes(url.protocol) || !['localhost', '127.0.0.1', '[::1]'].includes(url.hostname)
    || url.username || url.password) throw new Error('Only loopback HTTP(S) URLs without credentials are supported.')
  const port = Number(url.port || (url.protocol === 'https:' ? 443 : 80))
  if (!port) throw new Error('Choose a port between 1 and 65535.')
  if (port === dashboardPort) throw new Error('Choose your app port, not the ThreadDeck dashboard port.')
  return url.href
}

// The trusted toolbar owns the bridge; app content never does.
function appPreview({ BrowserWindow, WebContentsView, ipcMain, owner, dashboardPort, historyFile }) {
  const nextScene = hushRotation()
  const history = previewHistory({ file: historyFile, validateURL: value => previewURL(value, dashboardPort) })
  let generation = 0
  const font = path.join(__dirname, 'JetBrainsMono-Regular.woff2')
  let toolbarHeight = 110
  let window, view, state = { url: '', status: 'Enter the port of an already running app. Its dev server supplies hot reload.', phone: false, connected: false, loading: false,
    history: history.list(), historyWarning: null,
    fontURL: pathToFileURL(existsSync(font) ? font : path.join(__dirname, '../public/fonts/JetBrainsMono-Regular.woff2')).href }
  const toolbarURL = pathToFileURL(path.join(__dirname, 'app-preview.html')).href
  const trusted = event => window && !window.isDestroyed() && event.sender === window.webContents
    && event.senderFrame === window.webContents.mainFrame && event.senderFrame.url === toolbarURL
  const publish = () => {
    state = { ...state, history: history.list(), historyWarning: history.warning }
    if (window && !window.isDestroyed()) window.webContents.send('app-preview-state', state)
  }
  function layout() {
    const [width, height] = window.getContentSize()
    const w = state.phone ? Math.min(390, width) : width
    view.setBounds({ x: Math.floor((width - w) / 2), y: toolbarHeight, width: w, height: Math.max(0, height - toolbarHeight) })
    view.setVisible(state.connected)
  }
  async function load(value) {
    let id
    try {
      const url = previewURL(value, dashboardPort)
      id = ++generation
      const content = view.webContents
      content.stop()
      state = { ...state, url, connected: false, loading: true, status: 'Connecting…' }; layout(); publish()
      await content.loadURL(url)
      if (id !== generation || content.isDestroyed()) return
      history.remember(content.getURL(), content.getTitle())
      state = { ...state, connected: true, loading: false, status: 'Connected · HMR/live reload comes from your app server; use Reload for static servers.' }; layout(); publish()
    } catch (error) {
      if (id !== undefined && id !== generation) return
      state = { ...state, loading: false, status: `Could not connect: ${error.message}. Check the server and retry Connect.` }; publish()
    }
  }
  ipcMain.handle('app-preview-state', event => trusted(event) ? state : null)
  ipcMain.on('app-preview-action', (event, action, value) => {
    if (!trusted(event)) return
    if (action === 'connect') void load(value)
    if (action === 'reload' && state.url) void load(state.url)
    if (action === 'phone') { state = { ...state, phone: value === true }; layout(); publish() }
    if (action === 'devtools') view.webContents.openDevTools({ mode: 'detach' })
    if (action === 'clear-history') { history.clear(); publish() }
    if (action === 'layout' && Number.isInteger(value) && value >= 38 && value <= 1000) { toolbarHeight = Math.min(value, window.getContentSize()[1]); layout() }
    if (action === 'minimize') window.minimize()
    if (action === 'maximize') window.isMaximized() ? window.unmaximize() : window.maximize()
    if (action === 'close') window.close()
  })
  function close() { if (window && !window.isDestroyed()) window.destroy() }
  owner.on('closed', close)
  return {
    setTheme(theme) {
      if (!theme || !['light', 'dark'].includes(theme.appearance)) return
      const colors = {}
      for (const key of ['ground', 'surface', 'row', 'hover', 'text', 'muted', 'subtle', 'rule', 'accent', 'accent-ink', 'warning', 'danger']) {
        if (typeof theme.colors?.[key] === 'string' && theme.colors[key].length < 200) colors[key] = theme.colors[key]
      }
      state = { ...state, theme: { appearance: theme.appearance, colors,
        searchBorder: typeof theme.searchBorder === 'string' && theme.searchBorder.length < 200 ? theme.searchBorder : 'transparent' } }
      publish()
    },
    open() {
      if (window && !window.isDestroyed()) { window.show(); window.focus(); return }
      state = { ...state, scene: nextScene(), url: '', connected: false, loading: false, status: 'Enter the port of an already running app. Its dev server supplies hot reload.' }
      window = new BrowserWindow({ width: 1100, height: 850, minWidth: 500, minHeight: 360,
        title: 'ThreadDeck · Local app preview (experimental)', frame: false, backgroundColor: state.theme?.colors.ground || '#101014', icon: appIcon(__dirname),
        webPreferences: { preload: path.join(__dirname, 'app-preview-preload.cjs'), nodeIntegration: false, contextIsolation: true, sandbox: true },
      })
      window.setMenu(null)
      view = new WebContentsView({ webPreferences: { partition: `app-preview-${window.id}`, nodeIntegration: false,
        contextIsolation: true, sandbox: true, webSecurity: true, webviewTag: false } })
      const content = view.webContents
      content.on('page-title-updated', (_event, title) => {
        if (state.connected && !state.loading) { history.updateTitle(content.getURL(), title); publish() }
      })
      content.session.setPermissionRequestHandler((_contents, _permission, callback) => callback(false))
      content.session.setPermissionCheckHandler(() => false)
      content.session.on('will-download', (_event, item) => item.cancel())
      const guard = (event, target) => {
        const url = typeof target === 'string' ? target : target.url
        let allowed = false
        try { allowed = !!state.url && new URL(url).origin === new URL(state.url).origin } catch { /* blocked */ }
        if (!allowed) {
          event.preventDefault()
          state = { ...state, status: 'Navigation outside the selected app origin was blocked. Enter another local URL to switch apps.' }; publish()
        }
      }
      content.on('will-navigate', guard)
      content.on('will-redirect', guard)
      content.on('will-attach-webview', event => event.preventDefault())
      content.setWindowOpenHandler(() => ({ action: 'deny' }))
      content.on('did-fail-load', (_event, code, description, _url, mainFrame) => {
        if (mainFrame && code !== -3) { state = { ...state, connected: false, loading: false, status: `Load failed: ${description}. Start the server, then retry Connect.` }; layout(); publish() }
      })
      window.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))
      window.webContents.on('will-navigate', event => event.preventDefault())
      window.contentView.addChildView(view)
      window.on('resize', layout)
      const opened = window
      window.on('closed', () => {
        if (!content.isDestroyed()) content.close()
        // A fast reopen can replace a destroyed window before its closed event.
        if (window !== opened) return
        generation++; window = null; view = null
      })
      layout()
      void window.loadFile(path.join(__dirname, 'app-preview.html'))
    },
    close,
  }
}

module.exports = { previewURL, appPreview, hushRotation }
