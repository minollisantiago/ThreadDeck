const { app, BrowserWindow, desktopCapturer, screen, session } = require('electron')
const { randomUUID } = require('node:crypto')
const { join } = require('node:path')
const { pathToFileURL } = require('node:url')
const { transcribe } = require('./speech.cjs')
const net = require('node:net')

function validate(result, slots) {
  return (
    result?.v === 1 &&
    typeof result.text === 'string' &&
    result.text.length <= 50000 &&
    result.text.startsWith('Screen recording\n') &&
    Array.isArray(result.files) &&
    result.files.length <= Math.min(slots, 8) &&
    result.files.every(
      (f) =>
        /^screen-\d{2}-\d{6}ms\.jpg$/.test(f.name) &&
        typeof f.data === 'string' &&
        f.data.startsWith('/9j/') &&
        f.data.length <= 13981012,
    ) &&
    result.files.reduce((n, f) => n + f.data.length, 0) <= 30 * 1024 * 1024
  )
}

async function openRecorder(options, owner) {
  if (!Number.isInteger(options?.slots) || options.slots < 0 || options.slots > 10)
    throw Error('Invalid attachment budget')
  // One active job across all ThreadDeck windows and both clients, released by the OS on exit.
  const lock = net.createServer((c) => c.destroy())
  await new Promise((resolve, reject) =>
    lock.once('error', reject).listen('\\\\.\\pipe\\ThreadDeck.ScreenPrompt.v2', resolve),
  )
  const abort = new AbortController()
  let win, cancel, partition
  try {
    if (owner?.isDestroyed()) return null
    partition = session.fromPartition(`recorder-${randomUUID()}`, { cache: false })
    const url = pathToFileURL(join(__dirname, 'index.html')).href
    win = new BrowserWindow({
      width: 566,
      height: 610,
      minWidth: 340,
      minHeight: 350,
      frame: false,
      transparent: true,
      show: false,
      title: 'Record screen',
      icon: join(__dirname, '../ThreadDeck.ico'),
      backgroundColor: '#00000000',
      webPreferences: {
        session: partition,
        preload: join(__dirname, 'preload.cjs'),
        sandbox: true,
        contextIsolation: true,
        nodeIntegration: false,
        backgroundThrottling: false,
      },
    })
    const contents = win.webContents
    contents.setWindowOpenHandler(() => ({ action: 'deny' }))
    contents.on('will-navigate', (e) => e.preventDefault())
    contents.on('will-attach-webview', (e) => e.preventDefault())
    const allowed = (wc, permission, details) =>
      wc === contents &&
      wc.getURL() === url &&
      permission === 'media' &&
      details?.mediaType !== 'video' &&
      !details?.mediaTypes?.includes('video')
    partition.setPermissionCheckHandler((wc, p, origin, details) => allowed(wc, p, details))
    partition.setPermissionRequestHandler((wc, p, cb, details) => cb(allowed(wc, p, details)))
    let sources = [],
      grant,
      mode = 'setup',
      generation = 0
    partition.setDisplayMediaRequestHandler((req, cb) => {
      const selected = grant
      grant = null
      if (req.frame !== contents.mainFrame || !selected || mode !== 'strip') return cb({})
      cb({ video: selected })
    })
    const handle = (name, fn) =>
      contents.ipc.handle(`recorder:${name}`, (event, ...args) => {
        if (event.senderFrame !== contents.mainFrame || contents.getURL() !== url)
          throw Error('Invalid recorder origin')
        return fn(...args)
      })
    handle('options', () => ({
      slots: options.slots,
      accent: /^#[a-f\d]{6}$/i.test(options.accent) ? options.accent : '#f77c9d',
    }))
    handle('sources', async (type) => {
      if (mode !== 'setup' || !['window', 'screen'].includes(type)) throw Error('Invalid picker')
      const request = ++generation
      const list = await desktopCapturer.getSources({
        types: [type],
        thumbnailSize: { width: 480, height: 270 },
        fetchWindowIcons: type === 'window',
      })
      if (request !== generation || win.isDestroyed()) return []
      sources = list.filter((s) => s.id !== win.getMediaSourceId() && s.id.startsWith(`${type}:`))
      return sources.map((s, i) => ({
        id: s.id,
        title:
          type === 'screen'
            ? `Display ${i + 1}${s.display_id === String(screen.getPrimaryDisplay().id) ? ' · Main' : ''}`
            : s.name,
        image: s.thumbnail.isEmpty() ? null : s.thumbnail.toDataURL(),
        icon: s.appIcon?.resize({ width: 16 }).toDataURL(),
      }))
    })
    handle('strip', async (id) => {
      const source = sources.find((s) => s.id === id)
      if (mode !== 'setup' || !source) throw Error('Select a recording source')
      const type = id.startsWith('screen:') ? 'screen' : 'window'
      const current = await desktopCapturer.getSources({ types: [type], thumbnailSize: { width: 0, height: 0 } })
      grant = current.find((s) => s.id === id && (type === 'window' || s.display_id === source.display_id))
      if (!grant) throw Error('Source closed')
      mode = 'strip'
      sources = []
      const display =
        screen.getAllDisplays().find((d) => String(d.id) === source.display_id) ||
        screen.getDisplayMatching(win.getBounds())
      const { x, y, width } = display.workArea
      win.setMinimumSize(1, 1)
      win.setResizable(false)
      win.setContentProtection(true)
      win.setAlwaysOnTop(true, 'floating')
      // Compact A: 345 × 46 visible pixels, with room for the floating shadow.
      win.setBounds({ x: x + width - 345 - 18 - 24, y: y + 2, width: 393, height: 94 })
    })
    handle('shadow', (outside) => {
      if (mode === 'strip') win.setIgnoreMouseEvents(outside === true, { forward: true })
    })
    handle('restore', (review) => {
      grant = null
      mode = review ? 'review' : 'setup'
      win.setIgnoreMouseEvents(false)
      const area = screen.getDisplayMatching(win.getBounds()).workArea
      win.setAlwaysOnTop(false)
      win.setContentProtection(false)
      win.setResizable(true)
      win.setMinimumSize(340, 350)
      const width = Math.min(review ? 780 : 566, area.width),
        height = Math.min(review ? 760 : 610, area.height)
      win.setBounds({
        x: area.x + Math.floor((area.width - width) / 2),
        y: area.y + Math.floor((area.height - height) / 2),
        width,
        height,
      })
      win.focus()
    })
    handle('speech', (pcm) => {
      if (mode !== 'review') throw Error('No recording')
      return transcribe(pcm, abort.signal)
    })
    return await new Promise((resolve, reject) => {
      cancel = () => resolve(null)
      app.once('before-quit', cancel)
      owner?.once('destroyed', cancel)
      owner?.once('did-start-navigation', cancel)
      handle('finish', (result) => {
        if (result === null) return cancel()
        if (mode !== 'review' || !validate(result, options.slots)) throw Error('Invalid reviewed prompt')
        resolve(result)
      })
      contents.once('render-process-gone', () => reject(Error('Recorder stopped')))
      win.on('close', (e) => {
        e.preventDefault()
        contents.send('recorder:close')
      })
      win.once('closed', cancel)
      win.loadURL(url).then(() => {
        if (!win.isDestroyed()) win.show()
      }, reject)
    })
  } finally {
    if (cancel) {
      app.removeListener('before-quit', cancel)
      owner?.removeListener('destroyed', cancel)
      owner?.removeListener('did-start-navigation', cancel)
    }
    abort.abort()
    if (win && !win.isDestroyed()) win.destroy()
    partition?.setDisplayMediaRequestHandler(null)
    partition?.setPermissionCheckHandler(null)
    partition?.setPermissionRequestHandler(null)
    lock.close()
  }
}
module.exports = { openRecorder }
