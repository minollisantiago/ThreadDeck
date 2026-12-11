// Capture the real Electron renderer with the same read-only native transcript fixture.
import { build } from 'vite'
import { chromium } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { createServer } from 'node:http'
import { readFile, mkdir, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
const root = fileURLToPath(new URL('../../../', import.meta.url))
const rich = process.argv.includes('--rich')
const output = `/tmp/opencode/rune-chat${rich ? '-rich' : ''}-reference`
await mkdir(output, { recursive: true })
const fixture = JSON.parse(execFileSync('python3', ['-B', '-c', `import importlib.util,json; s=importlib.util.spec_from_file_location('fixture',${JSON.stringify(path.join(root, 'prototypes/rune/scripts/verify-chat.py'))}); m=importlib.util.module_from_spec(s); s.loader.exec_module(m); print(json.dumps(m.${rich ? 'component_messages' : 'transcript_messages'}()))`], { encoding: 'utf8' }))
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
  for (const mode of ['dark', 'light']) {
    const page = await browser.newPage({ viewport: { width: 1440, height: 940 }, deviceScaleFactor: 1, timezoneId: 'America/Argentina/Buenos_Aires', reducedMotion: 'reduce' })
    await page.addInitScript(mode => { window.EventSource = undefined; localStorage.setItem('threaddeck:appearance', JSON.stringify(mode)); localStorage.setItem('threaddeck:chat-last-session', 'fixture-0') }, mode)
    const now = Date.now(), threadId = '1580548865910898688', projectId = '100000000000000100'
    const sessions = ['Native composer fixture', 'Draft isolation fixture'].map((title, i) => ({ id: `fixture-${i}`, title, projectId, threadId: String(BigInt(threadId) + BigInt(i)), guildId: i ? null : '100000000000000999', status: 'idle', updatedAt: now - i * 1000, agentCount: 0 }))
    await page.route('**/api/**', async route => {
      if (route.request().method() !== 'GET') { await route.fulfill({ status: 405, json: { error: 'Fixture is read-only' } }); return }
      const pathname = new URL(route.request().url()).pathname
      const data = pathname === '/api/snapshot' ? { projects: [{ id: projectId, name: 'Fixture', directory: '/fixture', sessions }], health: 'connected', lastSuccessAt: now, checkedAt: now, attentionAvailable: true, inventoryLimited: false, message: '' }
        : pathname === '/api/chat/profile' ? { profile: { id: '219193146045628418', username: 'fixture.operator', displayName: 'Fixture Operator', avatarUrl: null } }
          : pathname === '/api/chat/info' ? { protocol: 1, actor: 'local-operator', kimakiVersion: 'fixture', capabilities: ['history', 'changes', 'prompt', 'queue', 'files'] }
            : pathname.endsWith('/messages') ? { messages: fixture.map(message => ({ ...message, channel_id: threadId })), before: null, cursor: 'fixture', stale: false }
              : pathname.endsWith('/changes') ? { cursor: 'fixture', stale: false, resync: false, changes: [] }
                : { entries: [], plugins: [], schedules: [], proposals: [] }
      await route.fulfill({ json: data })
    })
    await page.goto(`http://127.0.0.1:${server.address().port}/`)
    await page.getByRole('button', { name: 'All sessions', exact: true }).click()
    const project = page.getByRole('button', { name: /^Fixture 2 sessions/ })
    if (await project.getAttribute('aria-expanded') !== 'true') await project.click()
    await page.locator('.session-title').filter({ hasText: 'Native composer fixture' }).click()
    await page.locator('.chat-message-group').first().waitFor()
    await page.evaluate(() => document.fonts.ready)
    await page.locator('.chat-pane-header strong').click()
    await page.mouse.move(700, 700)
    await page.waitForTimeout(400)
    await page.screenshot({ path: path.join(output, `chat-${mode}.png`) })
    const selectors = ['.chat-transcript', '.chat-message-group', '.chat-avatar', '.chat-message-meta', '.chat-markdown', '.chat-composer', '.chat-composer-box', '.chat-composer textarea']
    const computed = await page.evaluate(selectors => Object.fromEntries(selectors.map(selector => {
      const node = document.querySelector(selector), s = node && getComputedStyle(node)
      return [selector, node && { rect: node.getBoundingClientRect().toJSON(), font: s.font, padding: s.padding, gap: s.gap, margin: s.margin, borderRadius: s.borderRadius, color: s.color, background: s.backgroundColor }]
    })), selectors)
    const cdp = await page.context().newCDPSession(page)
    await cdp.send('DOM.enable'); await cdp.send('CSS.enable')
    const document = await cdp.send('DOM.getDocument')
    const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: document.root.nodeId, selector: '.chat-markdown' })
    computed.renderedFonts = await cdp.send('CSS.getPlatformFontsForNode', { nodeId })
    await writeFile(path.join(output, `computed-${mode}.json`), JSON.stringify(computed, null, 2))
    await page.close()
  }
} finally { await browser.close(); server.close() }
console.log(output)
