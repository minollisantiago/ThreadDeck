// Production Electron composer measurements against the same native fixture.
import { chromium } from '@playwright/test'
import { readFile, writeFile } from 'node:fs/promises'

const fixture = JSON.parse(await readFile('/tmp/opencode/composer-reference-fixture.json', 'utf8'))
const browser = await chromium.launch()
const evidence = {}
for (const [name, mode, busy] of [['dark', 'dark', false], ['light', 'light', false], ['busy', 'dark', true]]) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 940 } })
  await page.addInitScript(mode => {
    localStorage.setItem('threaddeck:appearance', JSON.stringify(mode)); localStorage.setItem('threaddeck:dark-theme', '"graphite"')
    window.threaddeckDesktop = { control() {}, onMaximized() { return () => {} }, openAppPreview() {} }
  }, mode)
  await page.route('**/api/**', route => {
    if (route.request().method() !== 'GET') throw new Error('Composer reference must never mutate the backend')
    const path = new URL(route.request().url()).pathname
    const snapshot = structuredClone(fixture.snapshot); snapshot.checkedAt = snapshot.lastSuccessAt = Date.now()
    snapshot.projects[0].sessions[2].status = busy ? 'working' : 'idle'; snapshot.projects[0].sessions[2].agentCount = Number(busy)
    return route.fulfill({ json: path === '/api/snapshot' ? snapshot : path === '/api/chat/info' ? fixture.info
      : path === '/api/plugins' ? { plugins: [{ id: 'calendar', enabled: true, available: true, reason: null, timezone: 'UTC' }] }
      : path.endsWith('/messages') ? fixture.messages : path.endsWith('/changes') ? { cursor: 'composer-fixture', resync: false, changes: [], stale: false }
      : path.endsWith('/catalog') ? fixture.catalog : path.endsWith('/models') ? { current: fixture.model, models: [{ ...fixture.model, name: 'GPT-6.1 Sol', variants: ['low', 'medium', 'high'] }] } : {} })
  })
  await page.goto(process.env.COMPOSER_REFERENCE_URL || 'http://127.0.0.1:5190')
  await page.locator('.session-filters').getByText('All', { exact: true }).click()
  await page.getByText('Chat input fidelity', { exact: true }).click()
  await page.getByRole('textbox', { name: 'Write a prompt' }).waitFor()
  await page.getByRole('button', { name: 'Change session variant' }).waitFor()
  await page.evaluate(() => document.fonts.ready)
  await page.mouse.move(800, 400)
  const measure = async () => page.evaluate(() => {
    const selectors = ['.chat-composer', '.chat-composer-box', '.chat-composer textarea', '.chat-composer-tools', '.chat-composer-tools button', '.chat-model-controls', '.chat-record-button', '.chat-composer-foot', '.chat-jump-latest', '.chat-composer-tools svg']
    const read = element => { const rect = element.getBoundingClientRect(), style = getComputedStyle(element)
      return { label: element.getAttribute('aria-label'), text: element.textContent, rect: [rect.x, rect.y, rect.width, rect.height], font: style.font, padding: style.padding, gap: style.gap, radius: style.borderRadius, border: style.border, color: style.color, background: style.background, opacity: style.opacity, transition: style.transition, shadow: style.boxShadow } }
    return Object.fromEntries(selectors.map(selector => [selector, [...document.querySelectorAll(selector)].map(read)]))
  })
  evidence[name] = { idle: await measure(), tooltips: {} }
  await page.screenshot({ path: `/tmp/opencode/composer-electron-${name}.png` })
  for (const label of ['Attach files', 'Change session model', 'Change session variant', 'Expand composer', 'Record audio prompt']) {
    const target = page.getByRole('button', { name: label, exact: true })
    await target.hover(); await page.waitForTimeout(450)
    evidence[name].tooltips[label] = { hover: await target.evaluate(element => { const style = getComputedStyle(element); return { color: style.color, background: style.background, transition: style.transition } }), tooltip: await page.getByRole('tooltip').allTextContents() }
    if (label === 'Expand composer') await page.screenshot({ path: `/tmp/opencode/composer-electron-expand-help-${name}.png` })
    await page.mouse.move(800, 400)
  }
  await page.locator('.chat-transcript').evaluate(element => { element.scrollTop = 0; element.dispatchEvent(new Event('scroll')) })
  await page.getByRole('button', { name: 'Scroll to latest message' }).waitFor()
  await page.getByRole('button', { name: 'Scroll to latest message' }).hover(); await page.waitForTimeout(450)
  evidence[name].away = await measure(); evidence[name].latestTooltip = await page.getByRole('tooltip').allTextContents()
  await page.screenshot({ path: `/tmp/opencode/composer-electron-latest-${name}.png` })
  await page.getByRole('textbox', { name: 'Write a prompt' }).fill('/rev')
  await page.getByRole('listbox', { name: 'Available commands and skills' }).waitFor()
  await page.screenshot({ path: `/tmp/opencode/composer-electron-slash-${name}.png` })
  evidence[name].slash = await page.locator('.slash-picker').evaluate(element => { const r = element.getBoundingClientRect(); return { rect: [r.x, r.y, r.width, r.height], text: element.textContent } })
  await page.close()
}
await browser.close()
await writeFile('/tmp/opencode/composer-reference-measurements.json', JSON.stringify(evidence, null, 2))
console.log('Captured production composer geometry, hover states, tooltips, slash suggestions and scroll-to-latest in both themes.')
