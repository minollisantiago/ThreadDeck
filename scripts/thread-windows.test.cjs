const { test } = require('node:test')
const assert = require('node:assert/strict')
const { EventEmitter } = require('node:events')
const { threadWindows } = require('../electron/thread-windows.cjs')
const { installAudioPermissions } = require('../electron/audio-permissions.cjs')

function fixture() {
  const created = [], configured = []
  class Window extends EventEmitter {
    constructor(options) {
      super(); this.options = options; created.push(this)
      this.webContents = new EventEmitter()
      this.webContents.mainFrame = { url: 'http://127.0.0.1:43127/' }
      this.webContents.send = (...args) => { this.message = args }
    }
    async loadURL(url) { this.url = url; this.webContents.mainFrame.url = url; if (this.fail) throw new Error('offline') }
    isDestroyed() { return Boolean(this.destroyed) }
    isMinimized() { return Boolean(this.minimized) }
    isFocused() { return Boolean(this.focused) }
    isVisible() { return Boolean(this.visible) }
    restore() { this.minimized = false }
    show() { this.visible = true }
    focus() { this.focused = true }
    destroy() { this.destroyed = true; this.emit('closed') }
  }
  const manager = threadWindows({ BrowserWindow: Window, origin: 'http://127.0.0.1:43127', options: () => ({ frame: false, webPreferences: { sandbox: true } }), configure: window => configured.push(window) })
  const main = manager.register(new Window())
  const event = window => ({ sender: window.webContents, senderFrame: window.webContents.mainFrame })
  return { manager, main, created, configured, event, Window }
}

test('thread windows are isolated, deduplicated, restored, cleaned up, and reopenable', async () => {
  const { manager, main, created, configured, event } = fixture()
  assert.equal(await manager.open(event(main), 'ses_a&?#'), true)
  const child = created[1]
  assert.equal(new URL(child.url).searchParams.get('thread-window'), 'ses_a&?#')
  assert.equal(child.options.frame, false)
  assert.equal(child.options.webPreferences.sandbox, true)
  assert.equal(configured[0], child)
  child.minimized = true
  await manager.open(event(main), 'ses_a&?#')
  assert.equal(created.length, 2)
  assert.equal(child.minimized, false)
  assert.equal(child.focused, true)
  manager.viewing(child, 'ses_a&?#')
  assert.equal(manager.focusedSession(), 'ses_a&?#')
  child.webContents.emit('did-start-loading')
  assert.equal(manager.focusedSession(), null)
  child.destroy()
  assert.equal(manager.dashboard(event(child)), null)
  await manager.open(event(main), 'ses_a&?#')
  assert.equal(created.length, 3)
  manager.close()
  assert.equal(created[2].destroyed, true)
  assert.equal(main.destroyed, undefined)
})

test('IPC rejects external pages, subframes, unregistered senders, and invalid session IDs', async () => {
  const { manager, main, created, event } = fixture()
  for (const id of [null, {}, '', ' ', 'x'.repeat(257)]) assert.equal(await manager.open(event(main), id), false)
  assert.equal(await manager.open({ sender: main.webContents, senderFrame: { url: 'http://127.0.0.1:43127/' } }, 'a'), false)
  assert.equal(await manager.open({ sender: {}, senderFrame: main.webContents.mainFrame }, 'a'), false)
  for (const url of ['file:///startup.html', 'https://evil.example/', 'http://127.0.0.1:43127.evil.example/']) {
    main.webContents.mainFrame.url = url
    assert.equal(await manager.open(event(main), 'a'), false)
  }
  assert.equal(created.length, 1)
})

test('failed navigation destroys the partial window and permits retry', async t => {
  const { manager, main, created, event, Window } = fixture()
  t.mock.method(console, 'error', () => {})
  Window.prototype.fail = true
  assert.equal(await manager.open(event(main), 'a'), false)
  assert.equal(created[1].destroyed, true)
  delete Window.prototype.fail
  assert.equal(await manager.open(event(main), 'a'), true)
  manager.broadcast('desktop-preferences', { sounds: false })
  assert.deepEqual(main.message, ['desktop-preferences', { sounds: false }])
  assert.deepEqual(created[2].message, main.message)
  assert.equal(created[1].message, undefined)
})

test('shared Session permissions accept both registered windows without replacing the handler', async () => {
  const { manager, main, created, event } = fixture()
  await manager.open(event(main), 'a')
  const child = created[1], handlers = {}
  main.webContents.session = {
    setPermissionRequestHandler: handler => { handlers.request = handler },
    setPermissionCheckHandler: handler => { handlers.check = handler },
  }
  for (const window of [main, child]) window.webContents.getURL = () => window.webContents.mainFrame.url
  installAudioPermissions(main, 'http://127.0.0.1:43127', contents => Boolean(manager.sender({ sender: contents, senderFrame: contents?.mainFrame })))
  const details = { isMainFrame: true, mediaType: 'audio' }
  for (const window of [main, child]) {
    assert.equal(handlers.check(window.webContents, 'media', 'http://127.0.0.1:43127', details), true)
    assert.equal(handlers.check(window.webContents, 'media', 'http://127.0.0.1:43127', { ...details, mediaType: 'video' }), false)
    assert.equal(handlers.check(window.webContents, 'media', 'http://127.0.0.1:43127', { ...details, isMainFrame: false }), false)
    let allowed
    handlers.request(window.webContents, 'media', value => { allowed = value }, { isMainFrame: true, requestingUrl: window.webContents.getURL(), mediaTypes: ['audio'] })
    assert.equal(allowed, true)
    handlers.request(window.webContents, 'media', value => { allowed = value }, { isMainFrame: true, requestingUrl: window.webContents.getURL(), mediaTypes: ['audio', 'video'] })
    assert.equal(allowed, false)
  }
  child.destroy()
  assert.equal(handlers.check(child.webContents, 'media', 'http://127.0.0.1:43127', details), false)
})
