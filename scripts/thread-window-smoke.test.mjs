// Real Electron + built renderer, isolated fake backend and user-data directory.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createServer } from 'node:http'
import { readFile, mkdtemp, rm } from 'node:fs/promises'
import path from 'node:path'
import { _electron as electron, expect } from '@playwright/test'

test('native thread window renders chat only and owns its window controls', { timeout: 60_000, skip: process.platform !== 'linux' }, async () => {
  const userData = await mkdtemp('/tmp/opencode/threaddeck-electron-')
  const session = { id: 'ses_native', threadId: '100000000000000001', projectId: 'project', guildId: null, title: 'Native thread', status: 'input', agentCount: 0, updatedAt: Date.now() }
  const submissions = []
  const server = createServer(async (request, response) => {
    const pathname = new URL(request.url, 'http://localhost').pathname
    const json = value => { response.setHeader('Content-Type', 'application/json'); response.end(JSON.stringify(value)) }
    if (pathname === '/api/snapshot') return json({ health: 'connected', checkedAt: Date.now(), lastSuccessAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null, projects: [{ id: 'project', name: 'Project', directory: '/fixture', sessions: [session] }] })
    if (pathname === '/api/chat/info') return json({ protocol: 1, kimakiVersion: '1.4.0', actor: 'local-operator', capabilities: ['history', 'prompt', 'catalog'] })
    if (pathname.endsWith('/messages')) return json({ cursor: 'native:0', before: null, stale: false, messages: [{ id: '100000000000000002', channel_id: session.threadId, author: { id: 'bot', username: 'Kimaki', bot: true }, timestamp: new Date().toISOString(), content: 'Native window transcript' }] })
    if (pathname.endsWith('/catalog')) return json({ entries: [] })
    if (pathname.endsWith('/changes')) return // Keep the synthetic long poll pending.
    if (pathname === '/api/chat/submit') {
      let body = ''; for await (const chunk of request) body += chunk
      const input = JSON.parse(body); submissions.push(input)
      response.statusCode = 202
      return json({ id: input.requestId, state: 'accepted', messageIds: [], updatedAt: Date.now() })
    }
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
    await main.getByRole('button', { name: 'Native thread', exact: true }).click()
    await expect(main.getByRole('textbox', { name: 'Write a prompt' })).toBeVisible()
    const launched = app.waitForEvent('window')
    await main.getByRole('button', { name: 'Native thread', exact: true }).click({ button: 'right' })
    await main.getByRole('menuitem', { name: 'Open thread in a separate window' }).click()
    const child = await launched
    await expect(child.getByText('Native window transcript', { exact: true })).toBeVisible()
    await expect(child.getByRole('textbox', { name: 'Write a prompt' })).toBeVisible()
    await expect(child.getByRole('button', { name: 'Open local app preview' })).toHaveCount(0)
    await expect(child.locator('.chat-sidebar-slot, .chat-manager, .chat-resizer, .chat-sidebar-toggle')).toHaveCount(0)
    await expect(child.getByRole('button', { name: 'Send', exact: true })).toBeVisible()
    await expect(child).toHaveTitle('Native thread — ThreadDeck')
    const childWindow = await app.browserWindow(child)
    for (const width of [430, 960, 1600]) {
      await childWindow.evaluate((window, width) => window.setBounds({ width, height: 800 }), width)
      await expect(child.locator('.detached-workspace')).toHaveCSS('padding', '0px')
      await expect(child.locator('.catch-up-workspace')).toHaveCSS('border-radius', '0px')
      await expect(child.locator('.catch-up-workspace')).toHaveCSS('border-width', '0px')
      await expect.poll(() => child.locator('.catch-up-workspace').evaluate(pane => {
        const bounds = pane.getBoundingClientRect(), titlebar = document.querySelector('.desktop-titlebar').getBoundingClientRect()
        return Math.max(Math.abs(bounds.left), Math.abs(innerWidth - bounds.right), Math.abs(bounds.top - titlebar.bottom), Math.abs(innerHeight - bounds.bottom))
      })).toBeLessThan(1)
    }
    // Main-window cards retain their existing borders, rounding and gutters.
    await expect(main.locator('.rounded-workspace')).toHaveCSS('padding', '12px')
    await expect(main.locator('.catch-up-workspace')).toHaveCSS('border-radius', '14px')
    await expect(main.locator('.catch-up-workspace')).toHaveCSS('border-width', '1px')
    await main.evaluate(() => localStorage.setItem('threaddeck:appearance', JSON.stringify('light')))
    await expect(child.locator('html')).toHaveAttribute('data-appearance', 'light')
    await child.reload()
    await expect(child.getByText('Native window transcript', { exact: true })).toBeVisible()
    await expect(child.getByRole('button', { name: 'Open local app preview' })).toHaveCount(0)
    await expect(child.locator('.catch-up-workspace')).toHaveCSS('border-radius', '0px')
    await main.getByRole('button', { name: 'Open thread in a separate window' }).click()
    assert.equal(app.windows().length, 2)
    await child.getByRole('textbox', { name: 'Write a prompt' }).fill('Sent from detached window')
    await child.getByRole('button', { name: 'Send', exact: true }).click()
    await expect.poll(() => submissions.length).toBe(1)
    assert.equal(submissions[0].threadId, session.threadId)
    await child.getByRole('button', { name: 'Close window', exact: true }).click()
    await expect.poll(() => app.windows().length).toBe(1)
    await expect(main.getByRole('textbox', { name: 'Write a prompt' })).toBeVisible()
  } finally {
    await app?.close()
    server.closeAllConnections(); await new Promise(resolve => server.close(resolve))
    await rm(userData, { recursive: true, force: true })
  }
})
