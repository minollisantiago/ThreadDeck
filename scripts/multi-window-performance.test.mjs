// The actual renderer + Electron networking, not mocked browser fetch calls.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createServer } from 'node:http'
import { readFile, mkdtemp, rm } from 'node:fs/promises'
import path from 'node:path'
import { _electron as electron, expect } from '@playwright/test'

for (const count of [4, 8]) test(`${count} windows leave image/history requests responsive`, { timeout: 60_000, skip: process.platform !== 'linux' }, async () => {
  const userData = await mkdtemp('/tmp/opencode/threaddeck-perf-')
  const sessions = Array.from({ length: count }, (_, i) => ({ id: `ses_perf_${i}`, threadId: String(100000000000000001n + BigInt(i)), projectId: 'project', guildId: null, title: `Performance thread ${i}`, status: 'input', agentCount: 0, updatedAt: Date.now() }))
  const snapshot = () => ({ health: 'connected', checkedAt: Date.now(), lastSuccessAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null, projects: [{ id: 'project', name: 'Project', directory: '/fixture', sessions }] })
  let streams = 0
  const polls = new Set()
  const server = createServer(async (request, response) => {
    const pathname = new URL(request.url, 'http://localhost').pathname
    const json = value => { response.setHeader('Content-Type', 'application/json'); response.end(JSON.stringify(value)) }
    if (pathname === '/api/snapshot') return json(snapshot())
    if (pathname === '/api/events') {
      streams++
      response.writeHead(200, { 'Content-Type': 'text/event-stream' })
      response.write(`event: snapshot\ndata: ${JSON.stringify(snapshot())}\n\n`)
      response.on('close', () => streams--)
      return
    }
    if (pathname === '/api/chat/info') return json({ protocol: 1, kimakiVersion: '1.4.0', actor: 'local-operator', capabilities: ['history', 'changes', 'prompt', 'catalog'] })
    if (pathname.endsWith('/catalog')) return json({ entries: [] })
    if (pathname.endsWith('/changes')) {
      const threadId = pathname.split('/')[4]
      polls.add(response); response.on('close', () => polls.delete(response))
      // Hold conversations open, just like an idle real bridge.
      response.threadId = threadId
      return
    }
    if (pathname.endsWith('/messages')) {
      const threadId = pathname.split('/')[4]
      return json({ cursor: 'perf:0', before: null, stale: false, messages: [{ id: '100000000000000020', channel_id: threadId, author: { id: 'bot', username: 'Kimaki', bot: true }, timestamp: new Date().toISOString(), content: `Transcript ${threadId}` }] })
    }
    if (pathname === '/perf-image.svg') {
      response.writeHead(200, { 'Content-Type': 'image/svg+xml', 'Cache-Control': 'no-store' })
      response.end('<svg xmlns="http://www.w3.org/2000/svg" width="640" height="320"><rect width="640" height="320" fill="black"/></svg>')
      return
    }
    if (pathname.startsWith('/api/')) { response.writeHead(404).end(); return }
    try {
      const file = pathname.startsWith('/assets/') || pathname.startsWith('/fonts/') ? pathname.slice(1) : 'index.html'
      response.setHeader('Content-Type', file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.woff2') ? 'font/woff2' : 'text/html')
      response.end(await readFile(path.resolve('dist', file)))
    } catch { response.writeHead(404).end() }
  })
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
  let app
  try {
    app = await electron.launch({ args: [process.env.THREADDECK_PERF_ENTRY || 'electron/main.cjs', '--no-sandbox', '--ozone-platform=headless', `--dashboard-port=${server.address().port}`], env: { ...process.env, XDG_CONFIG_HOME: userData, HOME: userData } })
    const main = await app.firstWindow()
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setBounds({ width: 1440, height: 1050 }))
    await main.getByRole('button', { name: sessions[0].title, exact: true }).click()
    await expect(main.getByRole('textbox', { name: 'Write a prompt' })).toBeVisible()
    // Sequentially open detached views; every window must finish loading.
    for (const session of sessions.slice(1)) {
      assert.equal(await main.evaluate(id => Promise.race([
        window.threaddeckDesktop.openThreadWindow(id),
        new Promise((_, reject) => setTimeout(() => reject(new Error('Thread window stalled for over 2.5 seconds')), 2500)),
      ]), session.id), true)
    }
    const pages = app.windows()
    assert.equal(pages.length, count)
    for (const page of pages) await expect(page.getByRole('textbox', { name: 'Write a prompt' })).toBeVisible()
    await expect.poll(() => polls.size).toBeGreaterThanOrEqual(2)
    const measurements = await Promise.all(pages.map(page => page.evaluate(async () => {
      const start = performance.now()
      const image = new Image()
      image.src = `/perf-image.svg?t=${Math.random()}`
      await Promise.all([
        image.decode(),
        fetch('/api/snapshot', { signal: AbortSignal.timeout(1500) }).then(response => response.json()),
      ])
      return Math.round(performance.now() - start)
    })))
    assert.ok(measurements.every(ms => ms < 1500), JSON.stringify(measurements))
    console.log(`${count}-window image + history probe (ms): ${measurements.join(', ')}`)
    await expect.poll(() => polls.size).toBe(count)
    assert.equal(streams, 1, 'Dashboard event stream must be shared, not one per window')
    // Deliver real live changes through IPC and verify every UI updates.
    for (const response of [...polls]) {
      response.setHeader('Content-Type', 'application/json')
      response.end(JSON.stringify({ cursor: 'perf:1', resync: false, stale: false, changes: [{ type: 'upsert', message: { id: '100000000000000030', channel_id: response.threadId, timestamp: new Date().toISOString(), author: { id: 'bot', username: 'Kimaki', bot: true }, content: 'Live performance update' } }] }))
    }
    for (const page of pages) await expect(page.getByText('Live performance update', { exact: true })).toBeVisible()
    // Reload must release its subscriptions and establish exactly one replacement.
    await pages[3].reload()
    await expect(pages[3].getByRole('textbox', { name: 'Write a prompt' })).toBeVisible()
    await expect.poll(() => polls.size).toBe(count)
    assert.equal(streams, 1)
  } finally {
    await app?.close()
    server.closeAllConnections(); await new Promise(resolve => server.close(resolve))
    await rm(userData, { recursive: true, force: true })
  }
})
