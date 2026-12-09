// Real built React UI -> production /api/search handler -> real persistent worker.
// Isolated scratch history and loopback fixtures only; never starts the bot.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createServer } from 'node:http'
import { mkdtemp, rm, readFile } from 'node:fs/promises'
import path from 'node:path'
import { chromium, expect } from '@playwright/test'
import { ConversationSearch } from '../server/search.ts'
import { ConversationSearchWorker } from '../server/search-worker.ts'
import { apiHandler } from '../server/http.ts'

test('in-app history search uses worker-owned cached history and survives repeated queries/reopen', { timeout: 30_000 }, async () => {
  const directory = await mkdtemp('/tmp/opencode/threaddeck-search-app-')
  let browser, worker, server
  try {
    const filename = path.join(directory, 'search.sqlite'), seed = new ConversationSearch(filename)
    seed.replace({ id: 'ses_cached', title: 'Worker cached conversation', project: 'Fixture', threadId: '100000000000000001', guildId: '100000000000000002', updatedAt: 1 }, ['Hidden electron loading regression in cached history.'])
    await seed.stop()
    worker = new ConversationSearchWorker(filename)
    const snapshot = { projects: [{ id: 'fixture', name: 'Fixture', directory: '/fixture', sessions: [] }],
      health: 'connected', checkedAt: Date.now(), lastSuccessAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null }
    const listeners = new Set()
    server = createServer()
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
    const port = server.address().port, base = `http://127.0.0.1:${port}`
    let searchRequests = 0
    const api = apiHandler({ read: () => snapshot, subscribe: listener => { listeners.add(listener); return () => listeners.delete(listener) } }, port, worker)
    server.on('request', (request, response) => {
      if (request.url.startsWith('/api/chat/')) {
        const info = { protocol: 1, kimakiVersion: '1.4.0', actor: 'local-operator', capabilities: ['history', 'catalog'] }
        response.writeHead(request.url === '/api/chat/info' ? 200 : 503, { 'Content-Type': 'application/json' }).end(JSON.stringify(request.url === '/api/chat/info' ? info : { error: 'Isolated fixture' })); return
      }
      if (request.url.startsWith('/api/search')) searchRequests++
      if (api(request, response)) return
      void (async () => {
        try {
          const pathname = new URL(request.url, base).pathname
          const filename = pathname.startsWith('/assets/') || pathname.startsWith('/fonts/') ? pathname.slice(1) : 'index.html'
          const types = { '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2', '.svg': 'image/svg+xml', '.html': 'text/html' }
          response.setHeader('Content-Type', types[path.extname(filename)] || 'application/octet-stream')
          response.end(await readFile(path.resolve('dist', filename)))
        } catch { response.writeHead(404).end() }
      })()
    })
    browser = await chromium.launch({ headless: true })
    const page = await browser.newPage()
    await page.goto(base)
    await page.getByRole('button', { name: 'Advanced search', exact: true }).click()
    await page.getByRole('button', { name: /^Search conversation history/ }).click()
    const input = page.getByRole('textbox', { name: 'Search conversation history' })
    await input.fill('electron load')
    await expect(page.getByRole('link', { name: 'Worker cached conversation', exact: true })).toBeVisible()
    await expect(page.getByText('1 conversations indexed', { exact: false })).toBeVisible()
    await input.fill('zzzzzz')
    await expect(page.getByText('No matching conversations. Try different words or a shorter phrase.')).toBeVisible()
    await input.fill('wrkrcchd')
    await expect(page.getByRole('link', { name: 'Worker cached conversation', exact: true })).toBeVisible()
    await page.getByRole('button', { name: 'Close conversation search' }).click()
    assert.ok(searchRequests >= 3)
    assert.equal((await fetch(`${base}/api/snapshot`)).status, 200)
    await page.reload()
    await page.getByRole('button', { name: 'Advanced search', exact: true }).click()
    await page.getByRole('button', { name: /^Search conversation history/ }).click()
    await page.getByRole('textbox', { name: 'Search conversation history' }).fill('electron')
    await expect(page.getByRole('link', { name: 'Worker cached conversation', exact: true })).toBeVisible()
  } finally {
    await browser?.close()
    await worker?.stop()
    if (server) await new Promise(resolve => { server.close(resolve); server.closeAllConnections() })
    await rm(directory, { recursive: true, force: true })
  }
})
