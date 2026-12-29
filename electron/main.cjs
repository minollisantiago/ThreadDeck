const { app, BrowserWindow, WebContentsView, ipcMain, screen, shell, dialog, nativeTheme, net, Notification } = require('electron')
const path = require('node:path')
const { chatExternalLink, mobileBounds } = require('./policy.cjs')
const { appId, taskbarDetails } = require('./taskbar.cjs')
const { startupController } = require('./startup.cjs')
const { readFileSync } = require('node:fs')
const { colors, savedAppearance } = require('./appearance.cjs')
const { readWindowState, fitWindowBounds, saveWindowState } = require('./window-state.cjs')
const { trayController } = require('./tray.cjs')
const { installAudioPermissions } = require('./audio-permissions.cjs')
const { openDiscordLink } = require('./discord.cjs')
const { registerNotificationIdentity } = require('./notification-identity.cjs')
const { appIcon } = require('./app-icon.cjs')
const { installDownloadNotifications } = require('./downloads.cjs')
const { prepareReviewSummary } = require('./review-summary.cjs')
const { appPreview } = require('./app-preview.cjs')
const { threadWindows } = require('./thread-windows.cjs')
const { desktopLive } = require('./live-transport.cjs')

const configFile = process.argv.find(arg => arg.startsWith('--launch-services='))?.slice('--launch-services='.length)
let config
let configError
try { if (configFile) config = JSON.parse(readFileSync(configFile, 'utf8')) } catch (error) { configError = error.message }
let port = Number(process.argv.find(arg => arg.startsWith('--dashboard-port='))?.split('=')[1] ?? config?.port ?? 43127)
if (!Number.isInteger(port) || port < 1024 || port > 65535) { configError = 'Invalid dashboard port. Reinstall the Windows launcher.'; port = 43127 }
const origin = `http://127.0.0.1:${port}`
let window
let quitting = false
let controller
let attempt = 0
let startupState
let appearance
let tray
let pendingSession = null
let desktopReady = false
let windows
let reviewPreferences = {}, reviewSummary = null, reviewAbort
const sendSession = () => {
  if (desktopReady && pendingSession) { window.webContents.send('open-session', pendingSession); pendingSession = null }
}
const loadSplash = () => window.loadFile(path.join(__dirname, 'startup.html'), { query: { appearance } })
const initialState = () => ({ stages: {
  wsl: { state: 'working', detail: 'Starting Windows Subsystem for Linux', hidden: !configFile },
  backend: { state: configFile ? 'pending' : 'working', detail: configFile ? 'Waiting for Linux' : 'Connecting to your dashboard' },
  kimaki: { state: 'pending', detail: 'Waiting for Linux', hidden: !configFile },
  summary: { state: 'pending', detail: 'Waiting for sessions' },
}, error: null, connecting: false })
const notifyStartup = () => { if (window && !window.isDestroyed()) window.webContents.send('startup-progress', startupState) }
app.setName('ThreadDeck')
app.setAppUserModelId(appId)
app.on('browser-window-created', (_event, target) => {
  const notify = () => target.webContents.send('window-state', { maximized: target.isMaximized(), fullscreen: target.isFullScreen() })
  for (const event of ['maximize', 'unmaximize', 'enter-full-screen', 'leave-full-screen', 'restore']) target.on(event, notify)
  target.webContents.on('did-finish-load', notify)
})
app.on('before-quit', () => { quitting = true; attempt++; reviewAbort?.abort(); tray?.stop(); tray = null; void controller?.stop() })
const lease = process.argv.find(arg => arg.startsWith('--supervisor-lease='))?.slice('--supervisor-lease='.length)
if (lease) {
  const checkLease = () => {
    try { if (Date.now() - require('node:fs').statSync(lease).mtimeMs < 10_000) return } catch { /* launcher exited */ }
    app.quit()
  }
  const heartbeat = setInterval(checkLease, 500)
  app.on('before-quit', () => clearInterval(heartbeat))
}

