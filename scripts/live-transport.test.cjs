const { test } = require('node:test')
const assert = require('node:assert/strict')
const { EventEmitter } = require('node:events')
const { desktopLive } = require('../electron/live-transport.cjs')

function fixture(request) {
  const ipcMain = new EventEmitter(), handlers = new Map()
  ipcMain.handle = (name, handler) => handlers.set(name, handler)
  const windows = { dashboard: event => event.trusted && event.senderFrame === event.sender.mainFrame }
  const live = desktopLive({ ipcMain, windows, origin: 'http://127.0.0.1:43127', request, retryMs: 5 })
  const client = () => {
    const sender = new EventEmitter(), messages = []
    sender.mainFrame = {}; sender.isDestroyed = () => false
    sender.send = (name, message) => messages.push(message)
    const event = { trusted: true, sender, senderFrame: sender.mainFrame }
    return { sender, event, messages, subscribe: () => ipcMain.emit('live-snapshot-subscribe', event), unsubscribe: () => ipcMain.emit('live-snapshot-unsubscribe', event) }
  }
  return { ipcMain, handlers, live, client }
}
const tick = () => new Promise(resolve => setImmediate(resolve))

test('four windows share one native event stream, replay latest state and clean up on navigation', async () => {
  let calls = 0, stream, signal
  const f = fixture(async (url, options) => {
    calls++; signal = options.signal
    assert.equal(url, 'http://127.0.0.1:43127/api/events')
    return new Response(new ReadableStream({ start(controller) { stream = controller; signal.addEventListener('abort', () => controller.error(new Error('aborted')), { once: true }) } }))
  })
  try {
    const clients = Array.from({ length: 4 }, f.client)
    clients.forEach(c => c.subscribe()); await tick()
    assert.equal(calls, 1)
    // Exercise framing split across chunks, including a UTF-8 character.
    const frame = new TextEncoder().encode('retry: 1000\n\nevent: snapshot\ndata: {"title":"café"}\n\n')
    stream.enqueue(frame.subarray(0, frame.length - 5)); stream.enqueue(frame.subarray(frame.length - 5)); await tick()
    clients.forEach(c => assert.deepEqual(c.messages.at(-1), { snapshot: { title: 'café' } }))
    const extra = f.client(); extra.subscribe()
    assert.deepEqual(extra.messages.at(-1), { snapshot: { title: 'café' } })
    clients.forEach(c => c.sender.emit('did-start-navigation', {}, 'http://127.0.0.1:43127/', false, true))
    assert.equal(signal.aborted, false)
    extra.unsubscribe(); await tick()
    assert.equal(signal.aborted, true)
    assert.equal(extra.sender.listenerCount('destroyed'), 0)
  } finally { f.live.stop() }
})

test('native conversation requests are cancellable, owned by sender and strictly read-only', async () => {
  const calls = []
  const f = fixture((url, options) => new Promise((resolve, reject) => {
    calls.push({ url, options, resolve }); options.signal.addEventListener('abort', () => reject(new Error('aborted')), { once: true })
  }))
  try {
    const a = f.client(), b = f.client(), changes = f.handlers.get('live-changes')
    for (const args of [[1, 'bad', ''], [1, '100000000000000001', 'x'.repeat(201)], [{}, '100000000000000001', '']]) {
      await assert.rejects(changes(a.event, ...args), /Invalid/)
    }
    await assert.rejects(changes({ ...a.event, trusted: false }, 1, '100000000000000001', ''), /Invalid/)
    assert.equal(calls.length, 0)
    const pending = changes(a.event, 1, '100000000000000001', 'cursor:&?')
    assert.equal(calls[0].url, 'http://127.0.0.1:43127/api/chat/threads/100000000000000001/changes?cursor=cursor%3A%26%3F')
    assert.equal(calls[0].options.redirect, 'error')
    f.ipcMain.emit('live-changes-cancel', b.event, 1)
    assert.equal(calls[0].options.signal.aborted, false)
    f.ipcMain.emit('live-changes-cancel', a.event, 1)
    assert.equal((await pending).status, 499)
    const next = changes(a.event, 2, '100000000000000001', '')
    calls[1].resolve(new Response(JSON.stringify({ changes: [] }), { status: 200 }))
    assert.deepEqual(await next, { status: 200, body: { changes: [] } })
    const abandoned = changes(a.event, 3, '100000000000000001', '')
    a.sender.emit('destroyed')
    assert.equal((await abandoned).status, 499)
  } finally { f.live.stop() }
})

test('failed snapshot streams report failure and reconnect without adding per-window streams', async () => {
  let calls = 0
  const f = fixture(async url => {
    if (url.endsWith('/api/snapshot')) throw new Error('offline')
    calls++
    if (calls === 1) throw new Error('offline')
    return new Response(new ReadableStream({ start(controller) { controller.enqueue(new TextEncoder().encode('event: snapshot\ndata: {"ready":true}\n\n')) } }))
  })
  try {
    const a = f.client(); a.subscribe(); await tick()
    assert.deepEqual(a.messages.at(-1), { error: true })
    await new Promise(resolve => setTimeout(resolve, 30))
    assert.equal(calls, 2)
    assert.deepEqual(a.messages.at(-1), { snapshot: { ready: true } })
  } finally { f.live.stop() }
})

test('SSE outages reconcile through one native HTTP fallback for all windows', async () => {
  let reads = 0
  const f = fixture(async url => {
    if (url.endsWith('/api/events')) return new Response('', { status: 404 })
    reads++
    return new Response(JSON.stringify({ ready: true }))
  })
  try {
    const clients = Array.from({ length: 4 }, f.client)
    clients.forEach(c => c.subscribe()); await tick()
    assert.equal(reads, 1)
    clients.forEach(c => assert.deepEqual(c.messages.at(-1), { snapshot: { ready: true } }))
  } finally { f.live.stop() }
})
