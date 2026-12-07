// Exercise the built rail through Electron's real contextBridge, not a browser stub.
import { test } from 'node:test'
import { createServer } from 'node:http'
import { readFile, mkdtemp, rm } from 'node:fs/promises'
import path from 'node:path'
import { _electron as electron, expect } from '@playwright/test'

test('workspace rail opens local app preview through the isolated Electron bridge', { timeout: 30_000, skip: process.platform !== 'linux' }, async () => {
  const userData = await mkdtemp('/tmp/opencode/threaddeck-rail-')
  const server = createServer(async (request, response) => {
    const pathname = new URL(request.url, 'http://localhost').pathname
    if (pathname === '/api/snapshot') {
      response.setHeader('Content-Type', 'application/json')
      response.end(JSON.stringify({ health: 'connected', checkedAt: Date.now(), lastSuccessAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null, projects: [] }))
      return
    }
    if (pathname === '/api/events') return
    if (pathname.startsWith('/api/')) { response.writeHead(404).end(); return }
    try {
      const file = pathname.startsWith('/assets/') || pathname.startsWith('/fonts/') ? pathname.slice(1) : 'index.html'
      const content = await readFile(path.resolve('dist', file))
      response.setHeader('Content-Type', file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.woff2') ? 'font/woff2' : 'text/html')
      response.end(content)
    } catch { response.writeHead(404).end() }
  })
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
  let app
  try {
    app = await electron.launch({ args: ['electron/main.cjs', '--no-sandbox', '--ozone-platform=headless', `--dashboard-port=${server.address().port}`], env: { ...process.env, XDG_CONFIG_HOME: userData, HOME: userData } })
    const main = await app.firstWindow()
    await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setBounds({ width: 1440, height: 1050 }))
    const errors = []
    main.on('pageerror', error => errors.push(error.message))
    await main.getByRole('navigation', { name: 'Workspace controls', exact: true }).getByRole('button', { name: 'Open local app preview', exact: true }).click({ timeout: 10_000 })
    await expect.poll(() => app.windows().some(page => page.url().endsWith('app-preview.html')), { timeout: 5000, message: 'Preview window must open; renderer errors: ' + errors.join('; ') }).toBe(true)
    const preview = app.windows().find(page => page.url().endsWith('app-preview.html'))
    await expect(preview.locator('#empty-state')).toBeVisible()
  } finally {
    await app?.close()
    server.closeAllConnections()
    await new Promise(resolve => server.close(resolve))
    await rm(userData, { recursive: true, force: true })
  }
})