async function beginStartup() {
  const id = ++attempt
  reviewAbort?.abort(); reviewAbort = new AbortController(); reviewSummary = null
  let preparation
  startupState = initialState()
  notifyStartup()
  if (configError) { startupState.error = configError; notifyStartup(); return }
  if (controller) await controller.start()
  const deadline = Date.now() + (configFile ? 180_000 : 30_000)
  while (Date.now() < deadline && !quitting && id === attempt && !startupState.error) {
    if (!configFile || ['wsl', 'backend', 'kimaki'].every(phase => startupState.stages[phase].state === 'ready')) {
      if (!startupState.connecting) { startupState.connecting = true; notifyStartup() }
      try {
        const response = await fetch(`${origin}/api/snapshot`, { signal: AbortSignal.timeout(1500) })
        if (response.ok) {
          if (!configFile) { startupState.stages.backend = { state: 'ready', detail: 'Dashboard backend is ready' }; notifyStartup() }
          preparation ??= prepareReviewSummary({ origin, snapshot: await response.json(), preferences: reviewPreferences, signal: reviewAbort.signal,
            update: stage => { if (id === attempt && !quitting) { startupState.stages.summary = stage; notifyStartup() } } })
          reviewSummary = await preparation
          if (quitting || id !== attempt || window.isDestroyed()) return
          if (process.platform === 'win32' && !tray && !quitting) {
            try { tray = trayController({ app, window, origin, focusedSession: () => windows.focusedSession(), onPreferences: settings => windows.broadcast('desktop-preferences', settings), openSession: id => { pendingSession = id; sendSession() } }) }
            catch (error) { console.error('Could not initialize tray:', error.message) }
          }
          await window.loadURL(origin)
          controller?.ready()
          return
        }
      } catch {
        // A failed navigation must not leave Chromium's blank error document.
        if (!quitting && id === attempt && !window.webContents.getURL().startsWith('file:')) {
          await loadSplash()
          notifyStartup()
        }
      }
    }
    await new Promise(resolve => setTimeout(resolve, 250))
  }
  if (!quitting && id === attempt && !startupState.error) {
    startupState.error = `Cannot connect to the dashboard at ${origin}. Check the startup log and Windows-to-WSL localhost forwarding.`
    notifyStartup()
    void controller?.stop()
  }
}

