// Capture the actual Electron renderer source with synthetic HTTP fixtures only.
import { build } from 'vite'
import { chromium } from '@playwright/test'
import { createServer } from 'node:http'
import { readFile, mkdir, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
const root = fileURLToPath(new URL('../../../', import.meta.url))
const output = '/tmp/opencode/rune-ui-reference'
await mkdir(output, { recursive: true })
await build({ root, build: { outDir: path.join(output, 'build'), emptyOutDir: true } })
const server = createServer(async (req, res) => {
  try {
    const pathname = new URL(req.url, 'http://localhost').pathname
    const file = path.resolve(output, 'build', `.${pathname === '/' ? '/index.html' : pathname}`)
    if (!file.startsWith(path.join(output, 'build') + '/')) { res.writeHead(403).end(); return }
    const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2' }
    res.writeHead(200, { 'Content-Type': types[path.extname(file)] || 'application/octet-stream' }).end(await readFile(file))
  } catch { res.writeHead(404).end() }
})
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
const browser = await chromium.launch({ headless: true })
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 940 }, deviceScaleFactor: 1 })
  await page.addInitScript(() => { window.EventSource = undefined; localStorage.setItem('threaddeck:appearance', JSON.stringify('dark')) })
  const projectId = '100000000000000100', now = Date.now()
  let sessions = ['Native composer fixture', 'Draft isolation fixture'].map((title, i) => ({ id: `fixture-${i}`, title, projectId,
    threadId: String(BigInt('1580548865910898688') + BigInt(i)), status: 'idle', updatedAt: now - i * 1000, responseAt: null, guildId: null, agentCount: 0 }))
  await page.route('**/api/**', async route => {
    if (route.request().method() !== 'GET') { await route.fulfill({ status: 405, json: { error: 'Fixture is read-only' } }); return }
    const pathname = new URL(route.request().url()).pathname
    const data = pathname === '/api/snapshot' ? { projects: [{ id: projectId, name: 'Fixture', directory: '/fixture', sessions }],
      health: 'connected', lastSuccessAt: now, checkedAt: now, attentionAvailable: true, inventoryLimited: false, message: '' }
      : pathname === '/api/chat/profile' ? { profile: { id: '219193146045628418', username: 'fixture.operator', displayName: 'Fixture Operator', avatarUrl: null } }
        : pathname === '/api/chat/info' ? { protocol: 1, actor: 'local-operator', kimakiVersion: 'fixture', capabilities: ['history', 'changes', 'prompt', 'queue', 'files'] }
          : pathname.endsWith('/messages') ? { messages: [], before: null, cursor: 'fixture', stale: false }
            : pathname.endsWith('/changes') ? { cursor: 'fixture', stale: false, resync: false, changes: [] }
              : { plugins: [], schedules: [], proposals: [] }
    await route.fulfill({ json: data })
  })
  await page.goto(`http://127.0.0.1:${server.address().port}/`)
  await page.getByRole('button', { name: 'All sessions', exact: true }).click()
  const project = page.getByRole('button', { name: /^Fixture 2 sessions/ })
  if (await project.getAttribute('aria-expanded') !== 'true') await project.click()
  await page.locator('.session-title').first().waitFor()
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(500)
  const selectors = ['.workspace-rail', '.chat-manager', '.page-header h1', '.overview', '.toolbar', '.filter-group', '.section-caption', '.project-heading', '.session-row', '.session-title', '.session-copy', '.session-flags', '.session-actions', '.status', '.project-total', '.session-filters button', '.session-filters .filter-selected', '.filter-indicator', '.search-field input', '.search-field svg', '.search-field kbd']
  const values = await page.evaluate(selectors => Object.fromEntries(selectors.map(selector => {
    const element = document.querySelector(selector), style = element && getComputedStyle(element)
    return [selector, element && { rect: element.getBoundingClientRect().toJSON(), font: style.font, padding: style.padding, gap: style.gap, borderRadius: style.borderRadius, color: style.color, background: style.backgroundColor }]
  })), selectors)
  const client = await page.context().newCDPSession(page)
  await client.send('DOM.enable'); await client.send('CSS.enable')
  const { root: document } = await client.send('DOM.getDocument')
  const { nodeId } = await client.send('DOM.querySelector', { nodeId: document.nodeId, selector: '.session-title' })
  values.renderedFonts = await client.send('CSS.getPlatformFontsForNode', { nodeId })
  await writeFile(path.join(output, 'computed.json'), JSON.stringify(values, null, 2))
  await page.screenshot({ path: path.join(output, 'reference-dark.png') })
  await page.getByRole('button', { name: 'App controls', exact: true }).click()
  await page.screenshot({ path: path.join(output, 'reference-settings.png') })
  await page.keyboard.press('Escape')
  sessions = [
    ['A deliberately long conversation title that must truncate before its status badge', 'idle'],
    ['Unread response waiting for review', 'idle'], ['Native renderer performance', 'working'],
    ['Recover the failed fixture task', 'error'], ['Permission request fixture', 'permission'],
  ].map(([title, status], i) => ({ id: `fixture-${i}`, title, projectId,
    threadId: String(BigInt('1580548865910898688') + BigInt(i)), status, updatedAt: now - i * 1000,
    responseAt: i === 1 ? now - 60_000 : null, guildId: null, agentCount: status === 'working' ? 1 : 0 }))
  await page.addInitScript(() => localStorage.setItem('threaddeck:chat-last-session', 'fixture-0'))
  await page.reload()
  await page.getByRole('button', { name: 'All sessions', exact: true }).click()
  const styleProject = page.getByRole('button', { name: /^Fixture 5 sessions/ })
  if (await styleProject.getAttribute('aria-expanded') !== 'true') await styleProject.click()
  await page.locator('.session-title').first().waitFor()
  await page.locator('.session-title').filter({ hasText: 'A deliberately long conversation title that must truncate before its status badge' }).click()
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(500)
  for (const mode of ['dark', 'light']) {
    if (mode === 'light') await page.getByRole('button', { name: 'Switch to light mode', exact: true }).click()
    await page.mouse.move(700, 900)
    await page.waitForTimeout(300)
    await page.screenshot({ path: path.join(output, `reference-states-${mode}.png`) })
    const rows = await page.locator('.session-row').evaluateAll(elements => elements.map(element => {
      const title = element.querySelector('.session-title'), badge = element.querySelector('.status')
      const style = node => { const s = getComputedStyle(node); return { rect: node.getBoundingClientRect().toJSON(), font: s.font, color: s.color, background: s.backgroundColor, radius: s.borderRadius, padding: s.padding } }
      return { title: style(title), badges: [...element.querySelectorAll('.status')].map(style), connector: getComputedStyle(element, '::after').borderBottomWidth }
    }))
    await writeFile(path.join(output, `states-${mode}.json`), JSON.stringify(rows, null, 2))
    await page.getByRole('button', { name: 'Native renderer performance', exact: true }).hover()
    await page.waitForTimeout(100)
    await page.screenshot({ path: path.join(output, `reference-hover-${mode}.png`) })
    await page.mouse.move(700, 900)
    const selectedTitle = page.locator('.session-title').filter({ hasText: 'A deliberately long conversation title that must truncate before its status badge' })
    await selectedTitle.focus()
    await page.screenshot({ path: path.join(output, `reference-focus-${mode}.png`) })
    await selectedTitle.evaluate(element => element.blur())
    await styleProject.click()
    await page.waitForTimeout(300)
    await page.screenshot({ path: path.join(output, `reference-collapsed-${mode}.png`) })
    await styleProject.click()
    await page.waitForTimeout(300)
  }
  console.log(`Reference screenshots and computed geometry: ${output}`)
} finally { await browser.close(); await new Promise(resolve => server.close(resolve)) }
