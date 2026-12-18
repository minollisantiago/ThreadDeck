// Actual Electron renderer + read-only synthetic API. No registration or prompts.
import { build } from 'vite'
import { chromium } from '@playwright/test'
import { createServer } from 'node:http'
import { readFile, mkdir, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
const root = fileURLToPath(new URL('../../../', import.meta.url))
const out = '/tmp/opencode/rune-dialog-reference'
await mkdir(out, { recursive: true })
await build({ root, build: { outDir: path.join(out, 'build'), emptyOutDir: true } })
const server = createServer(async (req, res) => {
  try {
    const url = new URL(req.url, 'http://localhost'), directory = path.join(out, 'build')
    const file = path.resolve(directory, `.${url.pathname === '/' ? '/index.html' : url.pathname}`)
    if (!file.startsWith(directory + '/')) { res.writeHead(403).end(); return }
    res.setHeader('Content-Type', ({ '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.woff2': 'font/woff2' })[path.extname(file)] || 'application/octet-stream')
    res.end(await readFile(file))
  } catch { res.writeHead(404).end() }
})
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
const browser = await chromium.launch({ headless: true })
const values = {}
try {
  for (const mode of ['dark', 'light']) {
    const page = await browser.newPage({ viewport: { width: 1440, height: 940 }, deviceScaleFactor: 1 })
    await page.addInitScript(mode => { window.EventSource = undefined; localStorage.setItem('threaddeck:appearance', JSON.stringify(mode)) }, mode)
    const projectId = '100000000000000100', now = Date.now()
    const session = { id: 'ses_fixture', title: 'Dialog fixture', projectId, threadId: '1580548865910898688', guildId: null, status: 'working', updatedAt: now, responseAt: null, agentCount: 1 }
    await page.route('**/api/**', async route => {
      if (route.request().method() !== 'GET') throw new Error('Reference capture attempted a mutation')
      const pathname = new URL(route.request().url()).pathname
      const value = pathname === '/api/snapshot' ? { projects: [{ id: projectId, name: 'Fixture', directory: '/fixture', sessions: [session] }], health: 'connected', lastSuccessAt: now, checkedAt: now, attentionAvailable: true, inventoryLimited: false, message: '' }
        : pathname === '/api/projects/browse' ? { directory: '/srv/projects', parent: '/srv', registered: null, locations: ['/srv/projects', '/home/operator'], guilds: ['100000000000000999'], entries: [{ name: 'threaddeck', directory: '/srv/projects/threaddeck', repository: true, registered: null }, { name: 'notes', directory: '/srv/projects/notes', repository: false, registered: null }] }
          : pathname === '/api/chat/profile' ? { profile: null }
            : pathname === '/api/chat/info' ? { protocol: 1, actor: 'local-operator', kimakiVersion: 'fixture', capabilities: ['history', 'prompt', 'abort'] }
              : pathname.endsWith('/messages') ? { messages: [], before: null, cursor: 'fixture', stale: false }
                : pathname.endsWith('/changes') ? { cursor: 'fixture', stale: false, resync: false, changes: [] }
                  : { plugins: [], schedules: [], proposals: [] }
      await route.fulfill({ json: value })
    })
    await page.goto(`http://127.0.0.1:${server.address().port}`)
    await page.getByRole('button', { name: 'All sessions', exact: true }).click()
    const project = page.locator('.project-toggle').first()
    if (await project.getAttribute('aria-expanded') !== 'true') await project.click()
    await page.locator('.session-title').first().waitFor()
    async function capture(name, selectors) {
      await page.evaluate(() => document.fonts.ready)
      await page.waitForTimeout(350)
      values[`${name}-${mode}`] = await page.evaluate(selectors => Object.fromEntries(selectors.map(selector => {
        const el = document.querySelector(selector), s = el && getComputedStyle(el)
        return [selector, el && { rect: el.getBoundingClientRect().toJSON(), font: s.font, padding: s.padding, margin: s.margin, gap: s.gap, border: s.border, radius: s.borderRadius, color: s.color, background: s.backgroundColor }]
      })), selectors)
      await page.screenshot({ path: `${out}/${name}-${mode}.png` })
    }
    await page.keyboard.press('Control+n')
    await page.getByRole('dialog', { name: 'New thread / OpenCode session' }).waitFor()
    await capture('new-session', ['.chat-session-finder', '.chat-session-finder header', '.chat-session-finder header input', '.chat-finder-results button', '.chat-session-finder footer', '.chat-finder-keybindings kbd'])
    await page.keyboard.press('Escape')
    await page.keyboard.press('Control+j')
    await page.getByRole('button', { name: 'Add project & start session' }).waitFor()
    await capture('discovery', ['.chat-session-finder', '.chat-project-browser header', '.chat-project-browser > p', '.chat-project-browser form', '.chat-project-browser form input', '.chat-project-browser nav', '.chat-finder-results button', '.chat-project-browser footer'])
    await page.keyboard.press('Escape')
    await page.locator('.session-row').first().click({ button: 'right' })
    await page.getByRole('menuitem', { name: 'Rename…' }).click()
    await capture('rename', ['.rename-session-dialog', '.rename-session-dialog h2', '.rename-session-dialog p', '.rename-session-dialog label', '.rename-session-dialog input', '.rename-session-actions', '.rename-session-actions button'])
    await page.close()
  }
  await writeFile(`${out}/computed.json`, JSON.stringify(values, null, 2))
} finally { await browser.close(); server.close() }