app.whenReady().then(async () => {
  if (quitting) return
  startupState = initialState()
  appearance = nativeTheme.shouldUseDarkColors ? 'dark' : 'light'
  const stateFile = path.join(app.getPath('userData'), 'window-state.json')
  const savedWindow = readWindowState(stateFile)
  const area = savedWindow ? screen.getDisplayMatching(savedWindow.bounds).workArea : screen.getPrimaryDisplay().workArea
  const initialBounds = savedWindow ? fitWindowBounds(savedWindow.bounds, area) : mobileBounds(area)
  window = new BrowserWindow({
    ...initialBounds, minWidth: Math.min(430, area.width), minHeight: Math.min(400, area.height),
    frame: false, show: false, backgroundColor: colors[appearance], title: 'ThreadDeck',
    icon: appIcon(__dirname),
    webPreferences: { preload: path.join(__dirname, 'preload.cjs'), nodeIntegration: false, contextIsolation: true, sandbox: true },
  })
  appearance = await savedAppearance(window, origin, appearance, net, preferences => { reviewPreferences = preferences })
  if (quitting || window.isDestroyed()) return
  window.setBackgroundColor(colors[appearance])
  if (process.platform === 'win32') window.setAppDetails(taskbarDetails(__dirname, port))
  if (config) controller = startupController({ ...config, port }, event => {
    if (event.error) {
      startupState.error = event.error
      if (!quitting && !window.isDestroyed() && !window.webContents.getURL().startsWith('file:')) {
        void loadSplash().then(notifyStartup).catch(() => {})
      }
    }
    else {
      startupState.stages[event.phase] = { state: event.state, detail: String(event.detail ?? ''),
        ...(event.phase === 'kimaki' && event.state === 'ready' && ['fork', 'regular'].includes(event.mode) ? { mode: event.mode } : {}) }
      if (event.phase === 'kimaki' && event.state === 'ready') windows.broadcast('bot-mode', startupState.stages.kimaki.mode ?? null)
    }
    notifyStartup()
  })
  window.setMenu(null)
  const openExternal = url => { void openDiscordLink(url, { app, shell }).catch(console.error) }
  const configureWindow = (target, allowedURL) => {
    target.setMenu(null)
    if (process.platform === 'win32') target.setAppDetails(taskbarDetails(__dirname, port))
    target.webContents.setWindowOpenHandler(({ url }) => { openExternal(url); return { action: 'deny' } })
    const navigate = (event, url) => {
      if (url !== allowedURL && !(target === window && url === origin)) { event.preventDefault(); openExternal(url) }
    }
    target.webContents.on('will-navigate', navigate)
    target.webContents.on('will-redirect', navigate)
    target.webContents.on('will-attach-webview', event => event.preventDefault())
    installDownloadNotifications({ window: target, origin, Notification, shell, icon: appIcon(__dirname), preferences: () => tray?.preferences() })
  }
  windows = threadWindows({ BrowserWindow, origin, configure: configureWindow, options: () => ({
    minWidth: 430, minHeight: 400, frame: false, backgroundColor: colors[appearance], title: 'ThreadDeck — Thread', icon: appIcon(__dirname),
    webPreferences: { preload: path.join(__dirname, 'preload.cjs'), nodeIntegration: false, contextIsolation: true, sandbox: true },
  }) })
  windows.register(window)
  const live = desktopLive({ ipcMain, windows, origin })
  app.on('before-quit', () => live.stop())
  configureWindow(window, `${origin}/`)
  ipcMain.handle('open-thread-window', (event, id) => windows.open(event, id))
  require('./screen-prompt.cjs').screenPrompts(ipcMain, event => windows.sender(event))
  ipcMain.on('open-discord', (event, url) => {
    if (windows.dashboard(event) && typeof url === 'string') openExternal(url)
  })
  ipcMain.on('open-chat-link', (event, url) => {
    if (windows.dashboard(event) && typeof url === 'string' && chatExternalLink(url)) void shell.openExternal(url).catch(console.error)
  })
  // Electron permissions belong to the shared Session, not to a BrowserWindow.
  installAudioPermissions(window, origin, contents => Boolean(windows.sender({ sender: contents, senderFrame: contents?.mainFrame })))
  const isDashboard = event => event.sender === window.webContents && event.senderFrame === window.webContents.mainFrame
    && event.senderFrame.url.startsWith(`${origin}/`)
  const preview = appPreview({ BrowserWindow, WebContentsView, ipcMain, owner: window, dashboardPort: port,
    historyFile: path.join(app.getPath('userData'), 'app-preview-history.json') })
  ipcMain.on('open-app-preview', (event, theme) => { if (windows.dashboard(event)) { preview.setTheme(theme); preview.open() } })
  ipcMain.on('app-preview-theme', (event, theme) => { if (windows.dashboard(event)) preview.setTheme(theme) })
  app.on('before-quit', () => preview.close())
  window.webContents.on('did-start-loading', () => { desktopReady = false; tray?.viewing(null) })
  ipcMain.on('desktop-ready', event => { if (isDashboard(event)) { desktopReady = true; sendSession() } })
  ipcMain.on('desktop-viewing', (event, id) => { const target = windows.dashboard(event); if (target) windows.viewing(target, id) })
  ipcMain.on('desktop-receipts', (event, receipts) => { if (windows.dashboard(event)) tray?.receipts(receipts) })
  ipcMain.handle('desktop-preferences', (event, patch) => windows.dashboard(event) ? tray?.preferences(patch) ?? null : null)
  ipcMain.handle('review-summary', event => isDashboard(event) ? reviewSummary : null)
  ipcMain.on('window-control', (event, action) => {
    const target = windows.sender(event)
    if (!target) return
    if (action === 'minimize') target.minimize()
    if (action === 'maximize') target.isMaximized() ? target.unmaximize() : target.maximize()
    if (action === 'close') target.close()
  })
  ipcMain.on('appearance-changed', (event, mode) => {
    const target = windows.dashboard(event)
    if (!target || !['dark', 'light'].includes(mode)) return
    appearance = mode
    target.setBackgroundColor(colors[appearance])
  })
  const isSplash = event => event.sender === window.webContents && event.senderFrame === window.webContents.mainFrame && event.senderFrame.url.startsWith('file:')
  ipcMain.handle('startup-state', event => isSplash(event) ? startupState : null)
  ipcMain.handle('bot-mode', event => windows.dashboard(event) ? startupState.stages.kimaki.mode ?? null : null)
  ipcMain.on('startup-action', (event, action) => {
    if (!isSplash(event)) return
    if (action === 'retry' && startupState.error) void beginStartup()
    if (action === 'logs') void shell.openPath(config?.logPath ?? path.resolve(__dirname, '..', 'launcher.log'))
  })
  window.on('close', event => {
    try { saveWindowState(stateFile, window.getNormalBounds(), window.isMaximized()) }
    catch (error) { console.error(`Could not save window size: ${error.message}`) }
    if (!quitting && tray?.closeToTray()) { event.preventDefault(); tray.hide() }
  })
  window.on('closed', () => { windows.close(); quitting = true; attempt++; reviewAbort?.abort(); void controller?.stop() })
  await loadSplash()
  if (quitting || window.isDestroyed()) return
  if (savedWindow?.maximized) window.maximize()
  window.show()
  try { await registerNotificationIdentity(__dirname) }
  catch (error) { console.error('Could not register notification branding:', error.message) }
  if (quitting || window.isDestroyed()) return
  void beginStartup()
}).catch(error => { if (!quitting) dialog.showErrorBox('ThreadDeck could not start', error.message); app.exit(1) })
app.on('window-all-closed', () => app.quit())
